'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const crypto = require('crypto');
const fs = require('fs');
const os = require('os');
const path = require('path');

const {
  DEFAULT_MANIFEST_URL,
  normalizeManifest,
  evaluateUpdate,
  sha256File,
  downloadToFile,
  installUpdate,
} = require('./updater.cjs');

const APPIMAGE_URL =
  'https://github.com/Fxiz1386/touhou-launcher/releases/download/v1.1.0/TouhouLauncher-x86_64.AppImage';
const APPIMAGE_NAME = 'TouhouLauncher-x86_64.AppImage';
const VALID_SHA = 'a'.repeat(64);

function makeTempDir(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'touhou-updater-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return dir;
}

function makeManifest(overrides = {}, appimageOverrides = {}) {
  return {
    version: '1.1.0',
    notes: 'notas de la versión',
    appimage: {
      url: APPIMAGE_URL,
      filename: APPIMAGE_NAME,
      size_bytes: 1024,
      sha256: VALID_SHA,
      ...appimageOverrides,
    },
    ...overrides,
  };
}

function streamResponse(buffer) {
  const stream = new ReadableStream({
    start(controller) {
      controller.enqueue(new Uint8Array(buffer));
      controller.close();
    },
  });
  return new Response(stream, { status: 200 });
}

test('DEFAULT_MANIFEST_URL apunta al latest.json de la release', () => {
  assert.equal(
    DEFAULT_MANIFEST_URL,
    'https://github.com/Fxiz1386/touhou-launcher/releases/latest/download/latest.json',
  );
});

test('normalizeManifest acepta un objeto válido y normaliza el sha a minúsculas', () => {
  const raw = makeManifest({}, { sha256: 'A'.repeat(64) });
  const normalized = normalizeManifest(raw);

  assert.deepEqual(normalized, {
    version: '1.1.0',
    notes: 'notas de la versión',
    appimage: {
      url: APPIMAGE_URL,
      filename: APPIMAGE_NAME,
      sizeBytes: 1024,
      sha256: 'a'.repeat(64),
    },
  });
});

test('normalizeManifest acepta un string JSON y es idempotente', () => {
  const raw = makeManifest();

  assert.deepEqual(normalizeManifest(JSON.stringify(raw)), normalizeManifest(raw));
  assert.deepEqual(normalizeManifest(normalizeManifest(raw)), normalizeManifest(raw));
});

test('normalizeManifest rechaza versiones inválidas', () => {
  assert.equal(normalizeManifest(makeManifest({ version: 'no-es-semver' })), null);
  assert.equal(normalizeManifest(makeManifest({ version: '1.2' })), null);
  assert.equal(normalizeManifest(makeManifest({ version: 110 })), null);
});

test('normalizeManifest exige semver estricto sin prefijo v ni espacios', () => {
  for (const version of ['v1.1.0', 'V1.1.0', ' 1.1.0 ', '1.1.0 ', '1. 1.0', '1.1 .0']) {
    assert.equal(normalizeManifest(makeManifest({ version })), null, version);
  }

  // Pre-release/build siguen siendo válidos si no hay espacios ni prefijo.
  assert.notEqual(
    normalizeManifest(makeManifest({ version: '1.1.0-beta.1+build.5' })),
    null,
  );
});

test('normalizeManifest rechaza url no https', () => {
  assert.equal(
    normalizeManifest(makeManifest({}, { url: 'http://github.com/x.AppImage' })),
    null,
  );
  assert.equal(normalizeManifest(makeManifest({}, { url: 'ftp://github.com/x' })), null);
  assert.equal(normalizeManifest(makeManifest({}, { url: 'no-es-url' })), null);
});

test('normalizeManifest rechaza filenames con separadores o traversal', () => {
  assert.equal(
    normalizeManifest(makeManifest({}, { filename: 'carpeta/Touhou.AppImage' })),
    null,
  );
  assert.equal(
    normalizeManifest(makeManifest({}, { filename: 'carpeta\\Touhou.AppImage' })),
    null,
  );
  assert.equal(
    normalizeManifest(makeManifest({}, { filename: '../Touhou.AppImage' })),
    null,
  );
  assert.equal(
    normalizeManifest(makeManifest({}, { filename: 'Touhou.AppImage.exe' })),
    null,
  );
});

