const { app, BrowserWindow, ipcMain, dialog, shell, net, nativeImage } = require('electron');
const path = require('path');
const fs = require('fs');
const os = require('os');
const { execFile, spawn } = require('child_process');
const {
  shouldShowFirstRun,
  firstRunMarkerPath,
  markFirstRunDone,
} = require('./first-run.cjs');
const { parseLaunchOutput, isAllowedLogPath, launchSummaryEntries, isFreshLog } = require('./launch-result.cjs');
const { summarizeSystem, exportFileName } = require('./system-summary.cjs');
const { createDiscordPresence, buildActivity } = require('./discord-rpc.cjs');
const { createPreferenceStore } = require('./preferences.cjs');

// Discord Rich Presence (aplicación «Touhou Launcher»; el ID es público).
// Se activa con la preferencia «discordPresence» (TOUHOU_DISCORD=0 la fija a
// desactivada); TOUHOU_DISCORD_CLIENT_ID permite otro ID.
const DISCORD_CLIENT_ID = process.env.TOUHOU_DISCORD_CLIENT_ID || '1580719323457257726';
const COVER_BASE_URL = 'https://raw.githubusercontent.com/Fxiz1386/touhou-launcher/main/danmaku-launcher/public/covers';
const { createRepairProgressParser } = require('./repair-progress.cjs');
const { createLauncherLog, captureConsole, tailLines } = require('./launcher-log.cjs');
const { ensureGameDesktopEntry } = require('./game-desktop-entry.cjs');
const {
  planRelocation,
  relocateAppImage,
  findStrayAppImages,
  findBrokenDesktopShortcuts,
  removeFiles,
} = require('./app-home.cjs');

// No cambiar el nombre: define ~/.config/Touhou Project Launcher (favoritos, ajustes de la GUI).
app.setName('Touhou Project Launcher');
// En Wayland el app_id de la ventana sale del .desktop asociado; sin esto Electron
// usa «touhou-project-launcher» y GNOME/KDE muestran un icono genérico en el dock.
// Debe coincidir con touhou-launcher.desktop (install.sh, AppImage, desktop-entry.cjs).
app.setDesktopName('touhou-launcher.desktop');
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

// (definido tras el registro: usa launcherLog para depuración)
let discordPresence = { setActivity() {}, clear() {}, close() {} };

// Registro propio del launcher: <proyecto>/logs/launcher.log + consola en vivo.
const launcherLog = createLauncherLog({ filePath: path.join(PROJECT_DIR, 'logs', 'launcher.log') });
captureConsole(launcherLog);

// Preferencias del launcher (userData/preferences.json; ver preferences.cjs).
const preferences = createPreferenceStore({ filePath: path.join(app.getPath('userData'), 'preferences.json') });
const pref = (key) => preferences.get().values[key];

function startDiscordPresence() {
  discordPresence.close();
  discordPresence = createDiscordPresence({
    clientId: pref('discordPresence') ? DISCORD_CLIENT_ID : '',
    log: (m) => launcherLog.log('debug', 'launcher', m),
  });
}
startDiscordPresence();
preferences.onChange((snapshot, key) => {
  if (key === 'discordPresence') startDiscordPresence();
  launcherLog.info('launcher', `Preferencia cambiada: ${key} = ${JSON.stringify(snapshot.values[key])}`);
  if (logWindow && !logWindow.isDestroyed()) logWindow.webContents.send('preferences-changed', snapshot);
});
app.on('will-quit', () => discordPresence.close());
// Ventana que recibe las entradas en vivo (se asigna al crear la principal).
let logWindow = null;
launcherLog.subscribe((entry) => {
  if (logWindow && !logWindow.isDestroyed()) logWindow.webContents.send('launcher-log', entry);
});
process.on('uncaughtException', (error) => {
  launcherLog.error('launcher', `Excepción no controlada: ${error && error.stack ? error.stack : error}`);
});
process.on('unhandledRejection', (reason) => {
  launcherLog.error('launcher', `Promesa rechazada sin manejar: ${reason && reason.stack ? reason.stack : reason}`);
});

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
launcherLog.info('launcher', `Inicio del launcher ${app.getVersion()}`, {
  electron: process.versions.electron,
  projectDir: PROJECT_DIR,
  backend: LAUNCHER_BIN,
  appImage: process.env.APPIMAGE || null,
});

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

// Consultas frecuentes: se registran como depuración para no tapar lo importante.
const ROUTINE_CLI = new Set(['status', 'telemetry-stats', 'telemetry-recent', 'doctor', 'repair', 'sysinfo', 'game-stats']);

/** Registra una llamada terminada al backend con su duración y stderr. */
function logBackendCall(args, startedAt, error, stderr) {
  const ms = Date.now() - startedAt;
  const code = error ? (typeof error.code === 'number' ? error.code : 1) : 0;
  const detail = { args, ms, code };
  const tail = tailLines(stderr);
  if (tail) detail.stderr = tail;
  const routine = ROUTINE_CLI.has(args[0]) && args.length === 1;
  const level = error ? 'error' : routine ? 'debug' : 'info';
  launcherLog.log(level, 'backend', `cli ${args.join(' ')} → ${error ? `código ${code}` : 'ok'} (${ms} ms)`, detail);
}

