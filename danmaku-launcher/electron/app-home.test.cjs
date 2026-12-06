'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const os = require('os');
const path = require('path');

const {
  canonicalAppImagePath,
  planRelocation,
  relocateAppImage,
  findStrayAppImages,
  findBrokenDesktopShortcuts,
  isAppImageFile,
  execTarget,
} = require('./app-home.cjs');

function tmpHome() {
  return fs.mkdtempSync(path.join(os.tmpdir(), 'app-home-'));
}

/** Archivo con cabecera de AppImage tipo 2 (ELF + "AI\x02"). */
function fakeAppImage(file, body = 'payload') {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  const head = Buffer.from([0x7f, 0x45, 0x4c, 0x46, 2, 1, 1, 0, 0x41, 0x49, 0x02]);
  fs.writeFileSync(file, Buffer.concat([head, Buffer.from(body)]));
}

test('la carpeta fija vive dentro de los datos del launcher', () => {
  const env = { HOME: '/home/ana' };
  assert.equal(
    canonicalAppImagePath(env),
    '/home/ana/.local/share/touhou-launcher/app/TouhouLauncher-x86_64.AppImage'
  );
  assert.equal(
    canonicalAppImagePath({ HOME: '/home/ana', XDG_DATA_HOME: '/data' }),
    '/data/touhou-launcher/app/TouhouLauncher-x86_64.AppImage'
  );
});

test('planRelocation: solo se mueve un AppImage que corre fuera de casa', () => {
  const home = tmpHome();
  const env = { HOME: home };
  assert.equal(planRelocation({ env }).action, 'none', 'sin APPIMAGE');

  const src = path.join(home, 'Downloads', 'TouhouLauncher-x86_64.AppImage');
  fakeAppImage(src);
  assert.equal(planRelocation({ env: { ...env, APPIMAGE: src } }).action, 'relocate');
  assert.equal(
    planRelocation({ env: { ...env, APPIMAGE: src, TOUHOU_NO_RELOCATE: '1' } }).reason,
    'disabled'
  );

  const target = canonicalAppImagePath(env);
  fakeAppImage(target);
  assert.equal(planRelocation({ env: { ...env, APPIMAGE: target } }).reason, 'already-home');
});

test('relocateAppImage copia, guarda .previous y borra el original', () => {
  const home = tmpHome();
  const env = { HOME: home };
  const target = canonicalAppImagePath(env);
  fakeAppImage(target, 'old');
  const src = path.join(home, 'AppImages', 'touhou.appimage');
  fakeAppImage(src, 'new');

  const result = relocateAppImage({ source: src, target });
  assert.equal(result.success, true);
  assert.equal(result.removedSource, true);
  assert.equal(fs.existsSync(src), false);
  assert.match(fs.readFileSync(target, 'utf8'), /new$/);
  assert.match(fs.readFileSync(`${target}.previous`, 'utf8'), /old$/);
  assert.equal(fs.statSync(target).mode & 0o111, 0o111, 'ejecutable');
  assert.equal(fs.existsSync(`${target}.installing`), false);
});

test('relocateAppImage nunca borra un AppImage dentro de un checkout de git', () => {
  const home = tmpHome();
  fs.mkdirSync(path.join(home, 'repo', '.git'), { recursive: true });
  const src = path.join(home, 'repo', 'dist', 'TouhouLauncher-x86_64.AppImage');
  fakeAppImage(src);
  const result = relocateAppImage({ source: src, target: canonicalAppImagePath({ HOME: home }) });
  assert.equal(result.success, true);
  assert.equal(result.removedSource, false);
  assert.equal(fs.existsSync(src), true);
});

test('findStrayAppImages solo encuentra copias reales del launcher', () => {
  const home = tmpHome();
  const env = { HOME: home };
  const stray = path.join(home, 'Downloads', 'TouhouLauncher-x86_64.AppImage');
  fakeAppImage(stray);
  const strayPrev = path.join(home, 'Descargas', 'TouhouLauncher-1.2.1.AppImage.previous');
  fakeAppImage(strayPrev);
  // Mismo nombre pero no es un AppImage: no se toca.
  fs.writeFileSync(path.join(home, 'Downloads', 'TouhouLauncher-notes.AppImage'), 'texto');
  // Otro AppImage ajeno.
  fakeAppImage(path.join(home, 'Downloads', 'Krita.AppImage'));
  // La copia instalada y su respaldo nunca son "sueltas".
  fakeAppImage(canonicalAppImagePath(env));
  fakeAppImage(`${canonicalAppImagePath(env)}.previous`);

  const found = findStrayAppImages({ env }).sort();
  assert.deepEqual(found, [strayPrev, stray].sort());
});

test('findBrokenDesktopShortcuts solo marca accesos nuestros rotos', () => {
  const home = tmpHome();
  const desk = path.join(home, 'Escritorio');
  fs.mkdirSync(desk, { recursive: true });
  const live = path.join(home, 'live.AppImage');
  fakeAppImage(live);
  fs.writeFileSync(path.join(desk, 'roto.desktop'), `[Desktop Entry]\nExec="${home}/gone.AppImage" %u\nStartupWMClass=touhou-launcher\n`);
  fs.writeFileSync(path.join(desk, 'vivo.desktop'), `[Desktop Entry]\nExec="${live}"\nIcon=touhou-launcher\n`);
  fs.writeFileSync(path.join(desk, 'ajeno.desktop'), `[Desktop Entry]\nExec=${home}/nada\nIcon=firefox\n`);

  const broken = findBrokenDesktopShortcuts({ env: { HOME: home }, dirs: [desk] });
  assert.deepEqual(broken, [path.join(desk, 'roto.desktop')]);
});

test('execTarget entiende Exec con y sin comillas', () => {
  assert.equal(execTarget('Exec="/a b/c.AppImage" %u'), '/a b/c.AppImage');
  assert.equal(execTarget('Exec=/usr/bin/x --flag'), '/usr/bin/x');
  assert.equal(execTarget('Name=x'), null);
});

test('isAppImageFile reconoce la firma tipo 2', () => {
  const home = tmpHome();
  const ok = path.join(home, 'a.AppImage');
  fakeAppImage(ok);
  const bad = path.join(home, 'b.AppImage');
  fs.writeFileSync(bad, 'nope');
  assert.equal(isAppImageFile(ok), true);
  assert.equal(isAppImageFile(bad), false);
  assert.equal(isAppImageFile(path.join(home, 'none')), false);
});
