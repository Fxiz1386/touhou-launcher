import test from 'node:test';
import assert from 'node:assert/strict';
import { buildSections, importantWarningCount, sortedWarnings } from './systemInfoView.ts';
import type { SystemInfo } from '../types/touhou.ts';

const INFO: SystemInfo = {
  success: true,
  launcher: { version: '1.3.1', backend: '0.2.0', appimage: true, data_dir: '~/.local/share/touhou-launcher' },
  system: { os: 'Fedora Linux 44', os_id: 'fedora', kernel: '7.3.6', session: 'wayland', desktop: 'GNOME', locale: 'es_ES.UTF-8' },
  hardware: { cpu: 'Ryzen 3', threads: 8, ram_gb: 7, gpus: [{ card: 'card1', vendor: 'AMD', kernel_driver: 'amdgpu' }] },
  graphics: {
    vulkan_available: true,
    vulkan_gpus: [{ name: 'AMD Radeon 610M', driver: 'radv', driver_info: 'Mesa 26.2.8', api_version: '1.4' }],
    vulkan32: { loader: true, drivers_for_gpu: [], ok: false },
  },
  wine: { found: true, version: 'wine-11.22', path: 'wine', support_32bit: true },
  prefix: { path: '~/pfx', exists: true, arch: 'win64', dxvk: false },
  tools: { gamescope: '/usr/bin/gamescope', gamescope_version: null, audio: 'PipeWire' },
  storage: { free_gb: 61.2 },
  warnings: [
    { level: 'info', message: 'i' },
    { level: 'warn', message: 'w' },
    { level: 'error', message: 'e' },
  ],
};

const row = (title: string, label: string) =>
  buildSections(INFO).find((s) => s.title === title)?.rows.find((r) => r.label === label);

test('marca en rojo lo que explica un problema', () => {
  assert.deepEqual(row('Gráficos', 'Vulkan 32 bits'), { label: 'Vulkan 32 bits', value: 'Falta (DXVK no arranca)', tone: 'bad' });
  assert.deepEqual(row('Wine y prefijo', 'DXVK'), { label: 'DXVK', value: 'No: WineD3D (OpenGL)', tone: 'bad' });
  assert.equal(row('Wine y prefijo', 'Wine 32 bits')?.tone, 'ok');
  assert.equal(row('Gráficos', 'Vulkan')?.value, 'AMD Radeon 610M · Mesa 26.2.8');
});

test('datos legibles', () => {
  assert.equal(row('Sistema', 'Sesión')?.value, 'wayland · GNOME');
  assert.equal(row('Hardware', 'CPU')?.value, 'Ryzen 3 (8 hilos)');
  assert.equal(row('Launcher y herramientas', 'Gamescope')?.value, 'Sí');
  assert.equal(row('Launcher y herramientas', 'Launcher')?.value, '1.3.1 · AppImage');
});

test('prefijo sin crear no es un fallo', () => {
  const info = { ...INFO, prefix: { path: '~/pfx', exists: false, arch: null, dxvk: false } };
  const rows = buildSections(info).find((s) => s.title === 'Wine y prefijo')!.rows;
  assert.equal(rows.some((r) => r.label === 'DXVK'), false);
  assert.equal(rows.find((r) => r.label === 'Prefijo')?.tone, 'plain');
});

test('avisos ordenados y contador sin los informativos', () => {
  assert.deepEqual(sortedWarnings(INFO).map((w) => w.level), ['error', 'warn', 'info']);
  assert.equal(importantWarningCount(INFO), 2);
  assert.equal(importantWarningCount(null), 0);
});
