'use strict';

// Registro propio del launcher (proceso principal de Electron).
// - Guarda en memoria las últimas `maxEntries` entradas para la consola.
// - Escribe una línea legible por entrada en `<proyecto>/logs/launcher.log`
//   y rota a `launcher.log.1` al superar `maxBytes`.
// - Sustituye la carpeta personal por `~` para que el texto copiado o el
//   archivo se puedan compartir sin exponer el nombre de usuario.
// Nunca lanza: un fallo de disco no debe romper el launcher.

const fs = require('fs');
const os = require('os');
const path = require('path');
const util = require('util');

const LEVELS = ['debug', 'info', 'warn', 'error'];
const SOURCES = ['launcher', 'backend', 'ui'];

function redactHome(text, home = os.homedir()) {
  const s = String(text);
  if (!home || home === '/') return s;
  return s.split(home).join('~');
}

function formatArg(value) {
  if (typeof value === 'string') return value;
  if (value instanceof Error) return value.stack || value.message;
  return util.inspect(value, { depth: 4, breakLength: Infinity });
}

/** Convierte los argumentos de console.* en un solo mensaje. */
function formatArgs(args) {
  return args.map(formatArg).join(' ');
}

function formatLine(entry) {
  const detail = entry.detail === undefined ? '' : ` ${JSON.stringify(entry.detail)}`;
  return `${entry.time} ${entry.level.toUpperCase().padEnd(5)} [${entry.source}] ${entry.message}${detail}\n`;
}

function createLauncherLog({
  filePath = null,
  maxEntries = 500,
  maxBytes = 1024 * 1024,
  home = os.homedir(),
  now = () => new Date(),
} = {}) {
  const entries = [];
  const listeners = new Set();
  let seq = 0;
  let fileOk = Boolean(filePath);

  function writeFile(line) {
    if (!fileOk) return;
    try {
      fs.mkdirSync(path.dirname(filePath), { recursive: true });
      try {
        if (fs.statSync(filePath).size + line.length > maxBytes) {
          fs.renameSync(filePath, `${filePath}.1`);
        }
      } catch {
        // el archivo aún no existe
      }
      fs.appendFileSync(filePath, line);
    } catch {
      // Sin disco no hay archivo, pero la consola sigue funcionando.
      fileOk = false;
    }
  }

  function log(level, source, message, detail) {
    const entry = {
      id: `L${Date.now().toString(36)}_${(seq += 1)}`,
      time: now().toISOString(),
      level: LEVELS.includes(level) ? level : 'info',
      source: SOURCES.includes(source) ? source : 'launcher',
      message: redactHome(message, home),
    };
    if (detail !== undefined) {
      try {
        entry.detail = JSON.parse(redactHome(JSON.stringify(detail), home));
      } catch {
        entry.detail = redactHome(formatArg(detail), home);
      }
    }
    entries.push(entry);
    if (entries.length > maxEntries) entries.splice(0, entries.length - maxEntries);
    writeFile(formatLine(entry));
    for (const fn of listeners) {
      try {
        fn(entry);
      } catch {
        // un oyente roto no detiene el registro
      }
    }
    return entry;
  }

  return {
    log,
    debug: (source, message, detail) => log('debug', source, message, detail),
    info: (source, message, detail) => log('info', source, message, detail),
    warn: (source, message, detail) => log('warn', source, message, detail),
    error: (source, message, detail) => log('error', source, message, detail),
    entries: () => entries.slice(),
    subscribe(fn) {
      listeners.add(fn);
      return () => listeners.delete(fn);
    },
    filePath,
  };
}

/**
 * Duplica console.log/warn/error del proceso principal en el registro.
 * Así todos los mensajes que ya existen en main.cjs quedan guardados sin
 * reescribirlos. Devuelve una función que restaura la consola original.
 */
function captureConsole(logger, target = console) {
  const original = { log: target.log, info: target.info, warn: target.warn, error: target.error };
  const map = { log: 'info', info: 'info', warn: 'warn', error: 'error' };
  for (const method of Object.keys(map)) {
    target[method] = (...args) => {
      original[method].apply(target, args);
      logger.log(map[method], 'launcher', formatArgs(args));
    };
  }
  return () => Object.assign(target, original);
}

/** Últimas `maxLines` líneas no vacías de un texto (stderr del backend). */
function tailLines(text, maxLines = 8) {
  return String(text || '')
    .split('\n')
    .map((l) => l.trimEnd())
    .filter(Boolean)
    .slice(-maxLines)
    .join('\n');
}

module.exports = {
  LEVELS,
  SOURCES,
  createLauncherLog,
  captureConsole,
  formatArgs,
  formatLine,
  redactHome,
  tailLines,
};
