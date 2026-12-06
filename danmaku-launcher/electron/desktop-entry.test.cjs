'use strict';

const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { buildDesktopEntry, ensureDesktopEntry, isOurLegacyEntry, DESKTOP_NAME } = require('./desktop-entry.cjs');

function tmp() {
  return fs.mkdtempSync(path.join(os.tmpdir(), 'desktop-entry-'));
}

test('sin APPIMAGE no escribe el acceso directo', () => {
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

test('retira duplicados del launcher y respeta los ajenos', () => {
  const data = tmp();
  const apps = path.join(data, 'applications');
  fs.mkdirSync(apps, { recursive: true });
  const write = (name, body) => fs.writeFileSync(path.join(apps, name), `[Desktop Entry]\n${body}\n`);
  write('appimagekit_abc-Touhou_Launcher.desktop', 'Name=Touhou\nIcon=touhou-launcher');
  write('th12.desktop', 'Name=TH12\nExec=/home/u/th12/run.sh');
  write('touhou.desktop', 'Name=Otra cosa\nExec=/usr/bin/foo'); // nombre heredado pero contenido ajeno
  write('brave.desktop', 'Name=Brave\nIcon=brave');
  write('wine-extension-reg.desktop', 'Name=Regedit\nIcon=regedit');

  const env = { APPIMAGE: '/a/T.AppImage', XDG_DATA_HOME: data };
  const result = ensureDesktopEntry({ env });
  assert.deepStrictEqual(result.removed.sort(), ['appimagekit_abc-Touhou_Launcher.desktop', 'th12.desktop']);
  const left = fs.readdirSync(apps).sort();
  assert.deepStrictEqual(left, ['brave.desktop', DESKTOP_NAME, 'touhou.desktop', 'wine-extension-reg.desktop'].sort());
});

test('fuera del AppImage limpia duplicados pero no toca el acceso de install.sh', () => {
  const data = tmp();
  const apps = path.join(data, 'applications');
  fs.mkdirSync(apps, { recursive: true });
  const ours = '[Desktop Entry]\nExec="/repo/launch.sh"\nIcon=touhou-launcher\nStartupWMClass=touhou-launcher\n';
  fs.writeFileSync(path.join(apps, DESKTOP_NAME), ours);
  fs.writeFileSync(path.join(apps, 'danmaku-launcher.desktop'), '[Desktop Entry]\nName=Danmaku Launcher\n');

  const result = ensureDesktopEntry({ env: { XDG_DATA_HOME: data } });
  assert.strictEqual(result.status, 'cleaned');
  assert.deepStrictEqual(fs.readdirSync(apps), [DESKTOP_NAME]);
  assert.strictEqual(fs.readFileSync(path.join(apps, DESKTOP_NAME), 'utf8'), ours);
});

test('el icono se actualiza si cambió en el AppImage', () => {
  const data = tmp();
  const appDir = tmp();
  const env = { APPIMAGE: '/a/T.AppImage', APPDIR: appDir, XDG_DATA_HOME: data };
  fs.writeFileSync(path.join(appDir, 'touhou-launcher.png'), 'v1');
  ensureDesktopEntry({ env });
  fs.writeFileSync(path.join(appDir, 'touhou-launcher.png'), 'v2');
  assert.strictEqual(ensureDesktopEntry({ env }).status, 'installed');
  assert.strictEqual(fs.readFileSync(path.join(data, 'icons/hicolor/512x512/apps/touhou-launcher.png'), 'utf8'), 'v2');
});

test('isOurLegacyEntry nunca marca nuestro propio archivo', () => {
  assert.strictEqual(isOurLegacyEntry(DESKTOP_NAME, 'StartupWMClass=touhou-launcher'), false);
});
