'use strict';

const test = require('node:test');
const assert = require('node:assert');
const { summarizeSystem, exportFileName } = require('./system-summary.cjs');

const INFO = {
  success: true,
  system: { os: 'Fedora Linux 44', session: 'wayland' },
  hardware: { gpus: [{ vendor: 'AMD', kernel_driver: 'amdgpu' }] },
  graphics: { vulkan_gpus: [{ name: 'AMD Radeon 610M', driver_info: 'Mesa 26.2.8' }], vulkan32: { ok: false } },
  wine: { found: true, version: 'wine-11.22', support_32bit: true },
  prefix: { exists: true, dxvk: false },
  warnings: [{ level: 'warn', message: 'Falta el driver Vulkan de 32 bits' }, { level: 'raro', message: 'x' }, { nada: 1 }],
};

test('resumen de una línea con lo que importa para jugar', () => {
  const r = summarizeSystem(INFO);
  assert.strictEqual(
    r.line,
    'Sistema: Fedora Linux 44 · sesión wayland · AMD Radeon 610M (Mesa 26.2.8) · Vulkan 32 bits: no · wine-11.22 · DXVK: no'
  );
  assert.deepStrictEqual(r.warnings, [
    { level: 'warn', message: 'Falta el driver Vulkan de 32 bits' },
    { level: 'info', message: 'x' },
  ]);
});

test('sin Vulkan ni Wine, y respuestas inválidas', () => {
  const r = summarizeSystem({
    success: true,
    system: { os: 'Debian 12' },
    hardware: { gpus: [{ vendor: 'NVIDIA', kernel_driver: 'nouveau' }] },
    graphics: { vulkan_gpus: [] },
    wine: { found: false },
    prefix: { exists: false },
  });
  assert.strictEqual(r.line, 'Sistema: Debian 12 · NVIDIA nouveau (sin Vulkan) · sin Wine · prefijo sin crear');
  assert.strictEqual(summarizeSystem({ success: false }), null);
  assert.strictEqual(summarizeSystem(null), null);
});

test('nombre del paquete con fecha y hora', () => {
  assert.strictEqual(exportFileName(new Date(2026, 11, 10, 9, 5)), 'touhou-launcher-registros-2026-12-10-0905.zip');
});
