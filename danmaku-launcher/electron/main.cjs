const { app, BrowserWindow, ipcMain, dialog, shell, net } = require('electron');
const path = require('path');
const fs = require('fs');
const os = require('os');
const { execFile, exec } = require('child_process');
const {
  shouldShowFirstRun,
  firstRunMarkerPath,
  markFirstRunDone,
} = require('./first-run.cjs');

app.setName('Touhou Project Launcher');
app.setAppUserModelId('touhou-launcher');
app.commandLine.appendSwitch('no-sandbox');
app.commandLine.appendSwitch('no-zygote');

const isSandboxed = Boolean(process.env.APPDIR || process.env.FLATPAK_ID || fs.existsSync('/.flatpak-info'));
let resolvedProjectDir = process.env.TOUHOU_PROJECT_DIR;
if (!resolvedProjectDir) {
  if (isSandboxed) {
    const xdgData = process.env.XDG_DATA_HOME || path.join(os.homedir(), '.local', 'share');
    resolvedProjectDir = path.join(xdgData, 'touhou-launcher');
  } else {
    resolvedProjectDir = path.resolve(__dirname, '..', '..');
    if (!fs.existsSync(path.join(resolvedProjectDir, 'touhou-launcher')) && fs.existsSync(path.join(process.cwd(), 'touhou-launcher'))) {
      resolvedProjectDir = process.cwd();
    }
  }
}
const PROJECT_DIR = resolvedProjectDir;
if (!fs.existsSync(PROJECT_DIR)) {
  fs.mkdirSync(PROJECT_DIR, { recursive: true });
}

let resolvedLauncherBin = process.env.TOUHOU_LAUNCHER_BIN;
if (!resolvedLauncherBin) {
  if (process.env.APPDIR) {
    const candidate = path.join(process.env.APPDIR, 'usr', 'bin', 'touhou-launcher');
    if (fs.existsSync(candidate)) resolvedLauncherBin = candidate;
  } else if (process.env.FLATPAK_ID && fs.existsSync('/app/bin/touhou-launcher')) {
    resolvedLauncherBin = '/app/bin/touhou-launcher';
  } else if (fs.existsSync(path.join(PROJECT_DIR, 'touhou-launcher'))) {
    resolvedLauncherBin = path.join(PROJECT_DIR, 'touhou-launcher');
  } else if (fs.existsSync(path.join(__dirname, '..', '..', 'touhou-launcher'))) {
    resolvedLauncherBin = path.join(__dirname, '..', '..', 'touhou-launcher');
  } else {
    resolvedLauncherBin = 'touhou-launcher';
  }
}
const LAUNCHER_BIN = resolvedLauncherBin;

// Primera ejecución: solo automática desde AppImage/AppDir (APPDIR) y con la
// marca ausente. `TOUHOU_FIRST_RUN=1|0` permite forzarla o desactivarla en
// desarrollo. El preload lee el resultado de esta variable de entorno.
const firstRun = shouldShowFirstRun({
  appDir: process.env.APPDIR,
  markerExists: fs.existsSync(firstRunMarkerPath(PROJECT_DIR)),
  force: process.env.TOUHOU_FIRST_RUN,
});
process.env.TOUHOU_FIRST_RUN_EFFECTIVE = firstRun ? '1' : '0';
console.log(
  `[FirstRun] primera ejecución: ${firstRun} ` +
    `(APPDIR=${process.env.APPDIR || 'no'}, force=${process.env.TOUHOU_FIRST_RUN || 'no'}, marker=${firstRunMarkerPath(PROJECT_DIR)})`
);

function runCli(args) {
  return new Promise((resolve, reject) => {
    execFile(LAUNCHER_BIN, ['cli', ...args], { cwd: PROJECT_DIR }, (error, stdout, stderr) => {
      if (error && !stdout) {
        return reject(error.message || stderr);
      }
      resolve({ stdout: stdout.trim(), stderr: stderr.trim() });
    });
  });
}

const {
  checkLatestVersion,
  RELEASES_PAGE_URL,
} = require('./version.cjs');
const {
  CACHE_FILE_NAME,
  readUpdateCache,
  shouldPersistUpdateResult,
  writeUpdateCache,
} = require('./update-cache.cjs');
const { isAllowedExternalUrl } = require('./url-policy.cjs');

