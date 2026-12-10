'use strict';

// Discord Rich Presence por el socket IPC local de Discord, sin dependencias.
// Trama: [op u32 LE][longitud u32 LE][JSON]. op 0 = handshake, 1 = frame,
// 2 = close. Si Discord no está abierto, o no hay ID de aplicación
// configurado, todo es silencioso: nunca afecta al lanzamiento del juego.

const net = require('node:net');
const path = require('node:path');

const OP_HANDSHAKE = 0;
const OP_FRAME = 1;
const OP_CLOSE = 2;

function encodeFrame(op, payload) {
  const json = Buffer.from(JSON.stringify(payload), 'utf8');
  const header = Buffer.alloc(8);
  header.writeUInt32LE(op, 0);
  header.writeUInt32LE(json.length, 4);
  return Buffer.concat([header, json]);
}

/** Tramas completas de un búfer; devuelve también lo que sobra. */
function decodeFrames(buffer) {
  const frames = [];
  let rest = buffer;
  while (rest.length >= 8) {
    const op = rest.readUInt32LE(0);
    const len = rest.readUInt32LE(4);
    if (rest.length < 8 + len) break;
    let data = null;
    try {
      data = JSON.parse(rest.subarray(8, 8 + len).toString('utf8'));
    } catch {
      data = null;
    }
    frames.push({ op, data });
    rest = rest.subarray(8 + len);
  }
  return { frames, rest };
}

/** Rutas posibles del socket (Discord normal, Flatpak y Snap), 0–9. */
function socketCandidates(env = process.env) {
  const base = env.XDG_RUNTIME_DIR || env.TMPDIR || env.TMP || env.TEMP || '/tmp';
  const dirs = [base, path.join(base, 'app/com.discordapp.Discord'), path.join(base, 'snap.discord')];
  const out = [];
  for (const dir of dirs) for (let i = 0; i < 10; i++) out.push(path.join(dir, `discord-ipc-${i}`));
  return out;
}

/** Actividad a mostrar mientras se juega. */
function buildActivity({ title, code, startedAt, coverUrl }) {
  const activity = {
    details: String(title || code || 'Touhou').slice(0, 128),
    state: 'Desde Touhou Launcher',
    timestamps: { start: Math.floor((startedAt || Date.now()) / 1000) },
    instance: false,
  };
  if (coverUrl) activity.assets = { large_image: coverUrl, large_text: String(code || title || '').slice(0, 128) };
  return activity;
}

/**
 * Cliente mínimo: conecta, hace el handshake y fija/borra la actividad.
 * `log` recibe mensajes de depuración (nunca lanza).
 */
function createDiscordPresence({ clientId, env = process.env, log = () => {}, connect = net.createConnection } = {}) {
  let socket = null;
  let ready = false;
  let pending = null;
  let nonce = 0;

  const send = (op, payload) => {
    if (socket && !socket.destroyed) socket.write(encodeFrame(op, payload));
  };
  const flush = () => {
    if (ready && pending !== undefined && pending !== null) {
      send(OP_FRAME, pending);
      pending = null;
    }
  };

  function tryConnect(candidates) {
    if (candidates.length === 0) {
      log('Discord no está abierto (sin socket IPC)');
      return;
    }
    const [first, ...others] = candidates;
    const s = connect(first);
    let buffer = Buffer.alloc(0);
    s.once('connect', () => {
      socket = s;
      send(OP_HANDSHAKE, { v: 1, client_id: clientId });
    });
    s.on('data', (chunk) => {
      const { frames, rest } = decodeFrames(Buffer.concat([buffer, chunk]));
      buffer = rest;
      for (const f of frames) {
        if (f.op === OP_FRAME && f.data && f.data.evt === 'READY') {
          ready = true;
          log('Discord Rich Presence conectado');
          flush();
        } else if (f.op === OP_CLOSE || (f.data && f.data.evt === 'ERROR')) {
          log(`Discord rechazó la conexión: ${JSON.stringify(f.data)}`);
        }
      }
    });
    s.once('error', () => {
      if (socket === s) socket = null;
      if (!ready) tryConnect(others);
    });
    s.once('close', () => {
      if (socket === s) {
        socket = null;
        ready = false;
      }
    });
  }

  function setActivity(activity) {
    if (!clientId) return false;
    pending = { cmd: 'SET_ACTIVITY', args: { pid: process.pid, activity }, nonce: String(++nonce) };
    if (!socket) tryConnect(socketCandidates(env));
    else flush();
    return true;
  }

  function clear() {
    if (!clientId || !socket) return;
    pending = { cmd: 'SET_ACTIVITY', args: { pid: process.pid, activity: null }, nonce: String(++nonce) };
    flush();
  }

  function close() {
    if (socket && !socket.destroyed) socket.end();
    socket = null;
    ready = false;
  }

  return { setActivity, clear, close, isEnabled: () => Boolean(clientId) };
}

module.exports = { encodeFrame, decodeFrames, socketCandidates, buildActivity, createDiscordPresence };
