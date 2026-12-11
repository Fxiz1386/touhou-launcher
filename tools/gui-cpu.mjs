// CPU y RAM de la GUI en reposo: 10 s por fondo animado, sin foco,
// minimizada y con Preferencias abierta (Electron real, CDP en 9333/9334).
// Restaura el fondo que hubiera. Uso: node tools/gui-cpu.mjs <backend>
import { spawn } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
const GUI = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'danmaku-launcher');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const el = spawn(path.join(GUI, 'node_modules/electron/dist/electron'), ['--no-sandbox', '--no-zygote', GUI, '--remote-debugging-port=9333', '--inspect=9334'], {
  env: { ...process.env, TOUHOU_KEEP_WINDOW: '1', TOUHOU_UPDATE_DISABLED: '1', TOUHOU_DISCORD: '0', TOUHOU_LAUNCHER_BIN: process.argv[2] || process.env.TOUHOU_LAUNCHER_BIN }, cwd: GUI, stdio: 'ignore', detached: true });
const connect = async (url) => {
  const sock = new WebSocket(url); let id = 0; const pend = new Map();
  sock.onmessage = (m) => { const d = JSON.parse(m.data); if (pend.has(d.id)) { pend.get(d.id)(d); pend.delete(d.id); } };
  await new Promise((r) => (sock.onopen = r));
  const call = (method, params = {}) => new Promise((r) => { const i = ++id; pend.set(i, r); sock.send(JSON.stringify({ id: i, method, params })); });
  const ev = async (e) => (await call('Runtime.evaluate', { expression: e, returnByValue: true, awaitPromise: true })).result?.result?.value;
  return { sock, call, ev };
};
function procs() {
  const out = [];
  for (const pid of readdirSync('/proc').filter((p) => /^\d+$/.test(p))) {
    try {
      const stat = readFileSync(`/proc/${pid}/stat`, 'utf8'); const f = stat.slice(stat.lastIndexOf(')') + 2).split(' ');
      if (Number(f[2]) !== el.pid) continue;
      const cmd = readFileSync(`/proc/${pid}/cmdline`, 'utf8').split(/[\0 ]/);
      if (!cmd.join(' ').includes('electron/dist/electron')) continue;
      let type = (cmd.find((a) => a.startsWith('--type=')) || '--type=main').slice(7);
      if (cmd.some((a) => a.includes('utility-sub-type=network'))) type = 'network';
      const roll = readFileSync(`/proc/${pid}/smaps_rollup`, 'utf8');
      const mb = (Number(/^Pss:\s+(\d+)/m.exec(roll)[1]) + Number(/^SwapPss:\s+(\d+)/m.exec(roll)?.[1] || 0)) / 1024;
      out.push({ pid, type, ticks: Number(f[11]) + Number(f[12]), mb });
    } catch {}
  }
  return out;
}
const byType = (list, key) => list.reduce((a, p) => ((a[p.type] = (a[p.type] || 0) + p[key]), a), {});
async function cpu(label, secs = 10) {
  const a = byType(procs(), 'ticks'); await sleep(secs * 1000); const b = procs(); const t = byType(b, 'ticks');
  const pct = Object.fromEntries(Object.keys(t).map((k) => [k, +(((t[k] - (a[k] || 0)) / secs)).toFixed(1)]));
  const total = +Object.values(pct).reduce((x, y) => x + y, 0).toFixed(1);
  const ram = byType(b, 'mb'); const ramTotal = Math.round(Object.values(ram).reduce((x, y) => x + y, 0));
  console.log(`${label.padEnd(28)} CPU total ${String(total).padStart(5)} % ${JSON.stringify(pct)} | RAM ${ramTotal} MB ${JSON.stringify(Object.fromEntries(Object.entries(ram).map(([k, v]) => [k, Math.round(v)])))}`);
}
try {
  let page, main;
  for (let i = 0; i < 80 && !(page && main); i++) {
    try { page ??= (await (await fetch('http://127.0.0.1:9333/json/list')).json()).find((p) => p.url.endsWith('/dist/index.html'))?.webSocketDebuggerUrl; } catch {}
    try { main ??= (await (await fetch('http://127.0.0.1:9334/json/list')).json())[0]?.webSocketDebuggerUrl; } catch {}
    if (!(page && main)) await sleep(250);
  }
  const R = await connect(page), M = await connect(main);
  for (let i = 0; i < 40 && !(await R.ev(`/Instalados \\([1-9]/.test(document.body.innerText)`)); i++) await sleep(250);
  await R.call('Emulation.setFocusEmulationEnabled', { enabled: true });
  await R.ev(`window.dispatchEvent(new Event('focus'))`);
  const before = await R.ev(`window.danmakuAPI.getPreferences().then(p => p.values.background)`);
  await sleep(4000);
  const win = (fn) => M.ev(`(() => { const { BrowserWindow } = process.mainModule.require('electron'); const w = BrowserWindow.getAllWindows().find(w => w.isVisible() || w.isMinimized()); ${fn}; return true; })()`);
  for (const mode of ['sakura', 'danmaku', 'minimal', 'off']) {
    await R.ev(`window.danmakuAPI.setPreference('background', '${mode}')`); await sleep(2500);
    await cpu(`fondo ${mode} (enfocada)`);
  }
  await R.ev(`window.danmakuAPI.setPreference('background', 'danmaku')`); await sleep(1500);
  await R.call('Emulation.setFocusEmulationEnabled', { enabled: false });
  await win('w.blur()'); await R.ev(`window.dispatchEvent(new Event('blur'))`); await sleep(1500);
  await cpu('danmaku sin foco');
  await win('w.minimize()'); await sleep(2500);
  await cpu('danmaku minimizada');
  await win('w.restore()'); await sleep(1000);
  await R.call('Emulation.setFocusEmulationEnabled', { enabled: true }); await R.ev(`window.dispatchEvent(new Event('focus'))`);
  await R.ev(`[...document.querySelectorAll('button')].find(b => b.getAttribute('aria-label') === 'Abrir preferencias')?.click()`); await sleep(1500);
  await cpu('danmaku con Preferencias');
  await win('w.restore()'); await sleep(1500);
  await R.ev(`window.danmakuAPI.setPreference('background', ${JSON.stringify(before)})`);
  R.sock.close(); M.sock.close();
} finally { process.kill(-el.pid); }
