'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const os = require('os');
const path = require('path');

const {
  readUpdateCache,
  shouldPersistUpdateResult,
  writeUpdateCache,
} = require('./update-cache.cjs');
const { checkLatestVersion } = require('./version.cjs');

const DAY_MS = 24 * 60 * 60 * 1000;

function makeCacheFile(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'touhou-update-cache-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return path.join(dir, 'update-check.json');
}

test('update-cache escribe y lee una entrada válida', (t) => {
  const file = makeCacheFile(t);
  const now = Date.parse('2026-01-10T12:00:00.000Z');
  const entry = {
    checkedAt: '2026-01-09T12:00:00.000Z',
    localVersion: '1.0.0',
    remoteVersion: '1.2.0',
    status: 'update-available',
  };

  assert.equal(writeUpdateCache(file, entry), true);

  const cached = readUpdateCache(file, { now });
  assert.ok(cached);
  assert.equal(cached.checkedAt, entry.checkedAt);
  assert.equal(cached.localVersion, '1.0.0');
  assert.equal(cached.remoteVersion, '1.2.0');
  assert.equal(cached.status, 'update-available');
  assert.equal(cached.ageMs, DAY_MS);
});

test('update-cache devuelve null ante archivo corrupto o entrada inválida', (t) => {
  const file = makeCacheFile(t);

  assert.equal(readUpdateCache(file), null);

  fs.writeFileSync(file, 'not-json{{{', 'utf8');
  assert.equal(readUpdateCache(file), null);

  fs.writeFileSync(file, '{}', 'utf8');
  assert.equal(readUpdateCache(file), null);

  fs.writeFileSync(file, 'null', 'utf8');
  assert.equal(readUpdateCache(file), null);

  const now = Date.parse('2026-01-10T12:00:00.000Z');
  fs.writeFileSync(
    file,
    JSON.stringify({
      checkedAt: '2026-01-09T12:00:00.000Z',
      localVersion: '1.0.0',
      remoteVersion: null,
      status: 'estado-inventado',
    }),
    'utf8',
  );
  assert.equal(readUpdateCache(file, { now }), null);
});

test('update-cache rechaza checkedAt en el futuro', (t) => {
  const file = makeCacheFile(t);
  const now = Date.parse('2026-01-10T12:00:00.000Z');
  const entry = {
    checkedAt: new Date(now + DAY_MS).toISOString(),
    localVersion: '1.0.0',
    remoteVersion: '1.2.0',
    status: 'update-available',
  };

  // Se escribe, pero al leer con un `now` anterior la fecha es futura.
  assert.equal(writeUpdateCache(file, entry), true);
  assert.equal(readUpdateCache(file, { now }), null);

  // Justo en el límite (edad 0) sí es válida.
  assert.equal(
    writeUpdateCache(file, { ...entry, checkedAt: new Date(now).toISOString() }),
    true,
  );
  const cached = readUpdateCache(file, { now });
  assert.ok(cached);
  assert.equal(cached.ageMs, 0);
});

test('update-cache ignora entradas con más de 7 días', (t) => {
  const file = makeCacheFile(t);
  const now = Date.parse('2026-01-10T12:00:00.000Z');

  assert.equal(
    writeUpdateCache(file, {
      checkedAt: new Date(now - 8 * DAY_MS).toISOString(),
      localVersion: '1.0.0',
      remoteVersion: '1.2.0',
      status: 'update-available',
    }),
    true,
  );
  assert.equal(readUpdateCache(file, { now }), null);

  assert.equal(
    writeUpdateCache(file, {
      checkedAt: new Date(now - 6 * DAY_MS).toISOString(),
      localVersion: '1.0.0',
      remoteVersion: '1.2.0',
      status: 'update-available',
    }),
    true,
  );
  assert.ok(readUpdateCache(file, { now }));
});

test('checkLatestVersion con isOnline:false no llama a fetch y devuelve unknown/offline', async () => {
  let calls = 0;
  const started = Date.now();
  const result = await checkLatestVersion({
    localVersion: '1.0.0',
    isOnline: false,
    timeoutMs: 4000,
    fetchImpl: async () => {
      calls += 1;
      return { ok: true, status: 200, json: async () => ({ version: '9.9.9' }) };
    },
  });
  const elapsed = Date.now() - started;

  assert.equal(calls, 0);
  assert.equal(result.status, 'unknown');
  assert.equal(result.error, 'offline');
  assert.equal(result.remoteVersion, null);
  assert.ok(elapsed < 500, `el camino offline tardó ${elapsed} ms`);
});

test('shouldPersistUpdateResult solo persiste resultados exitosos', () => {
  const cachePath = '/tmp/update-check.json';

  assert.equal(
    shouldPersistUpdateResult({ status: 'up-to-date' }, { cachePath }),
    true,
  );
  assert.equal(
    shouldPersistUpdateResult({ status: 'update-available' }, { cachePath }),
    true,
  );
  assert.equal(
    shouldPersistUpdateResult({ status: 'unknown', error: 'offline' }, { cachePath }),
    false,
  );
  assert.equal(
    shouldPersistUpdateResult({ status: 'unknown', error: 'timeout' }, { cachePath }),
    false,
  );
  assert.equal(
    shouldPersistUpdateResult({ status: 'update-available' }, { cachePath, offline: true }),
    false,
  );
  assert.equal(
    shouldPersistUpdateResult({ status: 'update-available' }, { cachePath, disabled: true }),
    false,
  );
  assert.equal(shouldPersistUpdateResult({ status: 'up-to-date' }, {}), false);
});

test('un unknown no pisa una caché previa de update-available', (t) => {
  const file = makeCacheFile(t);
  const now = Date.parse('2026-01-10T12:00:00.000Z');

  assert.equal(
    writeUpdateCache(file, {
      checkedAt: new Date(now - DAY_MS).toISOString(),
      localVersion: '1.0.0',
      remoteVersion: '1.2.0',
      status: 'update-available',
    }),
    true,
  );

  const unknown = {
    status: 'unknown',
    localVersion: '1.0.0',
    remoteVersion: null,
    error: 'offline',
  };
  // Simula el flujo de main.cjs: solo escribe si la política lo permite.
  if (shouldPersistUpdateResult(unknown, { cachePath: file })) {
    writeUpdateCache(file, {
      checkedAt: new Date(now).toISOString(),
      localVersion: unknown.localVersion,
      remoteVersion: unknown.remoteVersion,
      status: unknown.status,
    });
  }

  const cached = readUpdateCache(file, { now });
  assert.ok(cached);
  assert.equal(cached.status, 'update-available');
  assert.equal(cached.remoteVersion, '1.2.0');
});
