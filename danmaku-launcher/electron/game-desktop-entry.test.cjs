'use strict';

const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { gameAppId, buildGameDesktopEntry, ensureGameDesktopEntry } = require('./game-desktop-entry.cjs');
const { isOurLegacyEntry } = require('./desktop-entry.cjs');

function tmp() {
  return fs.mkdtempSync(path.join(os.tmpdir(), 'game-entry-'));
}

// nativeImage falso: registra el recorte y devuelve bytes deterministas.
function fakeNativeImage(size = { width: 340, height: 500 }) {
  const calls = [];
  const img = {
    isEmpty: () => false,
    getSize: () => size,
    crop: (rect) => {
      calls.push(['crop', rect]);
      return img;
    },
    resize: (opts) => {
      calls.push(['resize', opts]);
      return img;
    },
    toPNG: () => Buffer.from('png-bytes'),
  };
  return { createFromPath: () => img, calls };
}

test('el app_id coincide con runner.rs::game_window_app_id', () => {
  assert.strictEqual(gameAppId('th13'), 'touhou-th13');
  assert.strictEqual(gameAppId('th075'), 'touhou-th075');
  assert.strictEqual(gameAppId('TH07.5/../x'), 'touhou-th075x');
});

test('la entrada está oculta del menú y no admite saltos de línea en el nombre', () => {
  const entry = buildGameDesktopEntry({ appId: 'touhou-th13', name: 'TH13\nExec=rm -rf ~', execPath: '/a b/launch.sh' });
  assert.match(entry, /^NoDisplay=true$/m);
  assert.match(entry, /^Icon=touhou-th13$/m);
  assert.match(entry, /^Exec="\/a b\/launch\.sh"$/m);
  assert.match(entry, /^Name=TH13 Exec=rm -rf ~$/m);
  assert.strictEqual((entry.match(/^Exec=/gm) || []).length, 1);
});

test('crea el .desktop y el icono recortado en cuadrado, y es idempotente', () => {
  const data = tmp();
  const cover = path.join(tmp(), 'TH13.png');
  fs.writeFileSync(cover, 'x');
  const nativeImage = fakeNativeImage();
  const args = {
    gameId: 'th13',
    name: 'TH13 · Ten Desires',
    coverPath: cover,
    execPath: '/repo/launch.sh',
    nativeImage,
    env: { XDG_DATA_HOME: data, TOUHOU_FORCE_DESKTOP_ENTRY: '1' },
  };

  assert.strictEqual(ensureGameDesktopEntry(args).status, 'installed');
  const desktop = fs.readFileSync(path.join(data, 'applications', 'touhou-th13.desktop'), 'utf8');
  assert.match(desktop, /^Name=TH13 · Ten Desires$/m);
  assert.ok(fs.existsSync(path.join(data, 'icons/hicolor/256x256/apps/touhou-th13.png')));
  assert.deepStrictEqual(nativeImage.calls[0], ['crop', { x: 0, y: 48, width: 340, height: 340 }]);

  assert.strictEqual(ensureGameDesktopEntry(args).status, 'unchanged');
});

test('TOUHOU_NO_DESKTOP_ENTRY=1 lo desactiva y sin datos no hace nada', () => {
  const env = { XDG_DATA_HOME: tmp(), TOUHOU_FORCE_DESKTOP_ENTRY: '1', TOUHOU_NO_DESKTOP_ENTRY: '1' };
  assert.strictEqual(ensureGameDesktopEntry({ gameId: 'th13', name: 'x', execPath: '/x', env }).status, 'skipped');
  assert.strictEqual(
    ensureGameDesktopEntry({ gameId: '', name: 'x', execPath: '/x', env: { TOUHOU_FORCE_DESKTOP_ENTRY: '1' } }).status,
    'skipped'
  );
});

test('la limpieza de duplicados del launcher no borra las entradas de juegos', () => {
  const entry = buildGameDesktopEntry({ appId: 'touhou-th13', name: 'TH13', execPath: '/repo/launch.sh' });
  assert.strictEqual(isOurLegacyEntry('touhou-th13.desktop', entry), false);
});
