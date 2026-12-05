'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const os = require('os');
const path = require('path');

const {
  shouldShowFirstRun,
  firstRunMarkerPath,
  markFirstRunDone,
} = require('./first-run.cjs');

test('shouldShowFirstRun: force=1 fuerza la primera ejecución', () => {
  assert.equal(shouldShowFirstRun({ appDir: undefined, markerExists: true, force: '1' }), true);
  assert.equal(shouldShowFirstRun({ appDir: false, markerExists: true, force: '1' }), true);
});

test('shouldShowFirstRun: force=0 la desactiva aunque falte la marca', () => {
  assert.equal(shouldShowFirstRun({ appDir: '/app', markerExists: false, force: '0' }), false);
  assert.equal(shouldShowFirstRun({ appDir: '/app', markerExists: true, force: '0' }), false);
});

test('shouldShowFirstRun: AppDir sin marca es primera ejecución', () => {
  assert.equal(shouldShowFirstRun({ appDir: '/tmp/AppDir', markerExists: false }), true);
});

test('shouldShowFirstRun: AppDir con marca no es primera ejecución', () => {
  assert.equal(shouldShowFirstRun({ appDir: '/tmp/AppDir', markerExists: true }), false);
});

test('shouldShowFirstRun: sin AppDir y sin force no es primera ejecución', () => {
  assert.equal(shouldShowFirstRun({ markerExists: false }), false);
  assert.equal(shouldShowFirstRun({ appDir: '', markerExists: false }), false);
});

test('firstRunMarkerPath: apunta al archivo oculto del proyecto', () => {
  assert.equal(firstRunMarkerPath('/tmp/project'), path.join('/tmp/project', '.first-run-done'));
});

test('markFirstRunDone: crea el directorio y la marca, y es idempotente', (t) => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'touhou-first-run-'));
  t.after(() => fs.rmSync(base, { recursive: true, force: true }));

  // Directorio inexistente (nested) para probar la creación recursiva.
  const projectDir = path.join(base, 'nested', 'project');
  assert.equal(fs.existsSync(projectDir), false);

  const first = markFirstRunDone(projectDir);
  assert.deepEqual(first, { success: true });

  const markerPath = firstRunMarkerPath(projectDir);
  assert.equal(fs.existsSync(markerPath), true);
  const content = fs.readFileSync(markerPath, 'utf8');
  assert.equal(Number.isNaN(Date.parse(content)), false, `contenido ISO inválido: ${content}`);

  const second = markFirstRunDone(projectDir);
  assert.deepEqual(second, { success: true });
  assert.equal(fs.existsSync(markerPath), true);
  assert.equal(Number.isNaN(Date.parse(fs.readFileSync(markerPath, 'utf8'))), false);
});

test('markFirstRunDone: devuelve error sin lanzar cuando no puede escribir', (t) => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'touhou-first-run-err-'));
  t.after(() => fs.rmSync(base, { recursive: true, force: true }));

  // Un archivo en lugar de un directorio hace fallar mkdir/write.
  const blocker = path.join(base, 'not-a-dir');
  fs.writeFileSync(blocker, 'x', 'utf8');

  const result = markFirstRunDone(path.join(blocker, 'sub'));
  assert.equal(result.success, false);
  assert.equal(typeof result.error, 'string');
  assert.ok(result.error.length > 0);
});
