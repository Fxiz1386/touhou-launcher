'use strict';

/**
 * Comprobación de actualizaciones del launcher (funciones puras).
 *
 * Este módulo no depende de Electron para poder probarse con `node --test`.
 * `checkLatestVersion` nunca lanza excepciones: cualquier fallo se traduce en
 * `status: 'unknown'`.
 */

const PACKAGE_JSON_URL =
  'https://raw.githubusercontent.com/Fxiz1386/touhou-launcher/main/danmaku-launcher/package.json';
const RELEASES_API_URL =
  'https://api.github.com/repos/Fxiz1386/touhou-launcher/releases/latest';
const RELEASES_PAGE_URL = 'https://github.com/Fxiz1386/touhou-launcher/releases';

// Núcleo sin ceros iniciales: `0` o un número que empieza por 1-9.
const CORE_ID = '(?:0|[1-9]\\d*)';
// Identificador pre-release: numérico sin ceros iniciales o alfanumérico
// (cualquier cosa que contenga una letra o un guion; ahí sí se permiten ceros).
const PRERELEASE_ID = '(?:0|[1-9]\\d*|\\d*[A-Za-z-][0-9A-Za-z-]*)';
// Metadatos de build: no admiten identificadores vacíos.
const BUILD_ID = '[0-9A-Za-z-]+';

const VERSION_RE = new RegExp(
  `^(${CORE_ID})\\.(${CORE_ID})\\.(${CORE_ID})` +
    `(?:-(${PRERELEASE_ID}(?:\\.${PRERELEASE_ID})*))?` +
    `(?:\\+(${BUILD_ID}(?:\\.${BUILD_ID})*))?$`,
);

/**
 * Parsea un semver estricto. Tolera el prefijo `v` y sufijos pre-release
 * (`1.2.3-beta.1`) y build (`1.2.3+build.5`). Devuelve `null` si la cadena no
 * es un semver válido, incluyendo núcleos con ceros iniciales (`01.0.0`) y
 * pre-release inválida (`1.0.0-01`, `1.0.0-alpha..1`).
 */
function parseVersion(input) {
  if (typeof input !== 'string') return null;

  let value = input.trim();
  if (!value) return null;
  if (value.charAt(0) === 'v' || value.charAt(0) === 'V') value = value.slice(1);

  const match = VERSION_RE.exec(value);
  if (!match) return null;

  return {
    // Se conservan como strings para no perder precisión con núcleos
    // arbitrariamente grandes (más allá de Number.MAX_SAFE_INTEGER).
    major: match[1],
    minor: match[2],
    patch: match[3],
    prerelease: match[4] ? match[4].split('.') : [],
  };
}

/**
 * Compara dos identificadores numéricos (solo dígitos, sin ceros iniciales)
 * sin convertirlos a `Number`: a igual longitud, el orden lexicográfico
 * coincide con el numérico; a distinta longitud, el más largo es mayor.
 */
function compareNumericIdentifiers(a, b) {
  if (a.length !== b.length) return a.length < b.length ? -1 : 1;
  if (a === b) return 0;
  return a < b ? -1 : 1;
}

function comparePrerelease(a, b) {
  if (a.length === 0 && b.length === 0) return 0;
  // Una versión sin pre-release tiene mayor precedencia.
  if (a.length === 0) return 1;
  if (b.length === 0) return -1;

  const length = Math.max(a.length, b.length);
  for (let i = 0; i < length; i += 1) {
    const left = a[i];
    const right = b[i];
    if (left === undefined) return -1;
    if (right === undefined) return 1;

    const leftNumeric = /^\d+$/.test(left);
    const rightNumeric = /^\d+$/.test(right);

    if (leftNumeric && rightNumeric) {
      const diff = compareNumericIdentifiers(left, right);
      if (diff !== 0) return diff;
    } else if (leftNumeric) {
      return -1;
    } else if (rightNumeric) {
      return 1;
    } else if (left !== right) {
      return left < right ? -1 : 1;
    }
  }

  return 0;
}

/**
 * Compara dos versiones. Devuelve -1, 0 o 1.
 *
 * Criterio para inválidos: si cualquiera de las dos no es un semver válido,
 * devuelve `null` y no intenta ordenarlas (no hay una relación de precedencia
 * definida entre una versión válida y una cadena arbitraria).
 */
function compareVersions(a, b) {
  const left = parseVersion(a);
  const right = parseVersion(b);
  if (!left || !right) return null;

  const majorDiff = compareNumericIdentifiers(left.major, right.major);
  if (majorDiff !== 0) return majorDiff;

  const minorDiff = compareNumericIdentifiers(left.minor, right.minor);
  if (minorDiff !== 0) return minorDiff;

  const patchDiff = compareNumericIdentifiers(left.patch, right.patch);
  if (patchDiff !== 0) return patchDiff;

  return comparePrerelease(left.prerelease, right.prerelease);
}

/**
 * Extrae la versión remota de una respuesta JSON. Acepta package.json
 * (`version`) y la API de releases (`tag_name`, con prefijo `v` opcional).
 * Devuelve `null` si no hay una versión semver utilizable.
 */