test('normalizeManifest rechaza size_bytes no entero o <= 0', () => {
  assert.equal(normalizeManifest(makeManifest({}, { size_bytes: 0 })), null);
  assert.equal(normalizeManifest(makeManifest({}, { size_bytes: -10 })), null);
  assert.equal(normalizeManifest(makeManifest({}, { size_bytes: 1.5 })), null);
  assert.equal(normalizeManifest(makeManifest({}, { size_bytes: '1024' })), null);
});

test('normalizeManifest rechaza sha256 corto o no hexadecimal', () => {
  assert.equal(normalizeManifest(makeManifest({}, { sha256: 'abc' })), null);
  assert.equal(normalizeManifest(makeManifest({}, { sha256: 'g'.repeat(64) })), null);
  assert.equal(normalizeManifest(makeManifest({}, { sha256: 'a'.repeat(63) })), null);
});

test('normalizeManifest rechaza JSON corrupto y entradas que no son objeto', () => {
  assert.equal(normalizeManifest('{esto no es json'), null);
  assert.equal(normalizeManifest('null'), null);
  assert.equal(normalizeManifest(null), null);
  assert.equal(normalizeManifest([]), null);
  assert.equal(normalizeManifest(42), null);
});

test('evaluateUpdate detecta una actualización disponible', () => {
  const result = evaluateUpdate(makeManifest(), '1.0.0');

  assert.equal(result.status, 'update-available');
  assert.equal(result.localVersion, '1.0.0');
  assert.equal(result.remoteVersion, '1.1.0');
  assert.equal(result.manifest.version, '1.1.0');
});

test('evaluateUpdate marca up-to-date con la misma versión o una más nueva', () => {
  assert.equal(evaluateUpdate(makeManifest(), '1.1.0').status, 'up-to-date');
  assert.equal(evaluateUpdate(makeManifest(), '1.2.0').status, 'up-to-date');
});

test('evaluateUpdate devuelve invalid ante manifiesto o versión local inválidos', () => {
  const invalidManifest = evaluateUpdate({}, '1.0.0');
  assert.equal(invalidManifest.status, 'invalid');
  assert.equal(invalidManifest.error, 'invalid-manifest');

  const invalidLocal = evaluateUpdate(makeManifest(), 'no-es-semver');
  assert.equal(invalidLocal.status, 'invalid');
  assert.equal(invalidLocal.error, 'invalid-local-version');
});

test('sha256File devuelve el hash de un contenido conocido', (t) => {
  const dir = makeTempDir(t);
  const file = path.join(dir, 'conocido.bin');
  fs.writeFileSync(file, 'hello');

  assert.equal(
    sha256File(file),
    '2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824',
  );
});

test('downloadToFile escribe el archivo y llama a onProgress', async (t) => {
  const dir = makeTempDir(t);
  const dest = path.join(dir, 'descargado.AppImage');
  const payload = Buffer.from('contenido-binario-falso-del-appimage');
  const progress = [];

  let requestedUrl = null;
  const result = await downloadToFile(APPIMAGE_URL, dest, {
    fetchImpl: async (url) => {
      requestedUrl = url;
      return streamResponse(payload);
    },
    onProgress: (event) => progress.push(event),
  });

  assert.equal(requestedUrl, APPIMAGE_URL);
  assert.equal(result.success, true);
  assert.equal(result.bytes, payload.length);
  assert.deepEqual(fs.readFileSync(dest), payload);
  assert.equal(fs.existsSync(`${dest}.part`), false);
  assert.equal(progress.length > 0, true);
  assert.equal(progress.at(-1).received, payload.length);
  assert.equal(progress.at(-1).total, null);
});

