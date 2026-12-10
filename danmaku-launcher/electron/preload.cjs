const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('danmakuAPI', {
  getGamesStatus: () => ipcRenderer.invoke('get-games-status'),
  launchGame: (payload) => ipcRenderer.invoke('launch-game', payload),
  openLaunchLog: (logPath) => ipcRenderer.invoke('open-launch-log', logPath),
  getLauncherLog: () => ipcRenderer.invoke('get-launcher-log'),
  onLauncherLog: (callback) => {
    if (typeof callback !== 'function') return () => {};
    const listener = (_event, entry) => callback(entry);
    ipcRenderer.on('launcher-log', listener);
    return () => ipcRenderer.removeListener('launcher-log', listener);
  },
  saveConfig: (payload) => ipcRenderer.invoke('save-config', payload),
  openFolder: (gameId) => ipcRenderer.invoke('open-folder', gameId),
  installZip: (zipPath, password) => ipcRenderer.invoke('install-zip', zipPath, password),
  pickZipFile: () => ipcRenderer.invoke('pick-zip-file'),
  pickBundleFile: () => ipcRenderer.invoke('pick-bundle-file'),
  pickGameArchive: () => ipcRenderer.invoke('pick-game-archive'),
  importBundle: (payload) => ipcRenderer.invoke('import-bundle', payload),
  scanDownloads: () => ipcRenderer.invoke('scan-downloads'),
  uninstallGame: (payload) => ipcRenderer.invoke('uninstall-game', payload),
  updatePatches: (gameId) => ipcRenderer.invoke('update-patches', gameId),
  stopGame: (gameId) => ipcRenderer.invoke('stop-game', gameId),
  openExternal: (url) => ipcRenderer.invoke('open-external', url),
  recordTelemetrySession: (payload) => ipcRenderer.invoke('record-telemetry-session', payload),
  getTelemetryStats: (gameId) => ipcRenderer.invoke('get-telemetry-stats', gameId),
  getTelemetryRecent: (payload) => ipcRenderer.invoke('get-telemetry-recent', payload),
  getDoctor: () => ipcRenderer.invoke('get-doctor'),
  getSystemInfo: () => ipcRenderer.invoke('get-system-info'),
  getGameStats: (gameId) => ipcRenderer.invoke('get-game-stats', gameId),
  getAppInfo: () => ipcRenderer.invoke('get-app-info'),
  openDataFolder: () => ipcRenderer.invoke('open-data-folder'),
  getPreferences: () => ipcRenderer.invoke('get-preferences'),
  setPreference: (key, value) => ipcRenderer.invoke('set-preference', key, value),
  importPreferences: (values) => ipcRenderer.invoke('import-preferences', values),
  onPreferencesChanged: (callback) => {
    if (typeof callback !== 'function') return () => {};
    const listener = (_event, snapshot) => callback(snapshot);
    ipcRenderer.on('preferences-changed', listener);
    return () => ipcRenderer.removeListener('preferences-changed', listener);
  },
  exportLogs: () => ipcRenderer.invoke('export-logs'),
  showExportInFolder: () => ipcRenderer.invoke('show-export-in-folder'),
  getRepairPlan: () => ipcRenderer.invoke('get-repair-plan'),
  runRepair: () => ipcRenderer.invoke('run-repair'),
  getUpdateInfo: () => ipcRenderer.invoke('get-update-info'),
  installUpdate: () => ipcRenderer.invoke('install-update'),
  restartApp: () => ipcRenderer.invoke('restart-app'),
  onOpenSystemDoctor: (callback) => {
    if (typeof callback !== 'function') return () => {};
    const listener = () => callback();
    ipcRenderer.on('open-system-doctor', listener);
    return () => ipcRenderer.removeListener('open-system-doctor', listener);
  },
  onUpdateProgress: (callback) => {
    if (typeof callback !== 'function') return () => {};
    const listener = (_event, progress) => callback(progress);
    ipcRenderer.on('update-progress', listener);
    return () => ipcRenderer.removeListener('update-progress', listener);
  },
  onRepairProgress: (callback) => {
    if (typeof callback !== 'function') return () => {};
    const listener = (_event, step) => callback(step);
    ipcRenderer.on('repair-progress', listener);
    return () => ipcRenderer.removeListener('repair-progress', listener);
  },
  isFirstRun: process.env.TOUHOU_FIRST_RUN_EFFECTIVE === '1',
  completeFirstRun: () => ipcRenderer.invoke('first-run-complete'),
});