function runCli(args) {
  const startedAt = Date.now();
  return new Promise((resolve, reject) => {
    // La versión real de la app viaja al backend (sysinfo / export-logs).
    const env = { ...process.env, TOUHOU_APP_VERSION: app.getVersion() };
    execFile(LAUNCHER_BIN, ['cli', ...args], { cwd: PROJECT_DIR, env, maxBuffer: 16 * 1024 * 1024 }, (error, stdout, stderr) => {
      logBackendCall(args, startedAt, error, stderr);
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
  DEFAULT_MANIFEST_URL,
  normalizeManifest,
  evaluateUpdate,
  installUpdate,
} = require('./updater.cjs');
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
// El arranque detectó componentes obligatorios ausentes: abrir el Diagnóstico.
let openDoctorOnReveal = false;

function createWindow() {
  mainWindow = new BrowserWindow({
    width: 1440,
    height: 900,
    minWidth: 1080,
    minHeight: 720,
    title: 'Touhou Launcher (Linux)',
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
  logWindow = mainWindow;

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
    const raw = typeof event === 'object' && event?.level !== undefined ? event.level : args[0];
    const level = raw === 'error' || raw === 3 ? 'error' : raw === 'warning' || raw === 2 ? 'warn' : raw === 'debug' || raw === 0 ? 'debug' : 'info';
    process.stdout.write(`[Renderer] ${msg}\n`);
    launcherLog.log(level, 'ui', String(msg));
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
  if (openDoctorOnReveal) {
    openDoctorOnReveal = false;
    mainWindow.webContents.send('open-system-doctor');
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

// --- Actualizador propio (manifiesto + descarga/reemplazo del AppImage) -----
const UPDATE_INFO_TTL_MS = 5 * 60 * 1000;
const UPDATE_MANIFEST_TIMEOUT_MS = 5000;
const UPDATE_MANIFEST_URL =
  process.env.TOUHOU_UPDATE_MANIFEST_URL || DEFAULT_MANIFEST_URL;

let updateInfoCache = null; // { at: number, info: object }
let updateInstallInFlight = false;

function sendUpdateProgress(payload) {
  if (mainWindow && !mainWindow.isDestroyed()) {
    mainWindow.webContents.send('update-progress', payload);
  }
}

/**
 * Descarga y normaliza el manifiesto. Nunca lanza: devuelve `null` ante
 * timeout, error de red, HTTP no-ok o manifiesto inválido.
 */
async function fetchUpdateManifest(
  url = UPDATE_MANIFEST_URL,
  timeoutMs = UPDATE_MANIFEST_TIMEOUT_MS
) {
  if (typeof fetch !== 'function') return null;

  const controller = typeof AbortController !== 'undefined' ? new AbortController() : null;
  let timer = null;

  try {
    if (controller) {
      timer = setTimeout(() => {
        try {
          controller.abort();
        } catch {
          /* noop */
        }
      }, Math.max(1, timeoutMs));
    }

    const response = await fetch(url, {
      signal: controller ? controller.signal : undefined,
      headers: {
        Accept: 'application/json',
        'User-Agent': 'touhou-launcher',
      },
    });

    if (
      !response ||
      response.ok === false ||
      (typeof response.status === 'number' && response.status >= 400)
    ) {
      return null;
    }

    return normalizeManifest(await response.json());
  } catch (error) {
    console.error('No se pudo leer el manifiesto de actualización:', error);
    return null;
  } finally {
    if (timer) clearTimeout(timer);
  }
}

/**
 * Resuelve el estado de actualización para la UI. Nunca lanza: cualquier
 * fallo (offline, timeout, manifiesto inválido) se traduce en `unknown`.
 * Cachea la última evaluación buena durante `UPDATE_INFO_TTL_MS`; `force`
 * ignora la caché (lo usa `install-update`).
 */
async function resolveUpdateInfo({ force = false } = {}) {
  const localVersion = app.getVersion();
  const autoUpdate = Boolean(process.env.APPIMAGE);
  const unknown = { status: 'unknown', localVersion, remoteVersion: null, autoUpdate };

  if (!force && updateInfoCache && Date.now() - updateInfoCache.at < UPDATE_INFO_TTL_MS) {
    return updateInfoCache.info;
  }

  // Offline explícito: no se intenta fetch ni se espera el timeout.
  if (!isOnlineNow()) return unknown;

  const manifest = await fetchUpdateManifest();
  if (!manifest) return unknown;

  const evaluation = evaluateUpdate(manifest, localVersion);
  let info = unknown;

  if (evaluation.status === 'update-available') {
    info = {
      status: 'update-available',
      localVersion,
      remoteVersion: manifest.version,
      notes: manifest.notes || undefined,
      sizeBytes: manifest.appimage.sizeBytes,
      autoUpdate,
    };
  } else if (evaluation.status === 'up-to-date') {
    info = {
      status: 'up-to-date',
      localVersion,
      remoteVersion: manifest.version,
      autoUpdate,
    };
  }

  if (info.status !== 'unknown') {
    updateInfoCache = { at: Date.now(), info };
  }

  return info;
}

async function checkVersionAndNotify() {
  const localVersion = app.getVersion();
  const disabled = !pref('checkUpdates');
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

ipcMain.handle('get-update-info', () => resolveUpdateInfo({ force: false }));

ipcMain.handle('install-update', async () => {
  if (updateInstallInFlight) {
    return { success: false, error: 'update-in-progress' };
  }

  const appImagePath = process.env.APPIMAGE;
  if (!appImagePath) {
    return { success: false, error: 'not-appimage' };
  }

  updateInstallInFlight = true;

  try {
    // Forzamos la lectura del manifiesto: la caché de la UI puede estar
    // desactualizada o provenir de una comprobación anterior.
    const manifest = await fetchUpdateManifest();
    if (!manifest) {
      sendUpdateProgress({ phase: 'error', error: 'manifest-unavailable' });
      return { success: false, error: 'manifest-unavailable' };
    }

    const expectedBytes = manifest.appimage.sizeBytes;
    let installingSent = false;

    const markInstalling = () => {
      if (installingSent) return;
      installingSent = true;
      sendUpdateProgress({ phase: 'installing' });
    };

    const onProgress = ({ received, total }) => {
      const percent =
        typeof total === 'number' && total > 0
          ? Math.min(100, Math.round((received / total) * 100))
          : null;

      sendUpdateProgress({ phase: 'downloading', received, total, percent });

      // El último chunk cierra la descarga; después `installUpdate` verifica
      // tamaño/SHA-256 y reemplaza el AppImage.
      if (
        (typeof total === 'number' && total > 0 && received >= total) ||
        received >= expectedBytes
      ) {
        markInstalling();
      }
    };

    const result = await installUpdate({
      manifest,
      localVersion: app.getVersion(),
      appImagePath,
      onProgress,
    });

    const remoteVersion = manifest.version;

    if (result.success) {
      markInstalling();
      sendUpdateProgress({ phase: 'done', remoteVersion });
    } else {
      sendUpdateProgress({ phase: 'error', error: result.error || 'install-failed' });
    }

    return { ...result, remoteVersion };
  } catch (error) {
    const message = String(error && error.message ? error.message : error);
    sendUpdateProgress({ phase: 'error', error: message });
    return { success: false, error: message };
  } finally {
    updateInstallInFlight = false;
  }
});

ipcMain.handle('restart-app', () => {
  const appImagePath = process.env.APPIMAGE;

  // Sin AppImage no hay nada que relanzar: cerramos y listo.
  if (!appImagePath) {
    app.quit();
    return { success: true };
  }

  return new Promise((resolve) => {
    let settled = false;
    let timeout = null;

    const finish = (result) => {
      if (settled) return;
      settled = true;
      if (timeout) clearTimeout(timeout);
      resolve(result);
    };

    // El evento `spawn`/`error` llega enseguida; el timeout evita que una
    // promesa IPC quede colgada para siempre si algo raro pasa.
    timeout = setTimeout(() => {
      finish({ success: false, error: 'spawn-timeout' });
    }, 5000);

    let child;
    try {
      child = spawn(appImagePath, [], { detached: true, stdio: 'ignore' });
    } catch (error) {
      finish({ success: false, error: String(error) });
      return;
    }

    child.once('spawn', () => {
      if (settled) return;
      child.unref();
      // Resolvemos ya y damos un instante para que el renderer reciba la
      // respuesta antes de que `app.quit()` destruya la ventana.
      finish({ success: true });
      setTimeout(() => app.quit(), 50);
    });

    child.once('error', (error) => {
      // No cerramos la app: el AppImage actual sigue funcionando.
      finish({ success: false, error: String(error) });
    });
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

// --- Secuencia de arranque (pantalla de inicio) ----------------------------
//
// 1. Carpeta fija del AppImage (app-home.cjs): si se ejecuta desde otro sitio
//    se copia allí, se rehace el acceso y se reinicia desde la copia.
// 2. Accesos duplicados, copias viejas del AppImage y accesos rotos.
// 3. Actualización (solo AppImage): descarga e instala con progreso y reinicia.
// 4. Primer arranque tras instalar/actualizar: `cli doctor`; si falta algo
//    obligatorio se avisa y se abre el Diagnóstico.

const STARTUP_STATE_FILE = 'startup-state.json';
const STARTUP_DOCTOR_TIMEOUT_MS = 20000;

function startupStatePath() {
  try {
    return path.join(app.getPath('userData'), STARTUP_STATE_FILE);
  } catch {
    return null;
  }
}

function readStartupState() {
  const file = startupStatePath();
  if (!file) return {};
  try {
    return JSON.parse(fs.readFileSync(file, 'utf8')) || {};
  } catch {
    return {};
  }
}

function writeStartupState(state) {
  const file = startupStatePath();
  if (!file) return;
  try {
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, JSON.stringify(state, null, 2));
  } catch (error) {
    console.error('No se pudo guardar el estado de arranque:', error);
  }
}

/** Entorno sin las variables del AppImage actual (su montaje desaparece al salir). */
function cleanEnvForRelaunch() {
  const env = { ...process.env };
  const appDir = env.APPDIR;
  for (const key of ['APPDIR', 'APPIMAGE', 'ARGV0', 'OWD']) delete env[key];
  if (appDir) {
    for (const key of ['PATH', 'LD_LIBRARY_PATH', 'XDG_DATA_DIRS', 'GSETTINGS_SCHEMA_DIR', 'QT_PLUGIN_PATH']) {
      if (env[key]) {
        env[key] = env[key].split(':').filter((p) => p && !p.startsWith(appDir)).join(':');
      }
    }
  }
  return env;
}

function relaunchAppImage(appImagePath) {
  launcherLog.info('launcher', `Reiniciando desde ${appImagePath}`);
  try {
    // El proceso nuevo no debe heredar nada del montaje del AppImage actual:
    // ni el cwd ni los descriptores abiertos (recursos de Electron y el fd del
    // runtime). Si no, el FUSE viejo queda colgado tras salir (QA
    // 2026-12-06). bash cierra todo descriptor > 2 antes del exec.
    const closeFdsAndExec =
      'for fd in /proc/$$/fd/*; do n=${fd##*/}; [ "$n" -gt 2 ] 2>/dev/null && eval "exec $n>&-" 2>/dev/null; done; exec "$0"';
    const useBash = fs.existsSync('/bin/bash');
    const child = spawn(useBash ? '/bin/bash' : appImagePath, useBash ? ['-c', closeFdsAndExec, appImagePath] : [], {
      detached: true,
      stdio: 'ignore',
      env: cleanEnvForRelaunch(),
      cwd: os.homedir(),
    });
    child.unref();
  } catch (error) {
    launcherLog.error('launcher', `No se pudo reiniciar: ${error}`);
    return false;
  }
  setTimeout(() => app.exit(0), 300);
  return true;
}

function megabytes(bytes) {
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

/** Descarga e instala la actualización mostrando el progreso en el splash. */
async function runStartupUpdate(step) {
  if (updateInstallInFlight) return { success: false, error: 'update-in-progress' };
  updateInstallInFlight = true;
  try {
    const manifest = await fetchUpdateManifest();
    if (!manifest) return { success: false, error: 'manifest-unavailable' };
    const version = `v${manifest.version}`;
    let lastSent = 0;
    const result = await installUpdate({
      manifest,
      localVersion: app.getVersion(),
      appImagePath: process.env.APPIMAGE,
      onProgress: ({ received, total }) => {
        const now = Date.now();
        const finished = typeof total === 'number' && total > 0 && received >= total;
        if (!finished && now - lastSent < 200) return;
        lastSent = now;
        const percent = typeof total === 'number' && total > 0 ? Math.min(100, Math.round((received / total) * 100)) : null;
        step(
          finished ? `Verificando ${version}…` : `Descargando ${version}…`,
          percent === null ? megabytes(received) : `${percent}% · ${megabytes(received)} de ${megabytes(total)}`,
          { blocking: true, percent }
        );
      },
    });
    return { ...result, remoteVersion: manifest.version };
  } finally {
    updateInstallInFlight = false;
  }
}

/** `cli doctor` con tiempo límite. Devuelve el JSON o null. */
async function runStartupDoctor() {
  let timer;
  try {
    const result = await Promise.race([
      runCli(['doctor']),
      new Promise((_, reject) => {
        timer = setTimeout(() => reject(new Error('timeout')), STARTUP_DOCTOR_TIMEOUT_MS);
      }),
    ]);
    return JSON.parse(result.stdout);
  } catch (error) {
    launcherLog.warn('launcher', `Comprobación del sistema al arrancar sin resultado: ${error}`);
    return null;
  } finally {
    clearTimeout(timer);
  }
}

async function runStartupSequence() {
  startupSplashActive = true;
  createSplashWindow();
  const localVersion = app.getVersion();
  const step = (message, detail = '', extra = {}) =>
    sendSplashStatus({ status: 'step', message, detail, localVersion, ...extra });

  step('Verificando la instalación…', '', { blocking: true });

  // 1. Carpeta fija del AppImage.
  const plan = planRelocation();
  if (plan.action === 'relocate') {
    step('Instalando el launcher en su carpeta…', plan.target, { blocking: true });
    const moved = relocateAppImage({ source: plan.source, target: plan.target });
    launcherLog.log(moved.success ? 'info' : 'error', 'launcher', `AppImage → carpeta fija: ${moved.success ? 'ok' : moved.error}`, {
      from: plan.source,
      to: plan.target,
      removedSource: moved.removedSource,
    });
    if (moved.success) {
      require('./desktop-entry.cjs').ensureDesktopEntry({ env: { ...process.env, APPIMAGE: moved.target } });
      step('Reiniciando desde la carpeta nueva…', '', { blocking: true });
      if (relaunchAppImage(moved.target)) return;
    }
  }

  // 2. Accesos duplicados y restos de instalaciones viejas.
  const desktopEntry = require('./desktop-entry.cjs').ensureDesktopEntry();
  console.log(`[DesktopEntry] ${desktopEntry.status}${desktopEntry.removed && desktopEntry.removed.length ? ' (duplicados retirados: ' + desktopEntry.removed.join(', ') + ')' : ''}${desktopEntry.error ? ': ' + desktopEntry.error : ''}`);
  if (process.env.APPIMAGE) {
    const strays = removeFiles(findStrayAppImages());
    const broken = removeFiles(findBrokenDesktopShortcuts());
    if (strays.length || broken.length) {
      launcherLog.info('launcher', 'Limpieza de instalaciones viejas', { appImages: strays, desktopShortcuts: broken });
    }
  }

  // 3. Actualización automática (solo AppImage).
  let versionStatus = null;
  // Protección anti-bucle: si el arranque anterior instaló la versión R y aun
  // así seguimos en otra, el AppImage publicado no coincide con su
  // latest.json; no se reintenta en este arranque.
  const priorState = readStartupState();
  let skipAutoUpdate = false;
  if (priorState.justUpdatedTo) {
    if (priorState.justUpdatedTo !== localVersion) {
      skipAutoUpdate = true;
      launcherLog.error('launcher', `Se instaló v${priorState.justUpdatedTo} pero arrancó v${localVersion}; no se reintenta la actualización`);
    }
    writeStartupState({ ...priorState, justUpdatedTo: undefined });
  }
  if (process.env.APPIMAGE && pref('checkUpdates') && !skipAutoUpdate) {
    step('Buscando actualizaciones…', '', { blocking: true });
    const info = await resolveUpdateInfo({ force: true });
    if (info.status === 'update-available') {
      const result = await runStartupUpdate(step);
      if (result.success) {
        step(`Actualizado a v${result.remoteVersion}`, 'Reiniciando…', { blocking: true, percent: 100 });
        writeStartupState({ ...readStartupState(), lastVersion: localVersion, pendingCheck: true, justUpdatedTo: result.remoteVersion });
        if (relaunchAppImage(process.env.APPIMAGE)) return;
      }
      launcherLog.error('launcher', `La actualización al arrancar falló: ${result.error}`);
      versionStatus = { status: 'update-failed', error: result.error, localVersion, remoteVersion: info.remoteVersion };
    } else if (info.status === 'up-to-date') {
      versionStatus = info;
    }
  }

  // 4. Comprobación del sistema en el primer arranque tras instalar/actualizar.
  const state = readStartupState();
  let missing = null;
  if (state.lastVersion !== localVersion || state.pendingCheck || state.lastDoctorOk === false) {
    step('Comprobando el sistema…', 'Wine, Gamescope, DXVK y componentes de los juegos', { blocking: true });
    const doctor = await runStartupDoctor();
    if (doctor && doctor.all_required_ok === false) {
      missing = Array.isArray(doctor.missing_required) ? doctor.missing_required : [];
    }
    writeStartupState({ ...readStartupState(), lastVersion: localVersion, pendingCheck: false, lastDoctorOk: doctor ? !missing : state.lastDoctorOk, checkedAt: new Date().toISOString() });
  }

  createWindow();
  if (missing) {
    openDoctorOnReveal = true;
    const names = missing.map((m) => (typeof m === 'string' ? m : m.label || m.id)).filter(Boolean);
    sendSplashStatus({
      status: 'attention',
      localVersion,
      message: 'Faltan componentes del sistema',
      detail: names.length ? `${names.join(', ')}. Al continuar se abre el Diagnóstico para repararlo.` : 'Al continuar se abre el Diagnóstico para repararlo.',
    });
    return; // espera a «Continuar» (sin cierre automático)
  }

  // Pase lo que pase, la app principal aparece como máximo a los 6 s.
  splashFallbackTimer = setTimeout(() => {
    splashFallbackTimer = null;
    forceShowMainWindow();
  }, SPLASH_MAX_MS);

  if (versionStatus) {
    sendSplashStatus(versionStatus);
  } else {
    checkVersionAndNotify().catch((error) => {
      console.error('[Splash] checkVersionAndNotify falló:', error);
    });
  }
}

app.whenReady().then(() => {
  runStartupSequence().catch((error) => {
    console.error('[Arranque] la secuencia de inicio falló:', error);
    if (!mainWindow || mainWindow.isDestroyed()) createWindow();
    revealMainWindow('startup-error');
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

function minimizeForGame() {
  if (!pref('minimizeOnPlay')) return false;
  if (!mainWindow || mainWindow.isDestroyed() || mainWindow.isMinimized()) return false;
  mainWindow.minimize();
  return true;
}

function restoreAfterGame() {
  if (!mainWindow || mainWindow.isDestroyed()) return;
  if (mainWindow.isMinimized()) mainWindow.restore();
  mainWindow.show();
  mainWindow.focus();
}

const VALID_DISPLAY_MODES = ['fullscreen_fsr', 'fullscreen_int', 'window_640', 'window_960', 'window_1280'];

ipcMain.handle('launch-game', async (_event, payload) => {
  try {
    const { gameId, displayMode = 'fullscreen_fsr', language = 'en', title, coverKey } = payload;
    // Solo los modos que entiende el backend; cualquier otro cae a FSR.
    const backendMode = VALID_DISPLAY_MODES.includes(displayMode) ? displayMode : 'fullscreen_fsr';

    let backendLang = 'es';
    if (language === 'en_US' || language === 'en') backendLang = 'en';
    if (language === 'ja_JP' || language === 'ja') backendLang = 'ja';

    // Nombre e icono del juego en el dock (ver game-desktop-entry.cjs).
    const safeCover = typeof coverKey === 'string' && /^[A-Za-z0-9_]+$/.test(coverKey) ? coverKey : null;
    const gameEntry = ensureGameDesktopEntry({
      gameId,
      name: typeof title === 'string' && title ? title : String(gameId).toUpperCase(),
      coverPath: safeCover ? path.join(__dirname, '../dist/covers', `${safeCover}.jpg`) : null,
      execPath: process.env.APPIMAGE || path.join(PROJECT_DIR, 'launch.sh'),
      nativeImage,
    });
    if (gameEntry.status === 'failed') console.warn(`[GameEntry] ${gameId}: ${gameEntry.error}`);

    // Mientras se juega, el launcher se minimiza: Chromium deja de pintar y
    // estrangula la página (el fondo animado ya se pausa), así que no compite
    // con el juego. Sigue vivo para seguir la partida y registrar el tiempo.
    // Preferencia «minimizeOnPlay» (TOUHOU_KEEP_WINDOW=1 la fija a desactivada).
    const minimized = minimizeForGame();
    const launchStartedAt = Date.now();
    discordPresence.setActivity(
      buildActivity({
        title: typeof title === 'string' && title ? title : String(gameId).toUpperCase(),
        code: String(gameId).toUpperCase(),
        startedAt: launchStartedAt,
        coverUrl: safeCover ? `${COVER_BASE_URL}/${safeCover}.jpg` : null,
      })
    );
    let stdout;
    let stderr;
    try {
      ({ stdout, stderr } = await runCli(['launch', gameId, backendMode, backendLang]));
    } finally {
      discordPresence.clear();
      // Al terminar (o si el juego no llegó a arrancar) vuelve al frente para
      // mostrar el resultado o el error.
      if (minimized) restoreAfterGame();
    }
    const result = parseLaunchOutput(stdout, stderr);
    if (!result.success) console.error('launch-game falló:', result.error);
    // El registro del juego existe también cuando todo va bien: la consola lo enlaza.
    const gameLog = path.join(PROJECT_DIR, 'logs', `${gameId}.log`);
    let freshLog = false;
    try {
      freshLog = isFreshLog(fs.statSync(gameLog).mtimeMs, launchStartedAt);
    } catch {
      // Sin log del juego.
    }
    // Un log de la partida anterior no se enlaza ni se resume como si fuera este.
    if (!result.logPath && freshLog) result.logPath = gameLog;
    if (freshLog) {
      // Cómo se lanzó (motor gráfico, Wine, Gamescope…), volcado una vez a la consola.
      try {
        for (const e of launchSummaryEntries(fs.readFileSync(gameLog, 'utf8'))) {
          launcherLog.log(e.level, 'backend', `${String(gameId).toUpperCase()}: ${e.message}`);
        }
      } catch {
        // Ilegible: sin resumen.
      }
    }
    return result;
  } catch (err) {
    console.error('launch-game error:', err);
    return { success: false, error: String(err), logPath: null, logTail: '' };
  }
});

ipcMain.handle('get-launcher-log', () => ({
  entries: launcherLog.entries(),
  filePath: launcherLog.filePath,
  home: os.homedir(),
}));

ipcMain.handle('open-launch-log', async (_event, logPath) => {
  if (!isAllowedLogPath(PROJECT_DIR, logPath) || !fs.existsSync(logPath)) {
    return { success: false, error: 'Log no disponible' };
  }
  const error = await shell.openPath(logPath);
  return error ? { success: false, error } : { success: true };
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
  try {
    // Ruta real del juego según `cli status` (no siempre es games/<id>).
    const { stdout } = await runCli(['status']);
    const entry = JSON.parse(stdout).find((g) => g && g.id === gameId);
    const targetDir = entry && entry.path;
    if (!targetDir || !fs.existsSync(targetDir)) {
      return { success: false, error: 'No se encontró la carpeta del juego.' };
    }
    const error = await shell.openPath(targetDir);
    return error ? { success: false, error } : { success: true, path: targetDir };
  } catch (err) {
    console.error('open-folder error:', err);
    return { success: false, error: String(err) };
  }
});

ipcMain.handle('pick-zip-file', async () => {
  const result = await dialog.showOpenDialog(mainWindow, {
    title: 'Seleccionar archivo comprimido de Touhou Project (.zip, .7z, .rar)',
    properties: ['openFile'],
    filters: [
      { name: 'Archivos de Touhou (.zip, .7z, .rar)', extensions: ['zip', '7z', 'rar'] },
      { name: 'Todos los archivos', extensions: ['*'] },
    ],
  });

  if (!result.canceled && result.filePaths.length > 0) {
    return result.filePaths[0];
  }
  return null;
});

// Selector único de «Añadir juegos»: juegos sueltos y paquetes.
ipcMain.handle('pick-game-archive', async () => {
  const result = await dialog.showOpenDialog(mainWindow, {
    title: 'Elegir un juego (.zip, .7z, .rar) o un paquete de juegos (.tar.zst)',
    properties: ['openFile'],
    filters: [
      { name: 'Juegos y paquetes de Touhou', extensions: ['zip', '7z', 'rar', 'zst'] },
      { name: 'Un juego (.zip, .7z, .rar)', extensions: ['zip', '7z', 'rar'] },
      { name: 'Paquete de juegos (.tar.zst)', extensions: ['zst'] },
      { name: 'Todos los archivos', extensions: ['*'] },
    ],
  });
  return !result.canceled && result.filePaths.length > 0 ? result.filePaths[0] : null;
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

ipcMain.handle('pick-bundle-file', async () => {
  const result = await dialog.showOpenDialog(mainWindow, {
    title: 'Seleccionar bundle de juegos de Touhou (.tar.zst)',
    properties: ['openFile'],
    filters: [
      { name: 'Bundle de juegos (*.tar.zst, *.zst)', extensions: ['tar.zst', 'zst'] },
      { name: 'Todos los archivos', extensions: ['*'] },
    ],
  });

  if (!result.canceled && result.filePaths.length > 0) {
    return result.filePaths[0];
  }
  return null;
});

// Importar un bundle `.tar.zst` puede tardar mucho (≈13 GB), así que usamos un
// timeout amplio y un guard de módulo para impedir importaciones simultáneas.
// El backend imprime el JSON en stdout incluso cuando sale con código 1, por
// eso se parsea stdout antes de decidir que hubo un fallo sin JSON.
const BUNDLE_IMPORT_TIMEOUT_MS = 2 * 60 * 60 * 1000;
let bundleImportInFlight = false;

ipcMain.handle('import-bundle', async (_event, payload) => {
  if (bundleImportInFlight) {
    return {
      success: false,
      error: 'Ya hay una importación de bundle en curso. Esperá a que termine.',
    };
  }

  const { bundlePath, force } = payload || {};

  if (typeof bundlePath !== 'string' || bundlePath.trim().length === 0) {
    return { success: false, error: 'Ruta de bundle inválida.' };
  }

  if (!bundlePath.endsWith('.tar.zst') && !bundlePath.endsWith('.zst')) {
    return { success: false, error: 'El archivo debe terminar en .tar.zst o .zst.' };
  }

  let stat;
  try {
    stat = fs.statSync(bundlePath);
  } catch (error) {
    return {
      success: false,
      error: `No se pudo acceder al bundle: ${error && error.message ? error.message : error}`,
    };
  }

  if (!stat.isFile()) {
    return { success: false, error: 'La ruta del bundle no es un archivo.' };
  }

  bundleImportInFlight = true;

  return new Promise((resolve) => {
    const finish = (result) => {
      bundleImportInFlight = false;
      resolve(result);
    };

    const args = ['cli', 'import-bundle', bundlePath];
    if (force) args.push('--force');

    try {
      execFile(
        LAUNCHER_BIN,
        args,
        {
          cwd: PROJECT_DIR,
          maxBuffer: 10 * 1024 * 1024,
          timeout: BUNDLE_IMPORT_TIMEOUT_MS,
          killSignal: 'SIGTERM',
        },
        (error, stdout, stderr) => {
          const out = String(stdout || '').trim();
          const err = String(stderr || '').trim();

          // Un timeout de execFile marca `killed` y `signal: SIGTERM`.
          if (error && error.killed && error.signal === 'SIGTERM') {
            return finish({
              success: false,
              error:
                'La importación del bundle tardó más de 2 horas y se canceló. ' +
                'Verificá el espacio libre en disco e intentá de nuevo.',
            });
          }

          if (out) {
            try {
              return finish(JSON.parse(out));
            } catch (parseError) {
              console.error('import-bundle JSON parse error:', parseError);
            }
          }

          finish({
            success: false,
            error:
              err ||
              (error && error.message) ||
              'La importación no devolvió datos del backend.',
          });
        }
      );
    } catch (exception) {
      finish({ success: false, error: String(exception) });
    }
  });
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
    // Marca para el backend: un cierre rápido pedido aquí no es un fallo de
    // arranque (sin ella, detener en <5 s relanzaba el juego sin Gamescope).
    try {
      const logsDir = path.join(PROJECT_DIR, 'logs');
      fs.mkdirSync(logsDir, { recursive: true });
      fs.writeFileSync(path.join(logsDir, '.stop-requested'), new Date().toISOString());
    } catch (err) {
      console.warn('stop-game: no se pudo escribir la marca de parada:', err);
    }
    // Solo el prefijo del launcher: sin WINEPREFIX, `wineserver -k` apuntaba a
    // ~/.wine y no detenía el juego. Gamescope se cierra solo al terminar su
    // hijo; antes un `killall gamescope` mataba también sesiones ajenas (Steam).
    execFile(
      wineserverBin,
      ['-k'],
      { env: { ...process.env, WINEPREFIX: path.join(PROJECT_DIR, 'pfx') }, timeout: 15000 },
      () => resolve({ success: true })
    );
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
// Datos de la app para Preferencias (versión y carpeta de datos).
ipcMain.handle('get-app-info', () => ({
  version: app.getVersion(),
  dataDir: PROJECT_DIR,
  appImage: Boolean(process.env.APPIMAGE),
}));
ipcMain.handle('open-data-folder', async () => {
  const error = await shell.openPath(PROJECT_DIR);
  return error ? { success: false, error } : { success: true };
});

// Preferencias: lectura, cambio validado en main y migración única.
ipcMain.handle('get-preferences', () => preferences.get());
ipcMain.handle('set-preference', (_event, key, value) => {
  try {
    return { success: true, ...preferences.set(String(key), value) };
  } catch (err) {
    return { success: false, error: String(err && err.message ? err.message : err), ...preferences.get() };
  }
});
ipcMain.handle('import-preferences', (_event, values) => {
  const imported = preferences.importMissing(values);
  if (imported.length) launcherLog.info('launcher', `Preferencias migradas desde la interfaz: ${imported.join(', ')}`);
  return preferences.get();
});

// Información del sistema (cli sysinfo). La primera consulta de cada sesión
// deja un resumen y los avisos en launcher.log.
let systemSummaryLogged = false;
ipcMain.handle('get-system-info', async () => {
  try {
    const { stdout } = await runCli(['sysinfo']);
    const info = JSON.parse(stdout);
    const summary = summarizeSystem(info);
    if (summary && !systemSummaryLogged) {
      systemSummaryLogged = true;
      launcherLog.info('launcher', summary.line);
      for (const w of summary.warnings) launcherLog.log(w.level, 'launcher', `Aviso del sistema: ${w.message}`);
    }
    return info;
  } catch (err) {
    console.error('get-system-info error:', err);
    return { success: false, error: String(err) };
  }
});

// Paquete completo de registros (cli export-logs) donde elija el usuario.
let lastExportPath = null;
ipcMain.handle('export-logs', async () => {
  const { canceled, filePath } = await dialog.showSaveDialog(mainWindow, {
    title: 'Exportar registros completos',
    defaultPath: path.join(app.getPath('downloads'), exportFileName()),
    filters: [{ name: 'Archivo ZIP', extensions: ['zip'] }],
  });
  if (canceled || !filePath) return { success: false, canceled: true };
  const dest = filePath.toLowerCase().endsWith('.zip') ? filePath : `${filePath}.zip`;
  launcherLog.info('launcher', 'Exportando registros completos…');
  try {
    const { stdout } = await runCli(['export-logs', dest]);
    const res = JSON.parse(stdout);
    if (res.success) {
      lastExportPath = res.path;
      launcherLog.info('launcher', `Registros exportados (${Math.round((res.bytes || 0) / 1024)} KB, ${res.files} archivos)`, { path: res.path });
    }
    return res;
  } catch (err) {
    launcherLog.error('launcher', `No se pudieron exportar los registros: ${err}`);
    return { success: false, error: String(err) };
  }
});

// Solo el último paquete exportado: el renderer no elige rutas arbitrarias.
ipcMain.handle('show-export-in-folder', () => {
  if (!lastExportPath || !fs.existsSync(lastExportPath)) return { success: false, error: 'El archivo ya no existe' };
  shell.showItemInFolder(lastExportPath);
  return { success: true };
});

// Estadísticas de un juego (score.dat verificado + sesiones del launcher).
ipcMain.handle('get-game-stats', async (_event, gameId) => {
  if (typeof gameId !== 'string' || !/^th[0-9]{2,3}$/.test(gameId)) return { success: false, error: 'Juego no válido' };
  try {
    const { stdout } = await runCli(['game-stats', gameId]);
    return JSON.parse(stdout);
  } catch (err) {
    return { success: false, error: String(err) };
  }
});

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

ipcMain.handle('run-repair', async (event) => {
  if (repairInFlight) {
    return {
      success: false,
      error: 'Ya hay una reparación en curso. Esperá a que termine.',
    };
  }

  repairInFlight = true;
  const repairStartedAt = Date.now();
  launcherLog.info('launcher', 'Reparación iniciada');

  return new Promise((resolve) => {
    const finish = (payload) => {
      repairInFlight = false;
      const failed = (payload.results || []).filter((r) => r.status === 'failed');
      const ok = payload.success !== false && failed.length === 0;
      launcherLog.log(
        ok ? 'info' : 'error',
        'launcher',
        `Reparación ${ok ? 'terminada' : 'con errores'} (${Math.round((Date.now() - repairStartedAt) / 1000)} s)`,
        ok ? undefined : { error: payload.error, failed: failed.map((r) => ({ label: r.label, reason: r.reason, hint: r.hint })) }
      );
      resolve(payload);
    };

    try {
      const child = execFile(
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
      // Paso actual de la reparación → barra de progreso del modal.
      const onStep = createRepairProgressParser((step) => {
        launcherLog.info('launcher', `Reparación: paso ${step.index ?? '?'} de ${step.total ?? '?'}: ${step.label || step.kind || ''}`);
        if (!event.sender.isDestroyed()) event.sender.send('repair-progress', step);
      });
      if (child && child.stderr) child.stderr.on('data', onStep);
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
