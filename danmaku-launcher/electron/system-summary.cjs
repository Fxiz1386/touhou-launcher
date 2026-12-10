'use strict';

// Resumen de una línea de `cli sysinfo` para launcher.log: con él, un
// launcher.log suelto ya dice en qué equipo pasó un fallo.

function summarizeSystem(info) {
  if (!info || info.success === false) return null;
  const gpu = (info.graphics && info.graphics.vulkan_gpus && info.graphics.vulkan_gpus[0]) || null;
  const drm = (info.hardware && info.hardware.gpus && info.hardware.gpus[0]) || null;
  const gpuText = gpu
    ? `${gpu.name}${gpu.driver_info ? ` (${gpu.driver_info})` : ''}`
    : drm
      ? `${drm.vendor} ${drm.kernel_driver} (sin Vulkan)`
      : 'GPU desconocida';
  const parts = [
    info.system && info.system.os,
    info.system && info.system.session ? `sesión ${info.system.session}` : null,
    gpuText,
    info.graphics && info.graphics.vulkan32 ? `Vulkan 32 bits: ${info.graphics.vulkan32.ok ? 'sí' : 'no'}` : null,
    info.wine && info.wine.found ? `${info.wine.version}${info.wine.support_32bit ? '' : ' (sin 32 bits)'}` : 'sin Wine',
    info.prefix && info.prefix.exists ? `DXVK: ${info.prefix.dxvk ? 'sí' : 'no'}` : 'prefijo sin crear',
  ].filter(Boolean);
  const warnings = Array.isArray(info.warnings)
    ? info.warnings
        .filter((w) => w && typeof w.message === 'string')
        .map((w) => ({ level: w.level === 'error' ? 'error' : w.level === 'warn' ? 'warn' : 'info', message: w.message }))
    : [];
  return { line: `Sistema: ${parts.join(' · ')}`, warnings };
}

/** Nombre por defecto del paquete: touhou-launcher-registros-AAAA-MM-DD-HHMM.zip */
function exportFileName(date = new Date()) {
  const p = (n) => String(n).padStart(2, '0');
  return `touhou-launcher-registros-${date.getFullYear()}-${p(date.getMonth() + 1)}-${p(date.getDate())}-${p(date.getHours())}${p(date.getMinutes())}.zip`;
}

module.exports = { summarizeSystem, exportFileName };
