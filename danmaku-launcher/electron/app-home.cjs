'use strict';

// Ubicación fija del AppImage y limpieza de instalaciones viejas.
//
// El AppImage puede arrancar desde cualquier sitio (Descargas, la carpeta de
// Gear Lever, el escritorio…). Si ese archivo se mueve o se borra, el acceso
// del menú queda roto y el actualizador reemplaza una copia que el usuario
// quizá ya no use. Por eso el launcher se instala en una carpeta propia:
//
//   $XDG_DATA_HOME/touhou-launcher/app/TouhouLauncher-x86_64.AppImage
//
// (la misma carpeta de datos que usa el backend dentro del AppImage). Todo es
// best-effort y nunca lanza: si algo falla, el launcher sigue desde donde está.

const fs = require('fs');
const os = require('os');
const path = require('path');

const APPIMAGE_NAME = 'TouhouLauncher-x86_64.AppImage';
const STRAY_NAME_RE = /^TouhouLauncher[^/]*\.AppImage(\.previous)?$/i;

function dataHome(env = process.env) {
  return env.XDG_DATA_HOME || path.join(env.HOME || os.homedir(), '.local', 'share');
}

/** Ruta fija donde vive el AppImage instalado. */
function canonicalAppImagePath(env = process.env) {
  return path.join(dataHome(env), 'touhou-launcher', 'app', APPIMAGE_NAME);
}

function samePath(a, b, fsImpl = fs) {
  try {
    return fsImpl.realpathSync(a) === fsImpl.realpathSync(b);
  } catch {
    return path.resolve(a) === path.resolve(b);
  }
}

/** ¿Es un AppImage tipo 2? Cabecera ELF + firma "AI\x02" en el offset 8. */
function isAppImageFile(filePath, fsImpl = fs) {
  let fd;
  try {
    fd = fsImpl.openSync(filePath, 'r');
    const head = Buffer.alloc(11);
    const read = fsImpl.readSync(fd, head, 0, 11, 0);
    return (
      read === 11 &&
      head[0] === 0x7f && head[1] === 0x45 && head[2] === 0x4c && head[3] === 0x46 &&
      head[8] === 0x41 && head[9] === 0x49 && head[10] === 0x02
    );
  } catch {
    return false;
  } finally {
    if (fd !== undefined) {
      try {
        fsImpl.closeSync(fd);
      } catch {
        /* noop */
      }
    }
  }
}

/** Dentro de un checkout de git (p. ej. dist/ del proyecto): nunca se borra. */
function insideGitCheckout(filePath, fsImpl = fs) {
  let dir = path.dirname(path.resolve(filePath));
  for (let i = 0; i < 6; i += 1) {
    if (fsImpl.existsSync(path.join(dir, '.git'))) return true;
    const parent = path.dirname(dir);
    if (parent === dir) break;
    dir = parent;
  }
  return false;
}

/**
 * Decide qué hacer al arrancar. `relocate` solo cuando se ejecuta un AppImage
 * fuera de la carpeta fija y nada lo impide.
 */
function planRelocation({ env = process.env, fsImpl = fs } = {}) {
  const appImage = env.APPIMAGE;
  const target = canonicalAppImagePath(env);
  if (!appImage) return { action: 'none', reason: 'not-appimage', target };
  if (env.TOUHOU_NO_RELOCATE === '1') return { action: 'none', reason: 'disabled', target };
  if (samePath(appImage, target, fsImpl)) return { action: 'none', reason: 'already-home', target };
  if (!fsImpl.existsSync(appImage)) return { action: 'none', reason: 'source-missing', target };
  return { action: 'relocate', source: appImage, target };
}

/**
 * Copia el AppImage a la carpeta fija (temporal + rename, sin dejar un
 * archivo a medias), conserva la copia anterior como `.previous` y borra el
 * original si es seguro: no está dentro de un checkout de git y es un
 * AppImage de verdad. Devuelve { success, target, removedSource, error? }.
 */
function relocateAppImage({ source, target, fsImpl = fs } = {}) {
  const tmp = `${target}.installing`;
  try {
    fsImpl.mkdirSync(path.dirname(target), { recursive: true });
    if (fsImpl.existsSync(tmp)) fsImpl.unlinkSync(tmp);
    fsImpl.copyFileSync(source, tmp);
    const srcSize = fsImpl.statSync(source).size;
    if (fsImpl.statSync(tmp).size !== srcSize) {
      fsImpl.unlinkSync(tmp);
      return { success: false, target, removedSource: false, error: 'copy-size-mismatch' };
    }
    fsImpl.chmodSync(tmp, 0o755);
    if (fsImpl.existsSync(target)) {
      const previous = `${target}.previous`;
      if (fsImpl.existsSync(previous)) fsImpl.unlinkSync(previous);
      fsImpl.renameSync(target, previous);
    }
    fsImpl.renameSync(tmp, target);
  } catch (error) {
    try {
      if (fsImpl.existsSync(tmp)) fsImpl.unlinkSync(tmp);
    } catch {
      /* noop */
    }
    return { success: false, target, removedSource: false, error: error && error.message ? error.message : String(error) };
  }

  let removedSource = false;
  if (!insideGitCheckout(source, fsImpl) && isAppImageFile(source, fsImpl)) {
    try {
      fsImpl.unlinkSync(source);
      removedSource = true;
    } catch {
      /* solo lectura, otro disco…: se deja donde está */
    }
  }
  return { success: true, target, removedSource };
}

