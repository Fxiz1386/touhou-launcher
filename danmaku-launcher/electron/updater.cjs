'use strict';

/**
 * Núcleo del actualizador propio del launcher (sin dependencias de Electron).
 *
 * Flujo previsto:
 *   1. `normalizeManifest` valida y normaliza el `latest.json` de la release.
 *   2. `evaluateUpdate` decide si hay una versión nueva.
 *   3. `downloadToFile` descarga el AppImage a un `.part` y lo renombra.
 *   4. `installUpdate` verifica tamaño/SHA-256, respalda el AppImage actual y
 *      lo reemplaza de forma atómica dentro del mismo sistema de archivos.
 *
 * Todas las funciones de red aceptan `fetchImpl` inyectable para poder
 * probarlas sin red real.
 */

const crypto = require('crypto');
const fs = require('fs');
const path = require('path');

const { compareVersions, parseVersion } = require('./version.cjs');

const DEFAULT_MANIFEST_URL =
  'https://github.com/Fxiz1386/touhou-launcher/releases/latest/download/latest.json';

const DEFAULT_DOWNLOAD_TIMEOUT_MS = 30 * 60 * 1000;
const DEFAULT_DOWNLOAD_IDLE_TIMEOUT_MS = 60 * 1000;

const SHA256_RE = /^[0-9a-f]{64}$/;
const WHITESPACE_RE = /\s/;

/**
 * Valida que la versión del manifiesto sea semver **estricto**: sin espacios
 * (ni al principio/final ni internos) y sin prefijo `v`/`V`. `parseVersion`
 * tolera ambos, así que se comprueban aquí de forma explícita antes de
 * delegar en él para validar pre-release/build.
 *
 * @param {unknown} value
 * @returns {boolean}
 */
function isStrictManifestVersion(value) {
  if (typeof value !== 'string') return false;
  if (value !== value.trim()) return false;
  if (WHITESPACE_RE.test(value)) return false;
  if (value.charAt(0) === 'v' || value.charAt(0) === 'V') return false;
  return parseVersion(value) !== null;
}

/**
 * Un nombre de archivo válido para el AppImage descargado: nombre base (sin
 * separadores), sin componentes de traversal (`..`) y con extensión exacta
 * `.AppImage`.
 *
 * @param {unknown} value
 * @returns {boolean}
 */
function isSafeAppImageFilename(value) {
  if (typeof value !== 'string') return false;
  if (!value || value === '.') return false;
  if (value.includes('/') || value.includes('\\')) return false;
  if (value.includes('..')) return false;
  if (value.includes('\0')) return false;
  return value.endsWith('.AppImage');
}

/**
 * Acepta el manifiesto como objeto o como string JSON. Devuelve una copia
 * normalizada con `sizeBytes` en camelCase y `sha256` en minúsculas, o `null`
 * si cualquier campo obligatorio no cumple el esquema.
 *
 * Acepta tanto `size_bytes` (formato del `latest.json`) como `sizeBytes`
 * (formato ya normalizado) para que sea idempotente.
 *
 * @param {unknown} input
 * @returns {{version: string, notes: string, appimage: {url: string, filename: string, sizeBytes: number, sha256: string}}|null}
 */
function normalizeManifest(input) {
  let data = input;

  if (typeof data === 'string') {
    try {
      data = JSON.parse(data);
    } catch {
      return null;
    }
  }

  if (!data || typeof data !== 'object' || Array.isArray(data)) return null;

  if (!isStrictManifestVersion(data.version)) return null;
  const version = data.version;

  const appimage = data.appimage;
  if (!appimage || typeof appimage !== 'object' || Array.isArray(appimage)) return null;

  if (typeof appimage.url !== 'string') return null;
  const url = appimage.url.trim();
  if (!url) return null;

  let parsedUrl;
  try {
    parsedUrl = new URL(url);
  } catch {
    return null;
  }
  if (parsedUrl.protocol !== 'https:' || !parsedUrl.hostname) return null;

  if (!isSafeAppImageFilename(appimage.filename)) return null;
  const filename = appimage.filename;

  const sizeBytes =
    appimage.size_bytes !== undefined ? appimage.size_bytes : appimage.sizeBytes;
  if (!Number.isInteger(sizeBytes) || sizeBytes <= 0) return null;

  if (typeof appimage.sha256 !== 'string') return null;
  const sha256 = appimage.sha256.trim().toLowerCase();
  if (!SHA256_RE.test(sha256)) return null;

  return {
    version,
    notes: typeof data.notes === 'string' ? data.notes : '',
    appimage: {
      url,
      filename,
      sizeBytes,
      sha256,
    },
  };
}

