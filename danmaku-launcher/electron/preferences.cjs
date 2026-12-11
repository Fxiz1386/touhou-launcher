'use strict';

// Preferencias del launcher (no de los juegos: eso es del backend Rust).
// Se guardan en userData/preferences.json. Prioridad: variable de entorno >
// preferencia guardada > valor por defecto. Solo claves de la lista blanca.

const fs = require('node:fs');
const path = require('node:path');

const DEFAULTS = Object.freeze({
  theme: 'dark',
  background: 'sakura',
  minimizeOnPlay: true,
  discordPresence: true,
  checkUpdates: true,
  font: 'default',
  textScale: 1,
});

const isBool = (v) => typeof v === 'boolean';

const VALIDATORS = {
  theme: (v) => v === 'dark' || v === 'light',
  background: (v) => ['sakura', 'danmaku', 'minimal', 'off'].includes(v),
  minimizeOnPlay: isBool,
  discordPresence: isBool,
  checkUpdates: isBool,
  font: (v) => v === 'default' || v === 'dyslexic',
  textScale: (v) => [0.9, 1, 1.15, 1.3].includes(v),
};

// Variables heredadas que siguen mandando (pruebas, empaquetadores).
const ENV_OVERRIDES = {
  minimizeOnPlay: (env) => (env.TOUHOU_KEEP_WINDOW === '1' ? false : undefined),
  discordPresence: (env) => (env.TOUHOU_DISCORD === '0' ? false : undefined),
  checkUpdates: (env) => (env.TOUHOU_UPDATE_DISABLED === '1' ? false : undefined),
};

function isValid(key, value) {
  return Object.prototype.hasOwnProperty.call(VALIDATORS, key) && VALIDATORS[key](value);
}

/** Solo las claves conocidas y con valor válido. */
function sanitize(raw) {
  const out = {};
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return out;
  for (const key of Object.keys(VALIDATORS)) {
    if (isValid(key, raw[key])) out[key] = raw[key];
  }
  return out;
}

/** Valores efectivos y qué claves fija el entorno. */
function resolvePreferences(stored, env = process.env) {
  const values = { ...DEFAULTS, ...sanitize(stored) };
  const locked = {};
  for (const [key, read] of Object.entries(ENV_OVERRIDES)) {
    const forced = read(env);
    if (forced !== undefined) {
      values[key] = forced;
      locked[key] = true;
    }
  }
  return { values, locked };
}

function readStored(filePath) {
  try {
    return sanitize(JSON.parse(fs.readFileSync(filePath, 'utf8')));
  } catch {
    return {};
  }
}

/** Escritura atómica: un cierre a mitad nunca deja el archivo corrupto. */
function writeStored(filePath, stored) {
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  const tmp = `${filePath}.${process.pid}.tmp`;
  fs.writeFileSync(tmp, `${JSON.stringify(sanitize(stored), null, 2)}\n`);
  fs.renameSync(tmp, filePath);
}

function createPreferenceStore({ filePath, env = process.env }) {
  let stored = readStored(filePath);
  const listeners = new Set();
  return {
    get: () => ({ ...resolvePreferences(stored, env), stored: { ...stored } }),
    /** Guarda una clave; error si no es válida o la fija el entorno. */
    set(key, value) {
      if (!isValid(key, value)) throw new Error(`Preferencia no válida: ${key}`);
      if (resolvePreferences(stored, env).locked[key]) throw new Error(`${key} está fijada por el sistema`);
      stored = { ...stored, [key]: value };
      writeStored(filePath, stored);
      const snapshot = resolvePreferences(stored, env);
      for (const fn of listeners) fn(snapshot, key);
      return snapshot;
    },
    /** Migración única desde el renderer (p. ej. localStorage): solo claves ausentes. */
    importMissing(values) {
      const incoming = sanitize(values);
      const missing = Object.keys(incoming).filter((k) => !(k in stored));
      if (missing.length === 0) return [];
      for (const k of missing) stored[k] = incoming[k];
      writeStored(filePath, stored);
      return missing;
    },
    onChange(fn) {
      listeners.add(fn);
      return () => listeners.delete(fn);
    },
  };
}

module.exports = { DEFAULTS, sanitize, resolvePreferences, readStored, writeStored, createPreferenceStore };