test('downloadToFile falla sin dejar .part ante un HTTP no-ok', async (t) => {
  const dir = makeTempDir(t);
  const dest = path.join(dir, 'fallo.AppImage');

  const result = await downloadToFile(APPIMAGE_URL, dest, {
    fetchImpl: async () => new Response('no encontrado', { status: 404 }),
  });

  assert.equal(result.success, false);
  assert.match(result.error, /http-404/);
  assert.equal(fs.existsSync(dest), false);
  assert.equal(fs.existsSync(`${dest}.part`), false);
});

test('downloadToFile falla sin dejar .part si fetch lanza', async (t) => {
  const dir = makeTempDir(t);
  const dest = path.join(dir, 'fallo-red.AppImage');

  const result = await downloadToFile(APPIMAGE_URL, dest, {
    fetchImpl: async () => {
      throw new Error('network-down');
    },
  });

  assert.equal(result.success, false);
  assert.match(result.error, /network-down/);
  assert.equal(fs.existsSync(dest), false);
  assert.equal(fs.existsSync(`${dest}.part`), false);
});

test('downloadToFile limpia el .part si el stream falla a mitad de descarga', async (t) => {
  const dir = makeTempDir(t);
  const dest = path.join(dir, 'stream-roto.AppImage');
  const encoder = new TextEncoder();
  let pullCount = 0;

  const result = await downloadToFile(APPIMAGE_URL, dest, {
    fetchImpl: async () => {
      const stream = new ReadableStream({
        pull(controller) {
          pullCount += 1;
          if (pullCount === 1) {
            controller.enqueue(encoder.encode('contenido-parcial'));
            return;
          }
          controller.error(new Error('stream-roto'));
        },
      });
      return new Response(stream, { status: 200 });
    },
  });

  assert.equal(result.success, false);
  assert.match(result.error, /stream-roto/);
  assert.equal(result.bytes > 0, true);
  assert.equal(fs.existsSync(dest), false);
  assert.equal(fs.existsSync(`${dest}.part`), false);
});

test('downloadToFile limpia el .part si el rename final falla', async (t) => {
  const dir = makeTempDir(t);
  const dest = path.join(dir, 'rename-falla.AppImage');
  const payload = Buffer.from('contenido-descargado');
  const originalRename = fs.promises.rename;

  fs.promises.rename = async () => {
    throw new Error('rename-fallido');
  };
  t.after(() => {
    fs.promises.rename = originalRename;
  });

  const result = await downloadToFile(APPIMAGE_URL, dest, {
    fetchImpl: async () => streamResponse(payload),
  });

  assert.equal(result.success, false);
  assert.match(result.error, /rename-fallido/);
  assert.equal(fs.existsSync(dest), false);
  assert.equal(fs.existsSync(`${dest}.part`), false);
});

test('downloadToFile expira por inactividad si el stream no entrega bytes', async (t) => {
  const dir = makeTempDir(t);
  const dest = path.join(dir, 'inactivo.AppImage');

  const result = await downloadToFile(APPIMAGE_URL, dest, {
    timeoutMs: 1000,
    idleTimeoutMs: 30,
    fetchImpl: async () =>
      new Response(
        new ReadableStream({
          pull() {
            return new Promise(() => {});
          },
        }),
        { status: 200 },
      ),
  });

  assert.equal(result.success, false);
  assert.equal(result.error, 'timeout');
  assert.equal(result.bytes, 0);
  assert.equal(fs.existsSync(dest), false);
  assert.equal(fs.existsSync(`${dest}.part`), false);
});