/**
 * Evalúa un manifiesto contra la versión local.
 *
 * @param {unknown} manifest Manifiesto crudo (objeto/JSON) o normalizado.
 * @param {unknown} localVersion
 * @returns {{status: 'update-available'|'up-to-date'|'invalid', localVersion: string, remoteVersion: string|null, manifest?: object, error?: string}}
 */
function evaluateUpdate(manifest, localVersion) {
  const normalized = normalizeManifest(manifest);
  const local = typeof localVersion === 'string' ? localVersion.trim() : localVersion;

  if (!normalized) {
    return {
      status: 'invalid',
      localVersion: typeof local === 'string' ? local : String(local),
      remoteVersion: null,
      error: 'invalid-manifest',
    };
  }

  if (!parseVersion(local)) {
    return {
      status: 'invalid',
      localVersion: typeof local === 'string' ? local : String(local),
      remoteVersion: normalized.version,
      error: 'invalid-local-version',
    };
  }

  const comparison = compareVersions(normalized.version, local);
  if (comparison === null) {
    return {
      status: 'invalid',
      localVersion: local,
      remoteVersion: normalized.version,
      error: 'invalid-version',
    };
  }

  return {
    status: comparison > 0 ? 'update-available' : 'up-to-date',
    localVersion: local,
    remoteVersion: normalized.version,
    manifest: normalized,
  };
}

/**
 * Calcula el SHA-256 de un archivo. **Síncrono**: lee el archivo completo.
 *
 * @param {string} filePath
 * @returns {string} Hex en minúsculas.
 */
function sha256File(filePath) {
  return crypto.createHash('sha256').update(fs.readFileSync(filePath)).digest('hex');
}

function readContentLength(response) {
  const headers = response && response.headers;
  if (!headers) return null;

  let raw = null;
  try {
    if (typeof headers.get === 'function') raw = headers.get('content-length');
    else if (headers['content-length'] !== undefined) raw = headers['content-length'];
  } catch {
    return null;
  }

  if (raw === null || raw === undefined) return null;
  const total = Number(raw);
  return Number.isFinite(total) && total >= 0 ? total : null;
}

function errorMessage(error) {
  return String(error && error.message ? error.message : error);
}

async function writeAll(handle, buffer) {
  let offset = 0;
  while (offset < buffer.length) {
    const { bytesWritten } = await handle.write(buffer, offset, buffer.length - offset);
    if (!bytesWritten) throw new Error('write-failed');
    offset += bytesWritten;
  }
}

/**
 * Descarga `url` por streaming a `destPath + '.part'` y, al terminar, lo
 * renombra a `destPath`. Nunca lanza: cualquier fallo devuelve
 * `{success:false, error}` y elimina el `.part` incompleto.
 *
 * Protección contra descargas colgadas:
 * - `timeoutMs`: límite total de la operación (incluye espera de headers).
 * - `idleTimeoutMs`: límite sin recibir bytes; se reinicia con cada chunk.
 *
 * Al superar cualquiera de los dos se aborta la lectura y se devuelve
 * `{success:false, error:'timeout'}`.
 *
 * @param {string} url
 * @param {string} destPath
 * @param {object} [options]
 * @param {Function} [options.fetchImpl] Por defecto `globalThis.fetch`.
 * @param {(progress: {received: number, total: number|null}) => void} [options.onProgress]
 * @param {number} [options.timeoutMs] Límite total (30 minutos por defecto).
 * @param {number} [options.idleTimeoutMs] Límite de inactividad (60 s por defecto).
 * @returns {Promise<{success: boolean, bytes: number, error?: string}>}
 */
