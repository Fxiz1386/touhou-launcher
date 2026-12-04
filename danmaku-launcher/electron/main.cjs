const { app, BrowserWindow, ipcMain, dialog, shell } = require('electron');
const path = require('path');
const fs = require('fs');
const os = require('os');
const { execFile, exec } = require('child_process');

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

let mainWindow;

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
    webPreferences: {
      preload: path.join(__dirname, 'preload.cjs'),
      contextIsolation: true,
      nodeIntegration: false,
    },
  });

  mainWindow.webContents.on('console-message', (event, ...args) => {
    const msg = typeof event === 'object' && event?.message !== undefined ? event.message : (args[1] || event);
    console.log(`[Renderer] ${msg}`);
  });

  mainWindow.webContents.on('did-fail-load', (_event, errorCode, errorDescription) => {
    console.error('Failed to load:', errorCode, errorDescription);
  });

  mainWindow.webContents.setWindowOpenHandler(({ url }) => {
    if (url.startsWith('https:') || url.startsWith('http:')) {
      shell.openExternal(url);
    }
    return { action: 'deny' };
  });

  mainWindow.loadFile(path.join(__dirname, '../dist/index.html'));
}

app.whenReady().then(() => {
  createWindow();

  app.on('activate', () => {
    if (BrowserWindow.getAllWindows().length === 0) createWindow();
  });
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
  if (url && (url.startsWith('https://') || url.startsWith('http://'))) {
    await shell.openExternal(url);
    return { success: true };
  }
  return { success: false, error: 'URL no válida' };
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