test('downloadToFile expira por timeout total aunque el stream siga enviando bytes', async (t) => {
  const dir = makeTempDir(t);
  const dest = path.join(dir, 'lento.AppImage');
  const encoder = new TextEncoder();
  let interval = null;

  const stream = new ReadableStream({
    start(controller) {
      interval = setInterval(() => {
        try {
          controller.enqueue(encoder.encode('chunk'));
        } catch {
          if (interval) {
            clearInterval(interval);
            interval = null;
          }
        }
      }, 10);
    },
    cancel() {
      if (interval) {
        clearInterval(interval);
        interval = null;
      }
    },
  });

  t.after(() => {
    if (interval) clearInterval(interval);
  });

  const result = await downloadToFile(APPIMAGE_URL, dest, {
    timeoutMs: 150,
    idleTimeoutMs: 90,
    fetchImpl: async () => new Response(stream, { status: 200 }),
  });

  assert.equal(result.success, false);
  assert.equal(result.error, 'timeout');
  assert.equal(result.bytes > 0, true);
  assert.equal(fs.existsSync(dest), false);
  assert.equal(fs.existsSync(`${dest}.part`), false);
});

test('installUpdate reemplaza el AppImage, aplica 0755 y conserva el .previous', async (t) => {
  const dir = makeTempDir(t);
  const appImagePath = path.join(dir, APPIMAGE_NAME);
  const backupPath = `${appImagePath}.previous`;
  const original = Buffer.from('appimage-viejo');
  const updated = Buffer.from('appimage-nuevo-v1.1.0');
  const sha256 = crypto.createHash('sha256').update(updated).digest('hex');

  fs.writeFileSync(appImagePath, original, { mode: 0o644 });
  // Un respaldo previo debe ser reemplazado, no acumulado.
  fs.writeFileSync(backupPath, 'respaldo-viejo');

  const manifest = makeManifest({}, { size_bytes: updated.length, sha256 });
  const result = await installUpdate({
    manifest,
    localVersion: '1.0.0',
    appImagePath,
    fetchImpl: async () => streamResponse(updated),
  });

  assert.equal(result.success, true);
  assert.equal(result.installedPath, appImagePath);
  assert.equal(result.backupPath, backupPath);
  assert.deepEqual(fs.readFileSync(appImagePath), updated);
  assert.equal(fs.statSync(appImagePath).mode & 0o777, 0o755);
  assert.deepEqual(fs.readFileSync(backupPath), original);

  const leftovers = fs.readdirSync(dir).filter((name) => name.includes('.update-'));
  assert.deepEqual(leftovers, []);
});

test('installUpdate no toca el AppImage si el sha256 no coincide', async (t) => {
  const dir = makeTempDir(t);
  const appImagePath = path.join(dir, APPIMAGE_NAME);
  const original = Buffer.from('appimage-viejo');
  const updated = Buffer.from('appimage-nuevo');
  fs.writeFileSync(appImagePath, original);

  const manifest = makeManifest(
    {},
    {
      size_bytes: updated.length,
      sha256: '0'.repeat(64),
    },
  );
  const result = await installUpdate({
    manifest,
    localVersion: '1.0.0',
    appImagePath,
    fetchImpl: async () => streamResponse(updated),
  });

  assert.equal(result.success, false);
  assert.equal(result.error, 'sha256-mismatch');
  assert.deepEqual(fs.readFileSync(appImagePath), original);
  assert.equal(fs.existsSync(`${appImagePath}.previous`), false);

  const leftovers = fs.readdirSync(dir).filter((name) => name.includes('.update-'));
  assert.deepEqual(leftovers, []);
});

test('installUpdate no toca el AppImage si el tamaño no coincide', async (t) => {
  const dir = makeTempDir(t);
  const appImagePath = path.join(dir, APPIMAGE_NAME);
  const original = Buffer.from('appimage-viejo');
  const updated = Buffer.from('appimage-nuevo');
  const sha256 = crypto.createHash('sha256').update(updated).digest('hex');
  fs.writeFileSync(appImagePath, original);

  const manifest = makeManifest({}, { size_bytes: updated.length + 1, sha256 });
  const result = await installUpdate({
    manifest,
    localVersion: '1.0.0',
    appImagePath,
    fetchImpl: async () => streamResponse(updated),
  });

  assert.equal(result.success, false);
  assert.equal(result.error, 'size-mismatch');
  assert.deepEqual(fs.readFileSync(appImagePath), original);
  assert.equal(fs.existsSync(`${appImagePath}.previous`), false);

  const leftovers = fs.readdirSync(dir).filter((name) => name.includes('.update-'));
  assert.deepEqual(leftovers, []);
});