const SPLASH_MAX_MS = 6000;
const VERSION_CHECK_TIMEOUT_MS = 4000;
const DAY_MS = 24 * 60 * 60 * 1000;

let mainWindow;
let splashWindow = null;
let splashReady = false;
let pendingSplashStatus = null;
let splashFallbackTimer = null;
let mainReady = false;
let mainShowRequested = false;
let startupSplashActive = false;

function createWindow() {
  mainWindow = new BrowserWindow({
    width: 1440,
    height: 900,
    minWidth: 1080,
    minHeight: 720,
    title: 'Touhou Project - Danmaku Launcher',
    icon: path.join(__dirname, '../public/launcher_icon.png'),
    backgroundColor: '#0a0a0a',
    autoHideMenuBar: true,
    show: false,
    webPreferences: {
      preload: path.join(__dirname, 'preload.cjs'),
      contextIsolation: true,
      nodeIntegration: false,
    },
  });

  mainWindow.once('ready-to-show', () => {
    mainReady = true;
    if (startupSplashActive) {
      maybeShowMainWindow();
    } else if (!mainWindow.isDestroyed() && !mainWindow.isVisible()) {
      // El timeout pudo haber mostrado ya la ventana; evita un doble show.
      mainWindow.show();
    }
  });

  mainWindow.webContents.on('console-message', (event, ...args) => {
    const msg = typeof event === 'object' && event?.message !== undefined ? event.message : (args[1] || event);
    console.log(`[Renderer] ${msg}`);
  });

  mainWindow.webContents.on('did-fail-load', (_event, errorCode, errorDescription) => {
    console.error('Failed to load:', errorCode, errorDescription);
  });

  mainWindow.webContents.setWindowOpenHandler(({ url }) => {
    if (!isAllowedExternalUrl(url)) {
      console.warn('Enlace externo bloqueado por política de URLs:', url);
      return { action: 'deny' };
    }
    shell.openExternal(url).catch((error) => {
      console.error('No se pudo abrir el enlace externo:', error);
    });
    return { action: 'deny' };
  });

  mainWindow.loadFile(path.join(__dirname, '../dist/index.html')).catch((error) => {
    console.error('No se pudo cargar la interfaz principal:', error);
    if (!mainWindow || mainWindow.isDestroyed()) return;

    const reason = error && error.code ? error.code : 'error desconocido';
    const message = [
      '<!doctype html><html lang="es"><meta charset="utf-8">',
      '<body style="margin:0;background:#0a0a0a;color:#f3f3f3;font-family:system-ui,sans-serif;',
      'display:flex;align-items:center;justify-content:center;height:100vh;text-align:center">',
      `<main><h1 style="font-size:18px">No se pudo cargar la interfaz</h1>`,
      `<p style="color:#9a9a9a">${reason}. Ejecutá <code>npm run build</code> en danmaku-launcher.</p>`,
      '</main></body></html>',
    ].join('');

    mainWindow
      .loadURL(`data:text/html;charset=utf-8,${encodeURIComponent(message)}`)
      .catch((loadError) => {
        console.error('No se pudo mostrar el mensaje de error:', loadError);
      });

    if (startupSplashActive) {
      revealMainWindow('load-failed');
    } else if (!mainWindow.isVisible()) {
      mainWindow.show();
    }
  });
}

function sendSplashStatus(status) {
  if (splashWindow && !splashWindow.isDestroyed() && splashReady) {
    splashWindow.webContents.send('splash:status', status);
  } else {
    pendingSplashStatus = status;
  }
}

function clearSplashFallbackTimer() {
  if (splashFallbackTimer) {
    clearTimeout(splashFallbackTimer);
    splashFallbackTimer = null;
  }
}

function closeSplash() {
  clearSplashFallbackTimer();
  if (splashWindow && !splashWindow.isDestroyed()) {
    const closing = splashWindow;
    splashWindow = null;
    splashReady = false;
    pendingSplashStatus = null;
    closing.close();
    return;
  }
  splashWindow = null;
  splashReady = false;
  pendingSplashStatus = null;
}

/**
 * Muestra la ventana principal (si existe) y cierra el splash. Es idempotente:
 * si la ventana ya está visible no vuelve a llamar a `show()`.
 * Devuelve `true` si había una ventana principal viva.
 */
