'use strict';

// Identidad de la ventana de cada juego en el dock/menú de tareas.
//
// Bajo Gamescope (backend SDL) el backend anuncia la ventana con el app_id
// «touhou-<id>» (runner.rs: game_window_app_id). GNOME/KDE asocian ese app_id
// con ~/.local/share/applications/touhou-<id>.desktop: aquí se crea ese
// archivo, oculto del menú (NoDisplay), con el nombre del juego y un icono
// recortado de su portada. Sin él, el dock muestra «gamescope» y un icono
// genérico. Idempotente y nunca lanza: si algo falla, el juego arranca igual.

const fs = require('fs');
const path = require('path');
const os = require('os');

const ICON_SIZE = 256;

/** Mismo criterio que runner.rs::game_window_app_id. */
function gameAppId(gameId) {
  const safe = String(gameId).replace(/[^A-Za-z0-9]/g, '').toLowerCase();
  return `touhou-${safe}`;
}

function dataHome(env = process.env) {
  return env.XDG_DATA_HOME || path.join(os.homedir(), '.local', 'share');
}

function quoteExec(p) {
  return `"${String(p).replace(/(["`$\\])/g, '\\$1')}"`;
}

/** Una línea de valor .desktop: sin saltos de línea (no puede inyectar claves). */
function oneLine(value) {
  return String(value).replace(/[\r\n]+/g, ' ').trim();
}

function buildGameDesktopEntry({ appId, name, execPath }) {
  return [
    '[Desktop Entry]',
    'Type=Application',
    `Name=${oneLine(name)}`,
    'Comment=Juego lanzado desde Touhou Launcher',
    `Exec=${quoteExec(execPath)}`,
    `Icon=${appId}`,
    'Terminal=false',
    'NoDisplay=true',
    'Categories=Game;',
    'X-Touhou-Launcher-Game=true',
    '',
  ].join('\n');
}

/**
 * Recorte cuadrado de la portada (vertical 340×500): se toma la franja
 * superior-central, donde suelen estar el personaje y el título.
 * `nativeImage` se inyecta para poder probarlo sin Electron.
 */
function coverToIconPng(nativeImage, coverPath) {
  const image = nativeImage.createFromPath(coverPath);
  if (image.isEmpty()) return null;
  const { width, height } = image.getSize();
  const side = Math.min(width, height);
  const y = Math.max(0, Math.round((height - side) * 0.3));
  const x = Math.max(0, Math.round((width - side) / 2));
  return image
    .crop({ x, y, width: side, height: side })
    .resize({ width: ICON_SIZE, height: ICON_SIZE, quality: 'best' })
    .toPNG();
}

function writeIfChanged(filePath, content, mode) {
  try {
    const current = fs.readFileSync(filePath);
    if (Buffer.isBuffer(content) ? current.equals(content) : current.toString('utf8') === content) {
      return false;
    }
  } catch {
    // No existe todavía.
  }
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  fs.writeFileSync(filePath, content, mode ? { mode } : undefined);
  return true;
}

/**
 * Crea/actualiza touhou-<id>.desktop y su icono.
 * Devuelve { status: 'skipped'|'unchanged'|'installed'|'failed', appId?, error? }.
 */
function ensureGameDesktopEntry({ gameId, name, coverPath, execPath, nativeImage, env = process.env }) {
  try {
    if (process.platform !== 'linux' && !env.TOUHOU_FORCE_DESKTOP_ENTRY) return { status: 'skipped' };
    if (env.TOUHOU_NO_DESKTOP_ENTRY === '1') return { status: 'skipped' };
    if (!gameId || !name || !execPath) return { status: 'skipped' };

    const appId = gameAppId(gameId);
    const base = dataHome(env);
    let changed = writeIfChanged(
      path.join(base, 'applications', `${appId}.desktop`),
      buildGameDesktopEntry({ appId, name, execPath }),
      0o644
    );

    if (coverPath && nativeImage && fs.existsSync(coverPath)) {
      const png = coverToIconPng(nativeImage, coverPath);
      if (png) {
        const iconPath = path.join(base, 'icons', 'hicolor', `${ICON_SIZE}x${ICON_SIZE}`, 'apps', `${appId}.png`);
        changed = writeIfChanged(iconPath, png) || changed;
      }
    }
    return { status: changed ? 'installed' : 'unchanged', appId };
  } catch (error) {
    return { status: 'failed', error: error && error.message ? error.message : String(error) };
  }
}

module.exports = { gameAppId, buildGameDesktopEntry, coverToIconPng, ensureGameDesktopEntry };
