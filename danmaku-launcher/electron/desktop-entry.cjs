'use strict';

// Integración con el menú de aplicaciones al ejecutar desde AppImage:
// escribe ~/.local/share/applications/touhou-launcher.desktop apuntando al
// AppImage actual y copia el icono. Idempotente: solo reescribe si cambió.
// También retira accesos directos duplicados de versiones anteriores
// (touhou.desktop, th12.desktop, los que generan AppImageLauncher/appimaged…)
// para que el menú y el dock muestren una sola entrada.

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
    'Name=Touhou Launcher',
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

// Nombres de versiones anteriores del launcher. Solo se borran si además su
// contenido es claramente nuestro (ver isOurLegacyEntry), nunca solo por nombre.
const LEGACY_NAMES = new Set([
  'touhou.desktop',
  'th12.desktop',
  'danmaku-launcher.desktop',
  'touhou-project-launcher.desktop',
]);

/**
 * ¿Es este .desktop (que no es el nuestro) un duplicado del launcher?
 * - Cualquier entrada que declare nuestra clase de ventana o nuestro icono
 *   (p. ej. appimagekit_<hash>-Touhou_Launcher.desktop de AppImageLauncher).
 * - Los nombres heredados, si mencionan touhou/th12/danmaku.
 */
function isOurLegacyEntry(fileName, content) {
  if (fileName === DESKTOP_NAME || !fileName.endsWith('.desktop')) return false;
  if (/^StartupWMClass=touhou-launcher\s*$/m.test(content)) return true;
  if (/^Icon=touhou-launcher\s*$/m.test(content)) return true;
  if (LEGACY_NAMES.has(fileName) && /touhou|th12|danmaku/i.test(content)) return true;
  return false;
}

/** Borra los duplicados de appsDir. Devuelve los nombres eliminados. Nunca lanza. */
function removeDuplicateEntries(appsDir) {
  const removed = [];
  let names;
  try {
    names = fs.readdirSync(appsDir);
  } catch {
    return removed;
  }
  for (const name of names) {
    const full = path.join(appsDir, name);
    try {
      if (!fs.statSync(full).isFile()) continue;
      if (!isOurLegacyEntry(name, fs.readFileSync(full, 'utf8'))) continue;
      fs.unlinkSync(full);
      removed.push(name);
    } catch {
      // Un archivo ilegible o protegido no debe impedir el arranque.
    }
  }
  return removed;
}

function sameFile(a, b) {
  try {
    return fs.readFileSync(a).equals(fs.readFileSync(b));
  } catch {
    return false;
  }
}

function dataHome(env = process.env) {
  return env.XDG_DATA_HOME || path.join(os.homedir(), '.local', 'share');
}

/**
 * Instala/actualiza el acceso directo y retira duplicados. Nunca lanza.
 * Devuelve { status: 'skipped'|'unchanged'|'installed'|'cleaned', removed?, error? }.
 * Fuera del AppImage solo limpia duplicados: el acceso lo escribe install.sh.
 */
function ensureDesktopEntry({ env = process.env } = {}) {
  try {
    if (env.TOUHOU_NO_DESKTOP_ENTRY === '1') return { status: 'skipped' };

    const base = dataHome(env);
    const appsDir = path.join(base, 'applications');
    const desktopPath = path.join(appsDir, DESKTOP_NAME);
    const removed = removeDuplicateEntries(appsDir);

    const appImage = env.APPIMAGE;
    if (!appImage) return { status: removed.length ? 'cleaned' : 'skipped', removed };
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
      // Se recopia si cambió (icono nuevo en una versión nueva del AppImage).
      if (fs.existsSync(iconSrc) && !sameFile(iconSrc, iconDst)) {
        fs.mkdirSync(iconDir, { recursive: true });
        fs.copyFileSync(iconSrc, iconDst);
        changed = true;
      }
    }

    return { status: changed ? 'installed' : 'unchanged', path: desktopPath, removed };
  } catch (error) {
    return { status: 'failed', error: error && error.message ? error.message : String(error) };
  }
}

module.exports = { buildDesktopEntry, ensureDesktopEntry, isOurLegacyEntry, removeDuplicateEntries, DESKTOP_NAME };