function revealMainWindow(reason) {
  startupSplashActive = false;

  if (!mainWindow || mainWindow.isDestroyed()) {
    console.error(`[Splash] no hay ventana principal que mostrar (${reason}); cerrando splash`);
    closeSplash();
    return false;
  }

  if (!mainWindow.isVisible()) {
    console.log(`[Splash] mostrando ventana principal (${reason})`);
    mainWindow.show();
  }
  closeSplash();
  return true;
}

function maybeShowMainWindow() {
  if (!mainWindow || mainWindow.isDestroyed()) return false;
  if (!mainReady || !mainShowRequested) return false;
  return revealMainWindow('lista');
}

function requestShowMainWindow() {
  mainShowRequested = true;
  // No cancelamos el fallback aquí: si `ready-to-show` aún no llegó, el
  // timeout de 6 s debe seguir siendo la garantía dura.
  maybeShowMainWindow();
}

/**
 * Garantía dura del timeout: pase lo que pase, muestra la principal o, si no
 * existe, cierra el splash y deja constancia del error.
 */
function forceShowMainWindow() {
  mainShowRequested = true;

  if (!mainWindow || mainWindow.isDestroyed()) {
    console.error(`[Splash] timeout de ${SPLASH_MAX_MS} ms sin ventana principal; cerrando splash`);
    startupSplashActive = false;
    closeSplash();
    return;
  }

  console.warn(`[Splash] timeout de ${SPLASH_MAX_MS} ms: forzando aparición de la ventana principal`);
  revealMainWindow('timeout');
}

function createSplashWindow() {
  splashWindow = new BrowserWindow({
    width: 520,
    height: 320,
    frame: false,
    resizable: false,
    maximizable: false,
    fullscreenable: false,
    show: false,
    backgroundColor: '#0a0a0a',
    title: 'Touhou Project Launcher',
    icon: path.join(__dirname, '../public/launcher_icon.png'),
    webPreferences: {
      preload: path.join(__dirname, 'splash-preload.cjs'),
      contextIsolation: true,
      nodeIntegration: false,
    },
  });

  splashWindow.once('ready-to-show', () => {
    if (splashWindow && !splashWindow.isDestroyed()) splashWindow.show();
  });

  splashWindow.webContents.on('did-finish-load', () => {
    if (!splashWindow || splashWindow.isDestroyed()) return;
    splashReady = true;
    if (pendingSplashStatus) {
      const status = pendingSplashStatus;
      pendingSplashStatus = null;
      sendSplashStatus(status);
    }
  });

  splashWindow.webContents.on('did-fail-load', (_event, errorCode, errorDescription) => {
    console.error('Splash failed to load:', errorCode, errorDescription);
  });

  splashWindow.on('closed', () => {
    splashWindow = null;
    splashReady = false;
    pendingSplashStatus = null;
  });

  splashWindow.loadFile(path.join(__dirname, 'splash.html')).catch((error) => {
    console.error('Splash loadFile falló:', error);
  });
}

function getUpdateCachePath() {
  try {
    return path.join(app.getPath('userData'), CACHE_FILE_NAME);
  } catch (error) {
    console.error('No se pudo resolver la ruta de la caché de versión:', error);
    return null;
  }
}

function isOnlineNow() {
  if (process.env.TOUHOU_UPDATE_OFFLINE === '1') return false;
  try {
    return typeof net.isOnline === 'function' ? net.isOnline() !== false : true;
  } catch (error) {
    console.error('No se pudo consultar net.isOnline:', error);
    // Ante la duda, deja que la comprobación normal decida.
    return true;
  }
}

function summarizeCache(cache) {
  if (!cache) return null;
  return {
    checkedAt: cache.checkedAt,
    localVersion: cache.localVersion,
    remoteVersion: cache.remoteVersion,
    status: cache.status,
    ageDays: Math.max(0, Math.floor(cache.ageMs / DAY_MS)),
  };
}

