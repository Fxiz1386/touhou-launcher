'use strict';

/**
 * Caché de la última comprobación de versión.
 *
 * Vive en `app.getPath('userData')/update-check.json`, nunca en el proyecto ni
 * en `launcher-settings.json`. Todas las operaciones ignoran errores (archivo
 * corrupto, sin permisos, disco lleno…): la caché jamás debe impedir el arranque.
 */

const fs = require('fs');
const path = require('path');

const CACHE_FILE_NAME = 'update-check.json';
const CACHE_MAX_AGE_MS = 7 * 24 * 60 * 60 * 1000;

const VALID_STATUSES = new Set(['up-to-date', 'update-available', 'unknown']);
const PERSISTABLE_STATUSES = new Set(['up-to-date', 'update-available']);

function normalizeRemoteVersion(value) {
  if (value === null || value === undefined) return null;
  if (typeof value !== 'string') return undefined;
  const trimmed = value.trim();
  if (!trimmed) return null;
  return trimmed;
}

/**
 * Valida y normaliza una entrada. Devuelve `null` si no es utilizable.
 */
function normalizeEntry(entry) {
  if (!entry || typeof entry !== 'object') return null;

  const checkedAt = typeof entry.checkedAt === 'string' ? entry.checkedAt : null;
  if (!checkedAt || !Number.isFinite(Date.parse(checkedAt))) return null;

  if (typeof entry.localVersion !== 'string' || !entry.localVersion.trim()) return null;
  if (!VALID_STATUSES.has(entry.status)) return null;

  const remoteVersion = normalizeRemoteVersion(entry.remoteVersion);
  if (remoteVersion === undefined) return null;

  return {
    checkedAt: new Date(Date.parse(checkedAt)).toISOString(),
    localVersion: entry.localVersion.trim(),
    remoteVersion,
    status: entry.status,
  };
}

/**
 * Lee la caché. Devuelve la entrada normalizada con `ageMs`, o `null` si no
 * existe, está corrupta o supera `maxAgeMs` (7 días por defecto).
 */
function readUpdateCache(filePath, options = {}) {
  const { now = Date.now(), maxAgeMs = CACHE_MAX_AGE_MS } = options || {};
  if (typeof filePath !== 'string' || !filePath) return null;

  try {
    const raw = fs.readFileSync(filePath, 'utf8');
    if (!raw || !raw.trim()) return null;

    const entry = normalizeEntry(JSON.parse(raw));
    if (!entry) return null;

    const ageMs = now - Date.parse(entry.checkedAt);
    // Una fecha futura indica reloj corrupto o datos manipulados: no se usa.
    if (!Number.isFinite(ageMs) || ageMs < 0) return null;
    if (ageMs > maxAgeMs) return null;

    return {
      ...entry,
      ageMs,
    };
  } catch {
    return null;
  }
}

/**
 * Decide si el resultado de una comprobación debe persistirse. Un `unknown`
 * (red caída, offline, timeout…) no debe pisar una caché previa que quizá
 * contenía una actualización pendiente.
 *
 * @param {object} result Resultado de `checkLatestVersion`.
 * @param {object} [options]
 * @param {string|null} [options.cachePath]
 * @param {boolean} [options.offline]
 * @param {boolean} [options.disabled]
 * @returns {boolean}
 */
function shouldPersistUpdateResult(result, options = {}) {
  const { cachePath, offline = false, disabled = false } = options || {};
  if (!cachePath || offline || disabled) return false;
  if (!result || typeof result !== 'object') return false;
  if (result.error === 'fetch-unavailable') return false;
  return PERSISTABLE_STATUSES.has(result.status);
}

/**
 * Escribe la caché de forma best-effort. Devuelve `true` si se escribió.
 * Los errores se ignoran (nunca lanzan).
 */
function writeUpdateCache(filePath, entry) {
  if (typeof filePath !== 'string' || !filePath) return false;

  try {
    const normalized = normalizeEntry(entry);
    if (!normalized) return false;

    fs.mkdirSync(path.dirname(filePath), { recursive: true });
    fs.writeFileSync(filePath, `${JSON.stringify(normalized, null, 2)}\n`, 'utf8');
    return true;
  } catch {
    return false;
  }
}

module.exports = {
  CACHE_FILE_NAME,
  CACHE_MAX_AGE_MS,
  readUpdateCache,
  shouldPersistUpdateResult,
  writeUpdateCache,
};
