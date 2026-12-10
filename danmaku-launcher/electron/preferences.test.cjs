'use strict';

const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { DEFAULTS, sanitize, resolvePreferences, createPreferenceStore } = require('./preferences.cjs');

const tmpFile = () => path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'prefs-')), 'preferences.json');

test('solo claves conocidas con valores válidos', () => {
  assert.deepStrictEqual(sanitize({ theme: 'light', background: 'rainbow', checkUpdates: 'sí', otra: 1 }), { theme: 'light' });
  assert.deepStrictEqual(sanitize(null), {});
  assert.deepStrictEqual(sanitize([1, 2]), {});
});

test('prioridad: entorno > guardado > defecto, con claves bloqueadas', () => {
  const r = resolvePreferences({ minimizeOnPlay: true, theme: 'light' }, { TOUHOU_KEEP_WINDOW: '1' });
  assert.strictEqual(r.values.minimizeOnPlay, false);
  assert.strictEqual(r.values.theme, 'light');
  assert.strictEqual(r.values.discordPresence, DEFAULTS.discordPresence);
  assert.deepStrictEqual(r.locked, { minimizeOnPlay: true });
  assert.deepStrictEqual(resolvePreferences({}, { TOUHOU_DISCORD: '0', TOUHOU_UPDATE_DISABLED: '1' }).locked, {
    discordPresence: true,
    checkUpdates: true,
  });
});

test('guardar persiste, avisa y rechaza valores inválidos o bloqueados', () => {
  const file = tmpFile();
  const store = createPreferenceStore({ filePath: file, env: { TOUHOU_DISCORD: '0' } });
  const seen = [];
  store.onChange((snap, key) => seen.push([key, snap.values[key]]));
  store.set('theme', 'light');
  assert.deepStrictEqual(JSON.parse(fs.readFileSync(file, 'utf8')), { theme: 'light' });
  assert.deepStrictEqual(seen, [['theme', 'light']]);
  assert.throws(() => store.set('theme', 'neón'), /no válida/);
  assert.throws(() => store.set('discordPresence', true), /fijada por el sistema/);
  assert.throws(() => store.set('__proto__', true), /no válida/);
  // Otra instancia lee lo guardado.
  assert.strictEqual(createPreferenceStore({ filePath: file, env: {} }).get().values.theme, 'light');
  // Sin restos del archivo temporal.
  assert.deepStrictEqual(fs.readdirSync(path.dirname(file)), ['preferences.json']);
});

test('archivo corrupto se ignora sin romper', () => {
  const file = tmpFile();
  fs.writeFileSync(file, '{ esto no es json');
  assert.deepStrictEqual(createPreferenceStore({ filePath: file, env: {} }).get().values, DEFAULTS);
});

test('migración: solo importa lo que aún no está guardado', () => {
  const file = tmpFile();
  const store = createPreferenceStore({ filePath: file, env: {} });
  store.set('theme', 'dark');
  assert.deepStrictEqual(store.importMissing({ theme: 'light', background: 'minimal', x: 1 }), ['background']);
  assert.deepStrictEqual(store.get().values.theme, 'dark');
  assert.deepStrictEqual(store.get().values.background, 'minimal');
  assert.deepStrictEqual(store.importMissing({ background: 'off' }), []);
});

test('accesibilidad: fuente y tamaño de texto solo con valores permitidos', () => {
  assert.deepStrictEqual(sanitize({ font: 'dyslexic', textScale: 1.3 }), { font: 'dyslexic', textScale: 1.3 });
  assert.deepStrictEqual(sanitize({ font: 'comic-sans', textScale: 2, otro: 1 }), {});
  assert.deepStrictEqual(sanitize({ textScale: '1.15' }), {});
  assert.strictEqual(DEFAULTS.textScale, 1);
});