/** Carpetas habituales donde suelen quedar copias viejas del AppImage. */
function strayCandidateDirs(env = process.env) {
  const home = env.HOME || os.homedir();
  return [
    'Downloads', 'Descargas', 'Desktop', 'Escritorio', 'Applications', 'AppImages',
    '.local/bin', '',
  ].map((rel) => path.join(home, rel));
}

/**
 * Copias sueltas del launcher fuera de la carpeta fija (se reconocen por el
 * nombre y por ser AppImages de verdad). Nunca incluye la carpeta fija ni
 * nada dentro de un checkout de git.
 */
function findStrayAppImages({ env = process.env, fsImpl = fs, dirs } = {}) {
  const target = canonicalAppImagePath(env);
  const keep = new Set([path.resolve(target), path.resolve(`${target}.previous`)]);
  const found = [];
  for (const dir of dirs || strayCandidateDirs(env)) {
    let names;
    try {
      names = fsImpl.readdirSync(dir);
    } catch {
      continue;
    }
    for (const name of names) {
      if (!STRAY_NAME_RE.test(name)) continue;
      const full = path.resolve(dir, name);
      if (keep.has(full)) continue;
      if (env.APPIMAGE && samePath(full, env.APPIMAGE, fsImpl)) continue;
      if (insideGitCheckout(full, fsImpl)) continue;
      if (!isAppImageFile(full, fsImpl)) continue;
      found.push(full);
    }
  }
  return found;
}

function removeFiles(paths, fsImpl = fs) {
  const removed = [];
  for (const p of paths) {
    try {
      fsImpl.unlinkSync(p);
      removed.push(p);
    } catch {
      /* noop */
    }
  }
  return removed;
}

/** Carpeta del escritorio (XDG_DESKTOP_DIR o ~/Desktop / ~/Escritorio). */
function desktopDirs(env = process.env, fsImpl = fs) {
  const home = env.HOME || os.homedir();
  const dirs = new Set();
  if (env.XDG_DESKTOP_DIR) dirs.add(env.XDG_DESKTOP_DIR);
  try {
    const conf = fsImpl.readFileSync(path.join(home, '.config', 'user-dirs.dirs'), 'utf8');
    const m = conf.match(/^XDG_DESKTOP_DIR="([^"]+)"/m);
    if (m) dirs.add(m[1].replace('$HOME', home));
  } catch {
    /* noop */
  }
  dirs.add(path.join(home, 'Desktop'));
  dirs.add(path.join(home, 'Escritorio'));
  return [...dirs];
}

/** Ejecutable de una línea Exec= (primer argumento, con o sin comillas). */
function execTarget(content) {
  const line = content.match(/^Exec=(.*)$/m);
  if (!line) return null;
  const raw = line[1].trim();
  if (raw.startsWith('"')) {
    const end = raw.indexOf('"', 1);
    return end > 0 ? raw.slice(1, end).replace(/\\(["`$\\])/g, '$1') : null;
  }
  return raw.split(/\s+/)[0];
}

/**
 * Accesos del launcher en el escritorio que apuntan a un ejecutable que ya no
 * existe (versiones viejas movidas o borradas). Solo los nuestros:
 * StartupWMClass o Icon `touhou-launcher`.
 */
function findBrokenDesktopShortcuts({ env = process.env, fsImpl = fs, dirs } = {}) {
  const broken = [];
  for (const dir of dirs || desktopDirs(env, fsImpl)) {
    let names;
    try {
      names = fsImpl.readdirSync(dir);
    } catch {
      continue;
    }
    for (const name of names) {
      if (!name.endsWith('.desktop')) continue;
      const full = path.join(dir, name);
      let content;
      try {
        content = fsImpl.readFileSync(full, 'utf8');
      } catch {
        continue;
      }
      const ours =
        /^StartupWMClass=touhou-launcher\s*$/m.test(content) || /^Icon=touhou-launcher\s*$/m.test(content);
      if (!ours) continue;
      const exec = execTarget(content);
      if (exec && path.isAbsolute(exec) && !fsImpl.existsSync(exec)) broken.push(full);
    }
  }
  return broken;
}

module.exports = {
  APPIMAGE_NAME,
  canonicalAppImagePath,
  planRelocation,
  relocateAppImage,
  findStrayAppImages,
  findBrokenDesktopShortcuts,
  removeFiles,
  isAppImageFile,
  insideGitCheckout,
  execTarget,
};