async function checkVersionAndNotify() {
  const localVersion = app.getVersion();
  const disabled = process.env.TOUHOU_UPDATE_DISABLED === '1';
  const online = isOnlineNow();
  const cachePath = getUpdateCachePath();
  // La lectura es best-effort: si la caché está corrupta o no existe, sigue.
  const cached = cachePath ? readUpdateCache(cachePath) : null;

  let result;
  try {
    result = await checkLatestVersion({
      localVersion,
      url: process.env.TOUHOU_UPDATE_URL || null,
      timeoutMs: VERSION_CHECK_TIMEOUT_MS,
      disabled,
      isOnline: online,
    });
  } catch (error) {
    result = {
      status: 'unknown',
      localVersion,
      remoteVersion: null,
      updateUrl: RELEASES_PAGE_URL,
      error: String(error),
    };
  }

  const offline = result.error === 'offline';
  if (offline || (result.status === 'unknown' && !disabled)) {
    // Si no hubo consulta o la red falló, usa la última comprobación buena.
    result = { ...result, cache: summarizeCache(cached) };
    if (offline) result.offline = true;
  }

  // Persiste solo comprobaciones reales exitosas. Un `unknown` (red caída,
  // timeout, offline…) conserva la caché previa para no perder una
  // actualización pendiente ni escribir `remoteVersion:null` encima.
  const shouldPersist = shouldPersistUpdateResult(result, {
    cachePath,
    offline,
    disabled,
  });
  if (shouldPersist) {
    writeUpdateCache(cachePath, {
      checkedAt: new Date().toISOString(),
      localVersion: result.localVersion,
      remoteVersion: result.remoteVersion,
      status: result.status,
    });
  }

  console.log(`[Splash] version check: ${JSON.stringify(result)}`);
  sendSplashStatus(result);
}

ipcMain.on('splash:continue', () => {
  requestShowMainWindow();
});

ipcMain.on('splash:open-update', () => {
  shell.openExternal(RELEASES_PAGE_URL).catch((error) => {
    console.error('No se pudo abrir la página de releases:', error);
  });
});

// La marca solo se escribe si esta ejecución fue realmente la primera.
// Best-effort: si falla, la app sigue y se reintentará en el próximo arranque.
ipcMain.handle('first-run-complete', () => {
  if (!firstRun) {
    return { success: false, skipped: true };
  }
  const result = markFirstRunDone(PROJECT_DIR);
  if (result.success) {
    console.log(`[FirstRun] marca escrita en ${firstRunMarkerPath(PROJECT_DIR)}`);
  } else {
    console.error('[FirstRun] no se pudo escribir la marca:', result.error);
  }
  return result;
});

app.whenReady().then(() => {
  startupSplashActive = true;
  createSplashWindow();
  createWindow();

  // Pase lo que pase, la app principal aparece como máximo a los 6 s.
  splashFallbackTimer = setTimeout(() => {
    splashFallbackTimer = null;
    forceShowMainWindow();
  }, SPLASH_MAX_MS);

  checkVersionAndNotify().catch((error) => {
    console.error('[Splash] checkVersionAndNotify falló:', error);
  });

  app.on('activate', () => {
    if (BrowserWindow.getAllWindows().length === 0) {
      startupSplashActive = false;
      createWindow();
    }
  });
}).catch((error) => {
  console.error('No se pudo inicializar la aplicación:', error);
});

app.on('window-all-closed', () => {
  if (process.platform !== 'darwin') app.quit();
});

// IPC HANDLERS
ipcMain.handle('get-games-status', async () => {
  try {
    const { stdout } = await runCli(['status']);
    return JSON.parse(stdout);
  } catch (err) {
    console.error('get-games-status error:', err);
    return [];
  }
});

ipcMain.handle('launch-game', async (_event, payload) => {
  try {
    const { gameId, displayMode = 'fullscreen_fsr', language = 'en' } = payload;
    // Map UI modes to backend display modes
    let backendMode = displayMode;
    if (displayMode === '1920x1080_Pillarbox' || displayMode === 'fullscreen_fsr') {
      backendMode = 'fullscreen_fsr';
    } else if (displayMode === '1280x960' || displayMode === 'window_1280') {
      backendMode = 'window_1280';
    } else if (displayMode === '960x720' || displayMode === 'window_960') {
      backendMode = 'window_960';
    } else if (displayMode === '640x480' || displayMode === 'window_640') {
      backendMode = 'window_640';
    } else if (displayMode === 'fullscreen_int') {
      backendMode = 'fullscreen_int';
    }

    let backendLang = 'es';
    if (language === 'en_US' || language === 'en') backendLang = 'en';
    if (language === 'ja_JP' || language === 'ja') backendLang = 'ja';

    const { stdout } = await runCli(['launch', gameId, backendMode, backendLang]);
    return { success: true, output: stdout };
  } catch (err) {
    console.error('launch-game error:', err);
    return { success: false, error: String(err) };
  }
});

