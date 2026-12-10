'use strict';

const path = require('path');

/**
 * Interpreta la salida de `touhou-launcher cli launch`. El backend imprime
 * una línea JSON final (éxito o fallo); cualquier otra línea se ignora.
 * Sin JSON reconocible se trata como fallo con el texto disponible.
 */
function parseLaunchOutput(stdout, stderr = '') {
  const lines = String(stdout || '')
    .split('\n')
    .map((l) => l.trim())
    .filter(Boolean);

  for (let i = lines.length - 1; i >= 0; i -= 1) {
    if (!lines[i].startsWith('{')) continue;
    try {
      const data = JSON.parse(lines[i]);
      if (data && typeof data.success === 'boolean') {
        if (data.success) return { success: true, output: lines[i], session: data };
        return {
          success: false,
          error: String(data.error || 'El juego no pudo iniciarse.'),
          logPath: typeof data.log_path === 'string' ? data.log_path : null,
          logTail: typeof data.log_tail === 'string' ? data.log_tail : '',
        };
      }
    } catch {
      // línea que no es JSON: se sigue buscando
    }
  }

  const detail = String(stderr || '').trim().split('\n').slice(-5).join('\n');
  return {
    success: false,
    error: detail || 'El backend no devolvió resultado al lanzar el juego.',
    logPath: null,
    logTail: '',
  };
}

/** Solo se abren logs dentro de `<proyecto>/logs/` y con extensión .log. */
function isAllowedLogPath(projectDir, candidate) {
  if (!projectDir || typeof candidate !== 'string' || !candidate) return false;
  const logsDir = path.resolve(projectDir, 'logs');
  const resolved = path.resolve(candidate);
  return resolved.startsWith(logsDir + path.sep) && resolved.endsWith('.log');
}

/**
 * Líneas propias del backend (`[launcher] ...`) de un log de juego, ya con
 * su nivel: lo que lleva «AVISO» sale como aviso. Se leen una sola vez al
 * terminar la partida (nunca en vivo) para no competir con el juego.
 */
function launchSummaryEntries(logText, max = 40) {
  if (typeof logText !== 'string') return [];
  return logText
    .split('\n')
    .filter((l) => l.startsWith('[launcher] '))
    .slice(0, max)
    .map((l) => {
      const message = l.slice('[launcher] '.length).trim();
      return { level: /AVISO/.test(message) ? 'warn' : 'info', message };
    });
}

/**
 * ¿El log del juego se escribió en este lanzamiento? Si el backend falla antes
 * de crearlo (p. ej. al aplicar la configuración), el archivo es el de la
 * partida anterior y no debe mostrarse ni enlazarse como el actual. Se admite
 * 2 s de margen por la resolución del sistema de archivos.
 */
function isFreshLog(mtimeMs, startedAt) {
  return Number.isFinite(mtimeMs) && Number.isFinite(startedAt) && mtimeMs >= startedAt - 2000;
}

module.exports = { parseLaunchOutput, isAllowedLogPath, launchSummaryEntries, isFreshLog };