async function downloadToFile(url, destPath, options = {}) {
  const {
    fetchImpl = globalThis.fetch,
    onProgress,
    timeoutMs = DEFAULT_DOWNLOAD_TIMEOUT_MS,
    idleTimeoutMs = DEFAULT_DOWNLOAD_IDLE_TIMEOUT_MS,
  } = options || {};

  const partPath = `${destPath}.part`;
  const totalTimeoutMs =
    Number.isFinite(timeoutMs) && timeoutMs > 0 ? timeoutMs : DEFAULT_DOWNLOAD_TIMEOUT_MS;
  const idleLimitMs =
    Number.isFinite(idleTimeoutMs) && idleTimeoutMs > 0
      ? idleTimeoutMs
      : DEFAULT_DOWNLOAD_IDLE_TIMEOUT_MS;

  let received = 0;
  let handle = null;
  let reader = null;
  let totalTimer = null;
  let idleTimer = null;
  let timedOut = false;
  let rejectTimeout = null;

  const timeoutPromise = new Promise((_, reject) => {
    rejectTimeout = reject;
  });
  // Se usa en varias carreras; este catch evita unhandled si rechaza entre una
  // carrera y la siguiente.
  timeoutPromise.catch(() => {});

  const clearTimers = () => {
    if (totalTimer) {
      clearTimeout(totalTimer);
      totalTimer = null;
    }
    if (idleTimer) {
      clearTimeout(idleTimer);
      idleTimer = null;
    }
  };

  const controller = typeof AbortController !== 'undefined' ? new AbortController() : null;

  const cancelReader = () => {
    if (!reader) return;
    try {
      const cancellation = reader.cancel();
      if (cancellation && typeof cancellation.catch === 'function') {
        cancellation.catch(() => {});
      }
    } catch {
      /* noop */
    }
  };

  const triggerTimeout = () => {
    if (timedOut) return;
    timedOut = true;
    clearTimers();
    if (controller) {
      try {
        controller.abort();
      } catch {
        /* noop */
      }
    }
    cancelReader();
    if (rejectTimeout) rejectTimeout(new Error('timeout'));
  };

  const resetIdleTimer = () => {
    if (timedOut) return;
    if (idleTimer) clearTimeout(idleTimer);
    idleTimer = setTimeout(triggerTimeout, idleLimitMs);
  };

  const reportProgress = (total) => {
    if (typeof onProgress !== 'function') return;
    try {
      onProgress({ received, total });
    } catch {
      /* El callback de progreso nunca debe romper la descarga. */
    }
  };

  try {
    if (typeof fetchImpl !== 'function') throw new Error('fetch-unavailable');
    if (typeof destPath !== 'string' || !destPath) throw new Error('invalid-destination');

    totalTimer = setTimeout(triggerTimeout, totalTimeoutMs);
    resetIdleTimer();

    await fs.promises.mkdir(path.dirname(destPath), { recursive: true });

    const response = await Promise.race([
      Promise.resolve().then(() =>
        fetchImpl(url, controller ? { signal: controller.signal } : undefined),
      ),
      timeoutPromise,
    ]);
    if (timedOut) throw new Error('timeout');

    const status = response && typeof response.status === 'number' ? response.status : 200;
    if (!response || response.ok === false || status >= 400) {
      throw new Error(`http-${response && response.status ? response.status : 'error'}`);
    }

    const total = readContentLength(response);
    handle = await fs.promises.open(partPath, 'w');

    if (response.body && typeof response.body.getReader === 'function') {
      reader = response.body.getReader();
      for (;;) {
        const { done, value } = await Promise.race([reader.read(), timeoutPromise]);
        if (timedOut) throw new Error('timeout');
        if (done) break;
        if (!value) continue;
        const buffer = Buffer.isBuffer(value) ? value : Buffer.from(value);
        if (!buffer.length) continue;
        resetIdleTimer();
        await writeAll(handle, buffer);
        received += buffer.length;
        reportProgress(total);
      }
      reader = null;
    } else if (response.body && typeof response.body[Symbol.asyncIterator] === 'function') {
      const iterator = response.body[Symbol.asyncIterator]();
      for (;;) {
        const { done, value } = await Promise.race([iterator.next(), timeoutPromise]);
        if (timedOut) throw new Error('timeout');
        if (done) break;
        if (!value) continue;
        const buffer = Buffer.isBuffer(value) ? value : Buffer.from(value);
        if (!buffer.length) continue;
        resetIdleTimer();
        await writeAll(handle, buffer);
        received += buffer.length;
        reportProgress(total);
      }
    } else if (typeof response.arrayBuffer === 'function') {
      const buffer = Buffer.from(await Promise.race([response.arrayBuffer(), timeoutPromise]));
      if (timedOut) throw new Error('timeout');
      if (buffer.length) {
        resetIdleTimer();
        await writeAll(handle, buffer);
        received += buffer.length;
        reportProgress(total);
      }
    }

    await handle.close();
    handle = null;
    if (timedOut) throw new Error('timeout');
    await fs.promises.rename(partPath, destPath);
    return { success: true, bytes: received };
  } catch (error) {
    cancelReader();
    if (handle) {
      try {
        await handle.close();
      } catch {
        /* noop */
      }
    }
    try {
      await fs.promises.unlink(partPath);
    } catch {
      /* El .part puede no existir. */
    }
    return {
      success: false,
      bytes: received,
      error: timedOut ? 'timeout' : errorMessage(error),
    };
  } finally {
    clearTimers();
  }
}

function safeUnlink(fsImpl, filePath) {
  try {
    fsImpl.unlinkSync(filePath);
  } catch {
    /* noop */
  }
}

