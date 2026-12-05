'use strict';

const fs = require('fs');
const path = require('path');

const MARKER_NAME = '.first-run-done';

/**
 * Decide si esta ejecución es la primera.
 * - `force === '1'` la fuerza (útil para probar sin AppImage).
 * - `force === '0'` la desactiva.
 * - En cualquier otro caso solo es primera si venimos de AppImage/AppDir
 *   (`APPDIR`) y la marca todavía no existe.
 */
function shouldShowFirstRun({ appDir, markerExists, force } = {}) {
  if (force === '1') return true;
  if (force === '0') return false;
  return Boolean(appDir) && !markerExists;
}

function firstRunMarkerPath(projectDir) {
  return path.join(projectDir, MARKER_NAME);
}

/**
 * Escribe la marca de primera ejecución de forma best-effort. Nunca lanza:
 * devuelve `{ success, error? }` para que el llamador decida.
 */
function markFirstRunDone(projectDir) {
  try {
    if (!projectDir) {
      return { success: false, error: 'projectDir vacío' };
    }
    fs.mkdirSync(projectDir, { recursive: true });
    fs.writeFileSync(firstRunMarkerPath(projectDir), new Date().toISOString(), 'utf8');
    return { success: true };
  } catch (error) {
    return { success: false, error: error && error.message ? error.message : String(error) };
  }
}

module.exports = {
  MARKER_NAME,
  shouldShowFirstRun,
  firstRunMarkerPath,
  markFirstRunDone,
};
