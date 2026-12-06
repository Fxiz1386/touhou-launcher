'use strict';

const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const {
  createLauncherLog,
  captureConsole,
  redactHome,
  tailLines,
} = require('./launcher-log.cjs');

function tmpFile() {
  return path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'launcher-log-')), 'logs', 'launcher.log');
}

test('guarda entradas, las escribe en disco y avisa a los oyentes', () => {
  const file = tmpFile();
  const log = createLauncherLog({ filePath: file, home: '/home/ana' });
  const seen = [];
  log.subscribe((e) => seen.push(e));
  log.info('backend', 'cli status', { ms: 12 });
  log.error('launcher', 'fallo');

  assert.strictEqual(log.entries().length, 2);
  assert.strictEqual(seen.length, 2);
  const text = fs.readFileSync(file, 'utf8');
  assert.match(text, /INFO {2}\[backend\] cli status \{"ms":12\}/);
  assert.match(text, /ERROR \[launcher\] fallo/);
});

test('cambia la carpeta personal por ~ en mensaje y detalle', () => {
  const log = createLauncherLog({ home: '/home/ana' });
  const e = log.warn('launcher', 'ruta /home/ana/juegos', { path: '/home/ana/pfx' });
  assert.strictEqual(e.message, 'ruta ~/juegos');
  assert.deepStrictEqual(e.detail, { path: '~/pfx' });
  assert.strictEqual(redactHome('x', '/'), 'x');
});

test('limita las entradas en memoria y normaliza nivel y origen', () => {
  const log = createLauncherLog({ maxEntries: 3 });
  for (let i = 0; i < 5; i += 1) log.log('raro', 'otro', `m${i}`);
  const entries = log.entries();
  assert.deepStrictEqual(entries.map((e) => e.message), ['m2', 'm3', 'm4']);
  assert.strictEqual(entries[0].level, 'info');
  assert.strictEqual(entries[0].source, 'launcher');
});

test('rota el archivo al superar el tamaño máximo', () => {
  const file = tmpFile();
  const log = createLauncherLog({ filePath: file, maxBytes: 200 });
  for (let i = 0; i < 10; i += 1) log.info('launcher', 'x'.repeat(40));
  assert.ok(fs.existsSync(`${file}.1`));
  assert.ok(fs.statSync(file).size <= 200);
});

test('sin disco escribible sigue registrando en memoria', () => {
  // El «directorio» de logs es un archivo: mkdir falla con ENOTDIR.
  const blocker = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'launcher-log-')), 'logs');
  fs.writeFileSync(blocker, 'no soy carpeta');
  const log = createLauncherLog({ filePath: path.join(blocker, 'launcher.log') });
  log.info('launcher', 'a');
  log.info('launcher', 'b');
  assert.strictEqual(log.entries().length, 2);
});

test('captureConsole duplica console.* y se puede restaurar', () => {
  const log = createLauncherLog();
  const fake = { log() {}, info() {}, warn() {}, error() {} };
  const restore = captureConsole(log, fake);
  fake.log('hola', { a: 1 });
  fake.error(new Error('mal'));
  restore();
  fake.warn('ya no');
  const entries = log.entries();
  assert.strictEqual(entries.length, 2);
  assert.strictEqual(entries[0].message, 'hola { a: 1 }');
  assert.strictEqual(entries[1].level, 'error');
  assert.match(entries[1].message, /Error: mal/);
});

test('tailLines devuelve las últimas líneas no vacías', () => {
  assert.strictEqual(tailLines('a\n\nb\nc\n', 2), 'b\nc');
  assert.strictEqual(tailLines(undefined), '');
});
