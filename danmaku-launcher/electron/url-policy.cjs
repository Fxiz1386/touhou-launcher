'use strict';

/**
 * Política de enlaces externos (función pura, sin dependencia de Electron).
 *
 * Solo se permite abrir en el navegador URLs HTTP(S) cuyo hostname coincida
 * exactamente con uno de la lista blanca. El renderer no puede ampliar la
 * lista ni colar hosts con trucos (`github.com.evil`, `user@host`, etc.).
 */

const ALLOWED_EXTERNAL_HOSTS = Object.freeze([
  'moriyashrine.org',
  'www.moriyashrine.org',
  'github.com',
  'www.github.com',
]);

/**
 * @param {unknown} candidate
 * @returns {boolean} `true` solo si es una URL HTTP(S) absoluta hacia un host
 *   permitido.
 */
function isAllowedExternalUrl(candidate) {
  if (typeof candidate !== 'string') return false;

  const value = candidate.trim();
  if (!value) return false;

  let parsed;
  try {
    parsed = new URL(value);
  } catch {
    return false;
  }

  if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') return false;
  // Evita variantes con credenciales incrustadas.
  if (parsed.username || parsed.password) return false;

  return ALLOWED_EXTERNAL_HOSTS.includes(parsed.hostname.toLowerCase());
}

module.exports = {
  ALLOWED_EXTERNAL_HOSTS,
  isAllowedExternalUrl,
};