ipcMain.handle('save-config', async (_event, payload) => {
  try {
    const {
      gameId,
      color32 = true,
      fps60 = true,
      bgm = 100,
      se = 100,
      pad = 600,
      displayMode = 'fullscreen_fsr',
      language = 'en',
    } = payload;

    const { stdout } = await runCli([
      'config',
      gameId,
      color32 ? 'true' : 'false',
      fps60 ? 'true' : 'false',
      String(bgm),
      String(se),
      String(pad),
      displayMode,
      language,
    ]);
    return JSON.parse(stdout);
  } catch (err) {
    console.error('save-config error:', err);
    return { success: false, error: String(err) };
  }
});

ipcMain.handle('open-folder', async (_event, gameId) => {
  const targetDir = path.join(PROJECT_DIR, 'games', gameId);
  await shell.openPath(targetDir);
  return { success: true };
});

ipcMain.handle('pick-zip-file', async () => {
  const result = await dialog.showOpenDialog(mainWindow, {
    title: 'Seleccionar archivo comprimido de Touhou Project (.zip, .7z, .rar)',
    properties: ['openFile'],
    filters: [
      { name: 'Archivos de Touhou (.zip, .7z, .rar)', extensions: ['zip', '7z', 'rar', 'tgz', 'gz'] },
      { name: 'Todos los archivos', extensions: ['*'] },
    ],
  });

  if (!result.canceled && result.filePaths.length > 0) {
    return result.filePaths[0];
  }
  return null;
});

ipcMain.handle('install-zip', async (_event, zipPath, password) => {
  try {
    const args = ['install', zipPath];
    if (password && typeof password === 'string' && password.trim().length > 0) {
      args.push(password.trim());
    }
    const { stdout } = await runCli(args);
    return JSON.parse(stdout);
  } catch (err) {
    console.error('install-zip error:', err);
    return { success: false, error: String(err) };
  }
});

ipcMain.handle('scan-downloads', async () => {
  try {
    const { stdout } = await runCli(['scan']);
    return JSON.parse(stdout);
  } catch (err) {
    console.error('scan-downloads error:', err);
    return [];
  }
});

ipcMain.handle('uninstall-game', async (_event, payload) => {
  try {
    const { gameId, keepSaves = true } = payload;
    const { stdout } = await runCli(['uninstall', gameId, keepSaves ? 'true' : 'false']);
    return JSON.parse(stdout);
  } catch (err) {
    console.error('uninstall-game error:', err);
    return { success: false, error: String(err) };
  }
});

ipcMain.handle('update-patches', async (_event, gameId) => {
  try {
    const { stdout } = await runCli(['update-patches', gameId]);
    return JSON.parse(stdout);
  } catch (err) {
    console.error('update-patches error:', err);
    return { success: false, error: String(err) };
  }
});

ipcMain.handle('stop-game', async () => {
  return new Promise((resolve) => {
    const { exec } = require('child_process');
    let wineserverBin = process.env.WINESERVER_BIN;
    if (!wineserverBin) {
      if (process.env.APPDIR && fs.existsSync(path.join(process.env.APPDIR, 'usr', 'bin', 'wineserver'))) {
        wineserverBin = path.join(process.env.APPDIR, 'usr', 'bin', 'wineserver');
      } else if (process.env.FLATPAK_ID && fs.existsSync('/app/bin/wineserver')) {
        wineserverBin = '/app/bin/wineserver';
      } else {
        wineserverBin = 'wineserver';
      }
    }
    exec(`${wineserverBin} -k 2>/dev/null; killall -9 winedevice.exe gamescope 2>/dev/null || true`, () => {
      resolve({ success: true });
    });
  });
});

ipcMain.handle('open-external', async (_event, url) => {
  if (!isAllowedExternalUrl(url)) {
    console.warn('open-external rechazado por política de URLs:', url);
    return { success: false, error: 'URL no permitida' };
  }

  try {
    await shell.openExternal(url);
    return { success: true };
  } catch (error) {
    console.error('open-external error:', error);
    return { success: false, error: String(error) };
  }
});