/**
 * Instala una actualización validada sobre `appImagePath`.
 *
 * @param {object} options
 * @param {unknown} options.manifest Manifiesto crudo o normalizado.
 * @param {string} options.localVersion Versión actualmente ejecutándose.
 * @param {string} options.appImagePath Ruta del AppImage actual.
 * @param {Function} [options.fetchImpl] Fetch inyectable.
 * @param {(progress: {received: number, total: number|null}) => void} [options.onProgress]
 * @param {object} [options.fsImpl] Implementación de `fs` (métodos síncronos)
 *   para pruebas; por defecto el módulo `fs` real.
 * @returns {Promise<{success: boolean, installedPath?: string, backupPath?: string, error?: string}>}
 */
async function installUpdate(options = {}) {
  const {
    manifest,
    localVersion,
    appImagePath,
    fetchImpl = globalThis.fetch,
    onProgress,
    fsImpl = fs,
  } = options || {};

  const normalized = normalizeManifest(manifest);
  if (!normalized) return { success: false, error: 'invalid-manifest' };

  const local = typeof localVersion === 'string' ? localVersion.trim() : localVersion;
  if (!parseVersion(local)) return { success: false, error: 'invalid-local-version' };

  if (typeof appImagePath !== 'string' || !appImagePath) {
    return { success: false, error: 'invalid-appimage-path' };
  }

  try {
    if (!fsImpl.existsSync(appImagePath)) {
      return { success: false, error: 'appimage-not-found' };
    }
    if (!fsImpl.statSync(appImagePath).isFile()) {
      return { success: false, error: 'appimage-not-found' };
    }
  } catch {
    return { success: false, error: 'appimage-not-found' };
  }

  const comparison = compareVersions(normalized.version, local);
  if (comparison === null) return { success: false, error: 'invalid-local-version' };
  if (comparison <= 0) return { success: false, error: 'no-update' };

  const directory = path.dirname(appImagePath);
  const baseName = path.basename(appImagePath);
  const tempPath = path.join(directory, `.${baseName}.update-${normalized.version}.part`);
  const backupPath = `${appImagePath}.previous`;

  // Restos de un intento anterior (el temporal nunca debe reutilizarse).
  safeUnlink(fsImpl, tempPath);
  safeUnlink(fsImpl, `${tempPath}.part`);

  const download = await downloadToFile(normalized.appimage.url, tempPath, {
    fetchImpl,
    onProgress,
    timeoutMs: DEFAULT_DOWNLOAD_TIMEOUT_MS,
    idleTimeoutMs: DEFAULT_DOWNLOAD_IDLE_TIMEOUT_MS,
  });
  if (!download.success) {
    safeUnlink(fsImpl, tempPath);
    return { success: false, error: download.error || 'download-failed' };
  }

  let size;
  try {
    size = fsImpl.statSync(tempPath).size;
  } catch {
    safeUnlink(fsImpl, tempPath);
    return { success: false, error: 'stat-failed' };
  }
  if (size !== normalized.appimage.sizeBytes) {
    safeUnlink(fsImpl, tempPath);
    return { success: false, error: 'size-mismatch' };
  }

  let digest;
  try {
    digest = sha256File(tempPath);
  } catch {
    safeUnlink(fsImpl, tempPath);
    return { success: false, error: 'hash-failed' };
  }
  if (digest !== normalized.appimage.sha256) {
    safeUnlink(fsImpl, tempPath);
    return { success: false, error: 'sha256-mismatch' };
  }

  try {
    fsImpl.chmodSync(tempPath, 0o755);
  } catch {
    safeUnlink(fsImpl, tempPath);
    return { success: false, error: 'chmod-failed' };
  }

  // Respaldar el AppImage actual (reemplaza un `.previous` anterior).
  try {
    if (fsImpl.existsSync(backupPath)) fsImpl.unlinkSync(backupPath);
    fsImpl.renameSync(appImagePath, backupPath);
  } catch {
    safeUnlink(fsImpl, tempPath);
    return { success: false, error: 'backup-failed' };
  }

  try {
    fsImpl.renameSync(tempPath, appImagePath);
  } catch {
    // Restaurar el original para no dejar al usuario sin ejecutable.
    try {
      fsImpl.renameSync(backupPath, appImagePath);
    } catch {
      /* Si el restore falla, el error original sigue siendo la respuesta. */
    }
    safeUnlink(fsImpl, tempPath);
    return { success: false, error: 'install-failed' };
  }

  return { success: true, installedPath: appImagePath, backupPath };
}

module.exports = {
  DEFAULT_MANIFEST_URL,
  normalizeManifest,
  evaluateUpdate,
  sha256File,
  downloadToFile,
  installUpdate,
};
