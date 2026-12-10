'use strict';

const test = require('node:test');
const assert = require('node:assert');
const { parseLaunchOutput, isAllowedLogPath, launchSummaryEntries, isFreshLog } = require('./launch-result.cjs');

test('éxito: toma la última línea JSON', () => {
  const r = parseLaunchOutput('ruido\n{"success":true,"session_seconds":42}\n');
  assert.strictEqual(r.success, true);
  assert.strictEqual(r.session.session_seconds, 42);
});

test('fallo: expone error, log y cola', () => {
  const r = parseLaunchOutput(
    '{"success":false,"error":"th10 se cerró","log_path":"/d/logs/th10.log","log_tail":"err:module"}'
  );
  assert.deepStrictEqual(r, {
    success: false,
    error: 'th10 se cerró',
    logPath: '/d/logs/th10.log',
    logTail: 'err:module',
  });
});

test('sin JSON: fallo con el final de stderr', () => {
  const r = parseLaunchOutput('', 'a\nb\nwine: could not load ntdll.so');
  assert.strictEqual(r.success, false);
  assert.match(r.error, /ntdll\.so/);
});

test('sin nada: mensaje genérico', () => {
  assert.match(parseLaunchOutput('', '').error, /no devolvió resultado/);
});

test('solo se permiten logs dentro de <proyecto>/logs', () => {
  assert.ok(isAllowedLogPath('/p', '/p/logs/th10.log'));
  assert.ok(!isAllowedLogPath('/p', '/p/logs/../launcher_settings.json'));
  assert.ok(!isAllowedLogPath('/p', '/etc/passwd'));
  assert.ok(!isAllowedLogPath('/p', '/p/logs/x.sh'));
  assert.ok(!isAllowedLogPath('/p', '/p/logsx/th10.log'));
  assert.ok(!isAllowedLogPath('/p', null));
});

test('resumen: solo líneas [launcher] y AVISO como aviso', () => {
  const r = launchSummaryEntries('[launcher] Wine: wine-11.0\nerr:d3d ruido\n[launcher] Render: WineD3D. AVISO: sin DXVK\n');
  assert.deepStrictEqual(r, [
    { level: 'info', message: 'Wine: wine-11.0' },
    { level: 'warn', message: 'Render: WineD3D. AVISO: sin DXVK' },
  ]);
  assert.deepStrictEqual(launchSummaryEntries(undefined), []);
});

test('log fresco: solo si se escribió durante este lanzamiento', () => {
  const start = 1_000_000;
  assert.strictEqual(isFreshLog(start + 5000, start), true);
  assert.strictEqual(isFreshLog(start - 1000, start), true); // margen de 2 s
  assert.strictEqual(isFreshLog(start - 60_000, start), false); // partida anterior
  assert.strictEqual(isFreshLog(undefined, start), false);
});