// DIAGNOSTIC / REPAIR IPC HANDLERS
ipcMain.handle('get-doctor', async () => {
  try {
    const { stdout } = await runCli(['doctor']);
    return JSON.parse(stdout);
  } catch (err) {
    console.error('get-doctor error:', err);
    return { success: false, error: String(err) };
  }
});

ipcMain.handle('get-repair-plan', async () => {
  try {
    const { stdout } = await runCli(['repair']);
    return JSON.parse(stdout);
  } catch (err) {
    console.error('get-repair-plan error:', err);
    return { success: false, error: String(err) };
  }
});

// `cli repair --apply` puede tardar (dnf/apt) y salir con código 1 aunque
// emita un JSON válido con los resultados. No usamos `runCli` porque este
// rechazaría el caso de error sin stdout y no amplía `maxBuffer`.
//
// Guard a nivel de módulo: aunque la UI oculte los botones, dos invocaciones
// IPC simultáneas deben producir una sola reparación real. El flag se limpia
// en todos los caminos (éxito, error, timeout o excepción síncrona).
const REPAIR_TIMEOUT_MS = 30 * 60 * 1000;
let repairInFlight = false;

ipcMain.handle('run-repair', async () => {
  if (repairInFlight) {
    return {
      success: false,
      error: 'Ya hay una reparación en curso. Esperá a que termine.',
    };
  }

  repairInFlight = true;

  return new Promise((resolve) => {
    const finish = (payload) => {
      repairInFlight = false;
      resolve(payload);
    };

    try {
      execFile(
        LAUNCHER_BIN,
        ['cli', 'repair', '--apply'],
        {
          cwd: PROJECT_DIR,
          maxBuffer: 10 * 1024 * 1024,
          timeout: REPAIR_TIMEOUT_MS,
          killSignal: 'SIGTERM',
        },
        (error, stdout, stderr) => {
          const out = String(stdout || '').trim();
          const err = String(stderr || '').trim();
          const code = error
            ? (typeof error.code === 'number' ? error.code : 1)
            : 0;

          // Un timeout de execFile marca `killed` y `signal: SIGTERM`.
          if (error && error.killed && error.signal === 'SIGTERM') {
            return finish({
              success: false,
              error:
                'La reparación tardó demasiado (30 minutos) y se canceló. ' +
                'Revisá el registro del sistema e intentá de nuevo.',
              code,
              stdout: out,
              stderr: err,
            });
          }

          if (out) {
            try {
              const parsed = JSON.parse(out);
              return finish({ ...parsed, code });
            } catch (parseError) {
              console.error('run-repair JSON parse error:', parseError);
            }
          }

          finish({
            success: false,
            error:
              err ||
              (error && error.message) ||
              'La reparación no devolvió datos del backend.',
            code,
            stdout: out,
            stderr: err,
          });
        }
      );
    } catch (exception) {
      finish({
        success: false,
        error: String(exception),
      });
    }
  });
});

// TELEMETRY IPC HANDLERS
ipcMain.handle('record-telemetry-session', async (_event, payload) => {
  try {
    const {
      gameId,
      playTimeSeconds = 0,
      highScore = 0,
      difficulty = 'Normal',
      launchedAt = '',
    } = payload || {};
    const args = [
      'record-session',
      gameId,
      String(playTimeSeconds),
      String(highScore),
      difficulty,
    ];
    if (launchedAt) args.push(launchedAt);
    const { stdout } = await runCli(args);
    return JSON.parse(stdout);
  } catch (err) {
    console.error('record-telemetry-session error:', err);
    return { success: false, error: String(err) };
  }
});

ipcMain.handle('get-telemetry-stats', async (_event, gameId) => {
  try {
    const args = ['telemetry-stats'];
    if (gameId) args.push(gameId);
    const { stdout } = await runCli(args);
    return JSON.parse(stdout);
  } catch (err) {
    console.error('get-telemetry-stats error:', err);
    return { success: false, error: String(err) };
  }
});

ipcMain.handle('get-telemetry-recent', async (_event, payload = {}) => {
  try {
    const { gameId = 'all', limit = 20 } = payload || {};
    const args = ['telemetry-recent', gameId, String(limit)];
    const { stdout } = await runCli(args);
    return JSON.parse(stdout);
  } catch (err) {
    console.error('get-telemetry-recent error:', err);
    return { success: false, error: String(err) };
  }
});