test('installUpdate devuelve no-update sin descargar cuando ya está al día', async (t) => {
  const dir = makeTempDir(t);
  const appImagePath = path.join(dir, APPIMAGE_NAME);
  fs.writeFileSync(appImagePath, 'appimage-actual');

  let fetchCalls = 0;
  const result = await installUpdate({
    manifest: makeManifest({ version: '1.0.0' }),
    localVersion: '1.0.0',
    appImagePath,
    fetchImpl: async () => {
      fetchCalls += 1;
      throw new Error('no debería descargarse');
    },
  });

  assert.equal(result.success, false);
  assert.equal(result.error, 'no-update');
  assert.equal(fetchCalls, 0);
  assert.equal(fs.readFileSync(appImagePath, 'utf8'), 'appimage-actual');
});

test('installUpdate conserva el AppImage intacto si la descarga falla', async (t) => {
  const scenarios = [
    [
      'fetch lanza',
      async () => {
        throw new Error('network-down');
      },
    ],
    ['HTTP 500', async () => new Response('error', { status: 500 })],
  ];

  for (const [label, fetchImpl] of scenarios) {
    const dir = makeTempDir(t);
    const appImagePath = path.join(dir, APPIMAGE_NAME);
    const original = Buffer.from(`appimage-original-${label}`);
    fs.writeFileSync(appImagePath, original);

    const result = await installUpdate({
      manifest: makeManifest(),
      localVersion: '1.0.0',
      appImagePath,
      fetchImpl,
    });

    assert.equal(result.success, false, label);
    assert.deepEqual(fs.readFileSync(appImagePath), original, label);
    assert.equal(fs.existsSync(`${appImagePath}.previous`), false, label);

    const leftovers = fs
      .readdirSync(dir)
      .filter((name) => name.includes('.update-') || name.endsWith('.previous'));
    assert.deepEqual(leftovers, [], label);
  }
});

test('installUpdate devuelve appimage-not-found si el AppImage no existe', async (t) => {
  const dir = makeTempDir(t);
  const appImagePath = path.join(dir, 'no-existe.AppImage');

  let fetchCalls = 0;
  const result = await installUpdate({
    manifest: makeManifest(),
    localVersion: '1.0.0',
    appImagePath,
    fetchImpl: async () => {
      fetchCalls += 1;
      throw new Error('no debería descargarse');
    },
  });

  assert.equal(result.success, false);
  assert.equal(result.error, 'appimage-not-found');
  assert.equal(fetchCalls, 0);
});

test('installUpdate restaura el original si el rename final falla', async (t) => {
  const dir = makeTempDir(t);
  const appImagePath = path.join(dir, APPIMAGE_NAME);
  const backupPath = `${appImagePath}.previous`;
  const original = Buffer.from('appimage-viejo');
  const updated = Buffer.from('appimage-nuevo');
  const sha256 = crypto.createHash('sha256').update(updated).digest('hex');
  fs.writeFileSync(appImagePath, original);

  // Falla solo el rename del temporal (.update-*) al destino final.
  const failingFs = Object.create(fs);
  failingFs.renameSync = function renameSync(src, dest) {
    if (src.includes('.update-')) throw new Error('rename-final-fallido');
    return fs.renameSync(src, dest);
  };

  const manifest = makeManifest({}, { size_bytes: updated.length, sha256 });
  const result = await installUpdate({
    manifest,
    localVersion: '1.0.0',
    appImagePath,
    fsImpl: failingFs,
    fetchImpl: async () => streamResponse(updated),
  });

  assert.equal(result.success, false);
  assert.equal(result.error, 'install-failed');
  assert.deepEqual(fs.readFileSync(appImagePath), original);
  assert.equal(fs.existsSync(backupPath), false);

  const leftovers = fs.readdirSync(dir).filter((name) => name.includes('.update-'));
  assert.deepEqual(leftovers, []);
});
