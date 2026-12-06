'use strict';

const MARKER = 'TOUHOU_REPAIR_STEP ';

/**
 * Acumula stderr de `cli repair --apply` y devuelve los pasos completos
 * (`TOUHOU_REPAIR_STEP {json}`) a medida que llegan, aunque una línea se
 * parta entre dos trozos.
 */
function createRepairProgressParser(onStep) {
  let buffer = '';
  return (chunk) => {
    buffer += String(chunk);
    const lines = buffer.split('\n');
    buffer = lines.pop() || '';
    for (const line of lines) {
      const idx = line.indexOf(MARKER);
      if (idx === -1) continue;
      try {
        const step = JSON.parse(line.slice(idx + MARKER.length));
        if (Number.isInteger(step.index) && Number.isInteger(step.total)) {
          onStep({
            index: step.index,
            total: step.total,
            id: String(step.id || ''),
            label: String(step.label || ''),
          });
        }
      } catch {
        // línea de progreso malformada: se ignora
      }
    }
  };
}

module.exports = { createRepairProgressParser };
