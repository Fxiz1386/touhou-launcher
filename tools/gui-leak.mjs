// Prueba de fugas de memoria de la GUI (Electron real, CDP en 9333/9334).
// Repite ciclos de uso (cambiar de juego + estadísticas, abrir/cerrar cada
// ventana, cuadrícula/lista, búsqueda) y, cada 10, fuerza la recolección de
// basura y mide heap del renderer y del proceso principal, nodos DOM,
// listeners y RAM (PSS+swap) por proceso. Sin fugas, todo se estabiliza.
// Uso: CYCLES=100 node tools/gui-leak.mjs <backend> [salida.json]
import { spawn } from 'node:child_process';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
const CYCLES = Number(process.env.CYCLES || 40);
const GUI = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'danmaku-launcher');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const el = spawn(path.join(GUI, 'node_modules/electron/dist/electron'), ['--no-sandbox', '--no-zygote', GUI, '--remote-debugging-port=9333', '--inspect=9334'], {
  env: { ...process.env, TOUHOU_KEEP_WINDOW: '1', TOUHOU_UPDATE_DISABLED: '1', TOUHOU_DISCORD: '0', TOUHOU_LAUNCHER_BIN: process.argv[2] || process.env.TOUHOU_LAUNCHER_BIN },
  cwd: GUI, stdio: 'ignore', detached: true,
});
const connect = async (url) => {
  const sock = new WebSocket(url); let id = 0; const pend = new Map();
  sock.onmessage = (m) => { const d = JSON.parse(m.data); if (pend.has(d.id)) { pend.get(d.id)(d); pend.delete(d.id); } };
  await new Promise((r) => (sock.onopen = r));
  const call = (method, params = {}) => new Promise((r) => { const i = ++id; pend.set(i, r); sock.send(JSON.stringify({ id: i, method, params })); });
  const ev = async (e) => (await call('Runtime.evaluate', { expression: e, returnByValue: true, awaitPromise: true })).result?.result?.value;
  return { sock, call, ev };
};
// PSS por tipo de proceso del grupo de Electron.
function procMem() {
  const out = {};
  for (const pid of readdirSync('/proc').filter((p) => /^\d+$/.test(p))) {
    try {
      const stat = readFileSync(`/proc/${pid}/stat`, 'utf8');
      const pgid = Number(stat.slice(stat.lastIndexOf(')') + 2).split(' ')[2]);
      if (pgid !== el.pid) continue;
      const cmd = readFileSync(`/proc/${pid}/cmdline`, 'utf8').split(/[\0 ]/);
      if (!cmd.join(' ').includes('electron/dist/electron')) continue;
      const type = (cmd.find((a) => a.startsWith('--type=')) || '--type=main').slice(7) + (cmd.some((a) => a.includes('utility-sub-type=network')) ? ':network' : cmd.some((a) => a.includes('audio')) ? ':audio' : '');
      const roll = readFileSync(`/proc/${pid}/smaps_rollup`, 'utf8');
      const pss = Number(/^Pss:\s+(\d+)/m.exec(roll)[1]) + Number(/^SwapPss:\s+(\d+)/m.exec(roll)?.[1] || 0);
      out[type] = (out[type] || 0) + Math.round(pss / 1024);
    } catch {}
  }
  return out;
}
try {
  let page, main;
  for (let i = 0; i < 80 && !(page && main); i++) {
    try { page ??= (await (await fetch('http://127.0.0.1:9333/json/list')).json()).find((p) => p.url.endsWith('/dist/index.html'))?.webSocketDebuggerUrl; } catch {}
    try { main ??= (await (await fetch('http://127.0.0.1:9334/json/list')).json())[0]?.webSocketDebuggerUrl; } catch {}
    if (!(page && main)) await sleep(250);
  }
  const R = await connect(page), M = await connect(main);
  await R.call('HeapProfiler.enable'); await M.call('HeapProfiler.enable');
  for (let i = 0; i < 40 && !(await R.ev(`/Instalados \\([1-9]/.test(document.body.innerText)`)); i++) await sleep(250);
  await sleep(3000);
  const games = await R.ev(`[...new Set([...document.querySelectorAll('*')].filter(e => e.children.length === 0 && /^TH\\d/.test(e.textContent.trim())).map(e => e.textContent.trim()))]`);
  console.log('juegos visibles:', games.length);
  const sample = async (label) => {
    await R.call('HeapProfiler.collectGarbage'); await M.call('HeapProfiler.collectGarbage'); await sleep(400);
    await R.call('HeapProfiler.collectGarbage'); await M.call('HeapProfiler.collectGarbage');
    const rh = (await R.call('Runtime.getHeapUsage')).result;
    const mh = (await M.call('Runtime.getHeapUsage')).result;
    const dom = (await R.call('Memory.getDOMCounters')).result;
    const mainListeners = await M.ev(`(() => { try { const { ipcMain } = process.mainModule.require('electron'); return ipcMain.eventNames().reduce((n, e) => n + ipcMain.listenerCount(e), 0); } catch (e) { return -1; } })()`);
    const row = { label, rendererHeapMB: +(rh.usedSize / 1048576).toFixed(2), mainHeapMB: +(mh.usedSize / 1048576).toFixed(2), nodes: dom.nodes, listeners: dom.jsEventListeners, documents: dom.documents, ipcListeners: mainListeners, ...procMem() };
    console.log(JSON.stringify(row)); return row;
  };
  const rows = [await sample('inicio')];
  const click = (sel) => R.ev(sel);
  const openBy = (label) => R.ev(`(() => { const b = [...document.querySelectorAll('button')].find(b => b.getAttribute('aria-label') === ${JSON.stringify(label)} || b.textContent.trim() === ${JSON.stringify(label)}); if (!b) return false; b.click(); return true; })()`);
  const esc = async () => { await R.call('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 }); await R.call('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 }); };
  const t0 = Date.now();
  for (let c = 1; c <= CYCLES; c++) {
    // 1) Cambiar de juego (4 distintos) y abrir sus estadísticas.
    for (let k = 0; k < 4; k++) {
      const g = games[(c * 4 + k) % games.length];
      await click(`(() => { const el = [...document.querySelectorAll('*')].find(e => e.children.length === 0 && e.textContent.trim() === ${JSON.stringify(g)}); const card = el?.closest('[data-game-card], .cursor-pointer') || el; card?.click(); })()`);
      await sleep(150);
      await click(`(() => { const s = [...document.querySelectorAll('aside summary')].find(e => e.textContent.includes('Estadísticas')); if (s && !s.parentElement.open) s.click(); })()`);
      await sleep(250);
    }
    // 2) Cada ventana: abrir, esperar, cerrar con Esc.
    for (const m of ['Añadir juegos', 'Consola de Registros', 'Abrir diagnóstico y reparación del sistema', 'Abrir preferencias']) {
      await openBy(m); await sleep(m.startsWith('Abrir diag') ? 900 : 350); await esc(); await sleep(150);
    }
    // 3) Cuadrícula ↔ lista y búsqueda.
    await click(`document.querySelector('button[aria-label*="lista" i], button[title*="lista" i]')?.click()`); await sleep(200);
    await click(`document.querySelector('button[aria-label*="cuadr" i], button[title*="cuadr" i]')?.click()`); await sleep(200);
    await click(`(() => { const i = document.querySelector('input[type="search"], input[placeholder^="Buscar por"]'); if (!i) return; const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set; set.call(i, 'th1'); i.dispatchEvent(new Event('input', { bubbles: true })); })()`); await sleep(200);
    await click(`(() => { const i = document.querySelector('input[type="search"], input[placeholder^="Buscar por"]'); if (!i) return; const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set; set.call(i, ''); i.dispatchEvent(new Event('input', { bubbles: true })); })()`); await sleep(200);
    if (c % 10 === 0) rows.push(await sample(`ciclo ${c}`));
  }
  console.log(`duración ${(Date.now() - t0) / 1000} s`);
  if (process.argv[3]) writeFileSync(process.argv[3], JSON.stringify(rows, null, 1));
  R.sock.close(); M.sock.close();
} finally { process.kill(-el.pid); }