function extractRemoteVersion(json) {
  let data = json;

  if (typeof data === 'string') {
    try {
      data = JSON.parse(data);
    } catch {
      return null;
    }
  }
  if (!data || typeof data !== 'object') return null;

  const candidate =
    typeof data.version === 'string'
      ? data.version
      : typeof data.tag_name === 'string'
        ? data.tag_name
        : null;
  if (!candidate) return null;

  let value = candidate.trim();
  if (value.charAt(0) === 'v' || value.charAt(0) === 'V') value = value.slice(1);
  if (!value || !parseVersion(value)) return null;

  return value;
}

function withTimeout(promise, timeoutMs) {
  let timer;
  const timeout = new Promise((resolve) => {
    timer = setTimeout(() => resolve({ timedOut: true }), Math.max(1, timeoutMs));
  });

  return Promise.race([promise, timeout]).finally(() => clearTimeout(timer));
}

async function fetchJson(fetchImpl, url, timeoutMs) {
  const controller = typeof AbortController !== 'undefined' ? new AbortController() : null;

  const request = Promise.resolve()
    .then(() =>
      fetchImpl(url, {
        signal: controller ? controller.signal : undefined,
        headers: {
          Accept: 'application/json',
          'User-Agent': 'touhou-launcher',
        },
      }),
    )
    .then(async (response) => {
      if (!response) return { ok: false, error: 'empty-response' };
      const ok = response.ok !== false && !(typeof response.status === 'number' && response.status >= 400);
      if (!ok) return { ok: false, error: `http-${response.status || 'error'}` };

      try {
        const json = await response.json();
        return { ok: true, json };
      } catch (error) {
        return { ok: false, error: `invalid-json: ${String(error && error.message ? error.message : error)}` };
      }
    })
    .catch((error) => ({ ok: false, error: String(error && error.message ? error.message : error) }));

  try {
    return await withTimeout(request, timeoutMs);
  } finally {
    if (controller) {
      try {
        controller.abort();
      } catch {
        /* noop */
      }
    }
  }
}

/**
 * Comprueba si hay una versión nueva.
 *
 * @param {object} [options]
 * @param {string} [options.localVersion] Versión actual (`app.getVersion()`).
 * @param {string|null} [options.url] Override de la URL de comprobación.
 * @param {Function} [options.fetchImpl] Implementación de fetch inyectable.
 * @param {number} [options.timeoutMs] Timeout duro total (4 s por defecto).
 * @param {boolean} [options.disabled] Desactiva la comprobación.
 * @param {boolean} [options.isOnline] Si es `false`, no se llama a `fetch` y
 *   se devuelve `unknown`/`offline` de inmediato.
 * @returns {Promise<{status: 'up-to-date'|'update-available'|'unknown', localVersion: string, remoteVersion: string|null, updateUrl: string, error?: string}>}
 */
async function checkLatestVersion(options = {}) {
  const {
    localVersion = '0.0.0',
    url = null,
    fetchImpl = globalThis.fetch,
    timeoutMs = 4000,
    disabled = false,
    isOnline = true,
  } = options || {};

  const base = {
    localVersion: typeof localVersion === 'string' ? localVersion : String(localVersion),
    remoteVersion: null,
    updateUrl: RELEASES_PAGE_URL,
  };

  if (disabled) {
    return { ...base, status: 'unknown', error: 'disabled' };
  }
  // Sin conexión no se intenta `fetch` ni se espera el timeout.
  if (isOnline === false) {
    return { ...base, status: 'unknown', error: 'offline' };
  }
  if (typeof fetchImpl !== 'function') {
    return { ...base, status: 'unknown', error: 'fetch-unavailable' };
  }

  const sources = url ? [url] : [PACKAGE_JSON_URL, RELEASES_API_URL];
  const deadline = Date.now() + Math.max(1, Number(timeoutMs) || 4000);
  let lastError = null;

  for (let index = 0; index < sources.length; index += 1) {
    const remaining = deadline - Date.now();
    if (remaining <= 0) {
      lastError = lastError || 'timeout';
      break;
    }

    // Reparte el presupuesto entre las fuentes que quedan para que una fuente
    // colgada no impida probar el fallback dentro del timeout total.
    const sourcesLeft = sources.length - index;
    const budget = sourcesLeft > 1 ? Math.max(1, Math.floor(remaining / sourcesLeft)) : remaining;

    const result = await fetchJson(fetchImpl, sources[index], budget);
    if (result.timedOut) {
      lastError = 'timeout';
      continue;
    }
    if (!result.ok) {
      lastError = result.error || 'request-failed';
      continue;
    }

    const remoteVersion = extractRemoteVersion(result.json);
    if (!remoteVersion) {
      lastError = 'invalid-version';
      continue;
    }

    const comparison = compareVersions(remoteVersion, base.localVersion);
    if (comparison === null) {
      lastError = 'invalid-local-version';
      continue;
    }

    return {
      ...base,
      status: comparison > 0 ? 'update-available' : 'up-to-date',
      remoteVersion,
    };
  }

  return { ...base, status: 'unknown', error: lastError || 'unreachable' };
}

module.exports = {
  PACKAGE_JSON_URL,
  RELEASES_API_URL,
  RELEASES_PAGE_URL,
  parseVersion,
  compareVersions,
  extractRemoteVersion,
  checkLatestVersion,
};
