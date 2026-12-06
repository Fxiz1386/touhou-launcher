'use strict';

const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { buildDesktopEntry, ensureDesktopEntry, DESKTOP_NAME } = require('./desktop-entry.cjs');

function tmp() {
  return fs.mkdtempSync(path.join(os.tmpdir(), 'desktop-entry-'));
}

test('sin APPIMAGE no hace nada', () => {
  assert.strictEqual(ensureDesktopEntry({ env: { XDG_DATA_HOME: tmp() } }).status, 'skipped');
});

test('TOUHOU_NO_DESKTOP_ENTRY=1 lo desactiva', () => {
  const env = { APPIMAGE: '/x/a.AppImage', XDG_DATA_HOME: tmp(), TOUHOU_NO_DESKTOP_ENTRY: '1' };
  assert.strictEqual(ensureDesktopEntry({ env }).status, 'skipped');
});

test('Exec entrecomilla rutas con espacios', () => {
  const entry = buildDesktopEntry('/home/u/Mis Juegos/Touhou.AppImage');
  assert.match(entry, /^Exec="\/home\/u\/Mis Juegos\/Touhou\.AppImage" %u$/m);
});

test('instala, es idempotente y se actualiza si el AppImage se mueve', () => {
  const data = tmp();
  const appDir = tmp();
  fs.writeFileSync(path.join(appDir, 'touhou-launcher.png'), 'png');
  const env = { APPIMAGE: '/a/T.AppImage', APPDIR: appDir, XDG_DATA_HOME: data };

  assert.strictEqual(ensureDesktopEntry({ env }).status, 'installed');
  const desktop = path.join(data, 'applications', DESKTOP_NAME);
  assert.ok(fs.readFileSync(desktop, 'utf8').includes('/a/T.AppImage'));
  assert.ok(fs.existsSync(path.join(data, 'icons/hicolor/512x512/apps/touhou-launcher.png')));

  assert.strictEqual(ensureDesktopEntry({ env }).status, 'unchanged');

  env.APPIMAGE = '/b/T.AppImage';
  assert.strictEqual(ensureDesktopEntry({ env }).status, 'installed');
  assert.ok(fs.readFileSync(desktop, 'utf8').includes('/b/T.AppImage'));
});
