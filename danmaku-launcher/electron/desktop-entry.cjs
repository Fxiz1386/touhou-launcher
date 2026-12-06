'use strict';

// Integración con el menú de aplicaciones al ejecutar desde AppImage:
// escribe ~/.local/share/applications/touhou-launcher.desktop apuntando al
// AppImage actual y copia el icono. Idempotente: solo reescribe si cambió.

const fs = require('fs');
const path = require('path');
const os = require('os');

const DESKTOP_NAME = 'touhou-launcher.desktop';
const ICON_NAME = 'touhou-launcher';

function quoteExec(p) {
  // Especificación Desktop Entry: rutas con espacios/caracteres especiales entre comillas.
  return `"${String(p).replace(/(["`$\\])/g, '\\$1')}"`;
}

function buildDesktopEntry(appImagePath) {
  return [
    '[Desktop Entry]',
    'Name=Touhou Project Launcher',
    'Comment=Lanzador optimizado y autocontenido para Touhou Project en Linux',
    `Exec=${quoteExec(appImagePath)} %u`,
    `TryExec=${appImagePath}`,
    `Icon=${ICON_NAME}`,
    'Type=Application',
    'StartupNotify=true',
    'Terminal=false',
    'Categories=Game;ActionGame;ArcadeGame;',
    'Keywords=touhou;danmaku;bullet hell;wine;',
    'StartupWMClass=touhou-launcher',
    'X-AppImage-Integrate=false',
    '',
  ].join('\n');
}

function dataHome(env = process.env) {
  return env.XDG_DATA_HOME || path.join(os.homedir(), '.local', 'share');
}

/**
 * Instala/actualiza el acceso directo. Nunca lanza.
 * Devuelve { status: 'skipped'|'unchanged'|'installed', error? }.
 */
function ensureDesktopEntry({ env = process.env } = {}) {
  try {
    const appImage = env.APPIMAGE;
    if (!appImage) return { status: 'skipped' };
    if (env.TOUHOU_NO_DESKTOP_ENTRY === '1') return { status: 'skipped' };

    const base = dataHome(env);
    const appsDir = path.join(base, 'applications');
    const desktopPath = path.join(appsDir, DESKTOP_NAME);
    const content = buildDesktopEntry(appImage);

    let changed = false;
    const current = fs.existsSync(desktopPath) ? fs.readFileSync(desktopPath, 'utf8') : null;
    if (current !== content) {
      fs.mkdirSync(appsDir, { recursive: true });
      fs.writeFileSync(desktopPath, content, { mode: 0o755 });
      changed = true;
    }

    if (env.APPDIR) {
      const iconSrc = path.join(env.APPDIR, 'touhou-launcher.png');
      const iconDir = path.join(base, 'icons', 'hicolor', '512x512', 'apps');
      const iconDst = path.join(iconDir, `${ICON_NAME}.png`);
      if (fs.existsSync(iconSrc) && !fs.existsSync(iconDst)) {
        fs.mkdirSync(iconDir, { recursive: true });
        fs.copyFileSync(iconSrc, iconDst);
        changed = true;
      }
    }

    return { status: changed ? 'installed' : 'unchanged', path: desktopPath };
  } catch (error) {
    return { status: 'failed', error: error && error.message ? error.message : String(error) };
  }
}

module.exports = { buildDesktopEntry, ensureDesktopEntry, DESKTOP_NAME };
