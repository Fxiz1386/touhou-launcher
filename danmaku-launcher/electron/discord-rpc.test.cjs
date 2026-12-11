'use strict';

const test = require('node:test');
const assert = require('node:assert');
const { EventEmitter } = require('node:events');
const { encodeFrame, decodeFrames, socketCandidates, buildActivity, createDiscordPresence } = require('./discord-rpc.cjs');

test('tramas: codificar y decodificar, también partidas', () => {
  const a = encodeFrame(0, { v: 1, client_id: '123' });
  assert.strictEqual(a.readUInt32LE(0), 0);
  assert.strictEqual(a.readUInt32LE(4), a.length - 8);
  const both = Buffer.concat([a, encodeFrame(1, { evt: 'READY' })]);
  const half = decodeFrames(both.subarray(0, both.length - 3));
  assert.strictEqual(half.frames.length, 1);
  const all = decodeFrames(Buffer.concat([half.rest, both.subarray(both.length - 3)]));
  assert.deepStrictEqual(all.frames.map((f) => f.data), [{ evt: 'READY' }]);
});

test('rutas del socket: normal, Flatpak y Snap', () => {
  const c = socketCandidates({ XDG_RUNTIME_DIR: '/run/user/1000' });
  assert.strictEqual(c[0], '/run/user/1000/discord-ipc-0');
  assert.ok(c.includes('/run/user/1000/app/com.discordapp.Discord/discord-ipc-0'));
  assert.ok(c.includes('/run/user/1000/snap.discord/discord-ipc-9'));
});

test('actividad con título, inicio y portada opcional', () => {
  const a = buildActivity({ title: 'TH12 · Undefined Fantastic Object', code: 'TH12', startedAt: 1_000_000 });
  assert.deepStrictEqual(a.timestamps, { start: 1000 });
  assert.strictEqual(a.details, 'TH12 · Undefined Fantastic Object');
  assert.strictEqual(a.assets, undefined);
  assert.strictEqual(buildActivity({ code: 'TH12', coverUrl: 'https://x/TH12.jpg' }).assets.large_image, 'https://x/TH12.jpg');
});

test('sin ID de aplicación no se conecta a nada', () => {
  let connects = 0;
  const p = createDiscordPresence({ clientId: '', connect: () => { connects += 1; } });
  assert.strictEqual(p.setActivity({ details: 'x' }), false);
  assert.strictEqual(connects, 0);
});

test('handshake y actividad tras READY con un Discord simulado', () => {
  const written = [];
  const sock = new EventEmitter();
  sock.destroyed = false;
  sock.write = (b) => written.push(decodeFrames(b).frames[0]);
  sock.end = () => {};
  const p = createDiscordPresence({ clientId: '42', env: { XDG_RUNTIME_DIR: '/r' }, connect: () => sock });
  p.setActivity({ details: 'TH12' });
  sock.emit('connect');
  assert.deepStrictEqual(written[0], { op: 0, data: { v: 1, client_id: '42' } });
  assert.strictEqual(written.length, 1, 'no envía la actividad antes de READY');
  sock.emit('data', encodeFrame(1, { evt: 'READY' }));
  assert.strictEqual(written[1].data.cmd, 'SET_ACTIVITY');
  assert.strictEqual(written[1].data.args.activity.details, 'TH12');
  p.clear();
  assert.strictEqual(written[2].data.args.activity, null);
});

test('si el primer socket falla prueba el siguiente', () => {
  const tried = [];
  const p = createDiscordPresence({
    clientId: '1',
    env: { XDG_RUNTIME_DIR: '/r' },
    connect: (path) => {
      tried.push(path);
      const s = new EventEmitter();
      s.destroyed = false;
      s.write = () => {};
      setImmediate(() => s.emit('error', new Error('ENOENT')));
      return s;
    },
  });
  p.setActivity({ details: 'x' });
  return new Promise((resolve) => setTimeout(() => {
    assert.ok(tried.length >= 2 && tried[1] === '/r/discord-ipc-1');
    resolve();
  }, 30));
});
