#!/usr/bin/env node
// Smoke test visual de la GUI: arranca el Electron real con depuración remota,
// recorre biblioteca, ficha de un juego y cada modal en tema oscuro y claro, y
// guarda capturas PNG para compararlas entre versiones. También prueba que las
// teclas de la ficha se iluminan (W + J).
//
// Uso: node tools/gui-smoke.mjs <carpeta-salida> [JUEGO]   (por defecto TH12)
// SMOKE_PREFS='{"font":"dyslexic","textScale":1.3}' fija preferencias durante
// la prueba (se restauran al terminar) para revisar la accesibilidad.
// Requiere `npm run build` previo (usa danmaku-launcher/dist).
import { spawn } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const APP = path.join(ROOT, 'danmaku-launcher');
const OUT = path.resolve(process.argv[2] || 'gui-smoke');
const GAME = process.argv[3] || 'TH12';
const PORT = 9333;
mkdirSync(OUT, { recursive: true });

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const electron = spawn(path.join(APP, 'node_modules/.bin/electron'), ['.', `--remote-debugging-port=${PORT}`], {
  cwd: APP,
  env: { ...process.env, TOUHOU_KEEP_WINDOW: '1' },
  stdio: 'ignore',
  // Grupo propio: al terminar se mata Electron con todos sus procesos hijos.
  detached: true,
});
const stopElectron = () => {
  try {
    process.kill(-electron.pid, 'SIGTERM');
  } catch {
    // Ya terminó.
  }
};

let failures = 0;
const fail = (msg) => {
  failures += 1;
  console.error(`FALLO: ${msg}`);
};

async function pageSocket() {
  for (let i = 0; i < 60; i++) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
      const page = list.find((p) => p.type === 'page' && p.url.endsWith('/dist/index.html'));
      if (page) return page.webSocketDebuggerUrl;
    } catch {
      // Electron aún arrancando.
    }
    await sleep(500);
  }
  throw new Error('la ventana principal no apareció');
}

try {
  const sock = new WebSocket(await pageSocket());
  let seq = 0;
  const pending = new Map();
  sock.onmessage = (m) => {
    const d = JSON.parse(m.data);
    if (pending.has(d.id)) {
      pending.get(d.id)(d);
      pending.delete(d.id);
    }
  };
  await new Promise((r) => (sock.onopen = r));
  const call = (method, params = {}) =>
    new Promise((r) => {
      const id = ++seq;
      pending.set(id, r);
      sock.send(JSON.stringify({ id, method, params }));
    });
  const ev = async (expression) =>
    (await call('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })).result?.result?.value;
  const shot = async (name) => {
    const r = await call('Page.captureScreenshot', { format: 'png' });
    writeFileSync(path.join(OUT, `${name}.png`), Buffer.from(r.result.data, 'base64'));
    console.log(`captura ${name}.png`);
  };
  const key = (type, code, k, vk) => call('Input.dispatchKeyEvent', { type, code, key: k, windowsVirtualKeyCode: vk });

  const waitReady = async () => {
    for (let i = 0; i < 40; i++) {
      // Lista cargada y estado del backend recibido (el contador deja de ser 0).
      if (await ev(`/Instalados \\([1-9]/.test(document.body.innerText)`)) return;
      await sleep(250);
    }
    console.log('aviso: sin juegos instalados o el backend no respondió');
  };
  const setTheme = (t) =>
    ev(`(() => { const r = document.querySelector('[class*="theme-dark"],[class*="theme-light"]');
      if (!r) return false; r.classList.remove('theme-dark','theme-light'); r.classList.add('theme-${t}'); return true; })()`);
  const selectGame = () =>
    ev(`(() => { const el = [...document.querySelectorAll('*')].find(e => e.children.length === 0 && e.textContent.trim() === '${GAME}');
      if (!el) return false; const card = el.closest('[data-game-card], .cursor-pointer') || el;
      card.scrollIntoView({ block: 'center' }); card.click(); return true; })()`);
  const openBy = (label) =>
    ev(`(() => { const b = [...document.querySelectorAll('button')].find(b => b.getAttribute('aria-label') === ${JSON.stringify(label)} || b.textContent.trim() === ${JSON.stringify(label)});
      if (!b) return false; b.focus(); b.click(); return true; })()`);
  // Modal abierto: un diálogo accesible o, en su defecto, la capa fija z-50 de los modales.
  const dialogOpen = () => ev(`!!document.querySelector('[role="dialog"], div.fixed.inset-0.z-50')`);

  // Preferencias temporales (p. ej. accesibilidad) y su restauración.
  const smokePrefs = process.env.SMOKE_PREFS ? JSON.parse(process.env.SMOKE_PREFS) : null;
  let restorePrefs = null;
  if (smokePrefs) {
    await waitReady();
    const before = await ev(`window.danmakuAPI.getPreferences().then(p => p.values)`);
    restorePrefs = Object.fromEntries(Object.keys(smokePrefs).map((k) => [k, before[k]]));
    for (const [k, v] of Object.entries(smokePrefs)) await ev(`window.danmakuAPI.setPreference(${JSON.stringify(k)}, ${JSON.stringify(v)})`);
    console.log(`preferencias de prueba: ${JSON.stringify(smokePrefs)}`);
  }
  // Contenido que se sale por los lados (sin contar zonas con scroll ni texto
  // recortado a propósito con truncate / line-clamp).
  const overflowReport = () =>
    ev(`(() => {
      const out = [];
      for (const el of document.querySelectorAll('header, header *, main, main *, [role=dialog] *')) {
        if (el.scrollWidth <= el.clientWidth + 1 || el.clientWidth === 0) continue;
        if (el.tagName === 'SELECT' || el.closest('select')) continue;
        const cs = getComputedStyle(el);
        if (/(auto|scroll|hidden|clip)/.test(cs.overflowX) || cs.textOverflow === 'ellipsis' || cs.webkitLineClamp !== 'none') continue;
        if (el.closest('[class*=truncate],[class*=line-clamp]')) continue;
        // Solo cuenta si un descendiente visible sobresale de verdad (no un
        // tooltip oculto con visibility:hidden).
        const box = el.getBoundingClientRect();
        const sticksOut = [...el.querySelectorAll('*')].some((d) => {
          const r = d.getBoundingClientRect();
          if (r.width === 0 || r.right <= box.right + 1) return false;
          const ds = getComputedStyle(d);
          return ds.visibility !== 'hidden' && ds.display !== 'none' && !d.closest('.invisible');
        });
        if (!sticksOut) continue;
        out.push((el.className && typeof el.className === 'string' ? el.className.split(' ').slice(0, 3).join('.') : el.tagName) + ' «' + (el.textContent || '').trim().slice(0, 30) + '»');
      }
      return [...new Set(out)].slice(0, 8);
    })()`);
  const checkOverflow = async (where) => {
    const items = await overflowReport();
    if (items.length) console.log(`aviso desbordamiento (${where}): ${items.join(' | ')}`);
  };

  // Botón de la barra → nombre de la captura.
  const MODALS = [
    ['Añadir juegos', 'modal-anadir-juegos'],
    ['Consola de Registros', 'modal-consola'],
    ['Abrir diagnóstico y reparación del sistema', 'modal-sistema'],
    ['Abrir preferencias', 'modal-preferencias'],
  ];

  for (const theme of ['dark', 'light']) {
    // Recargar durante el arranque aborta la carga y ensucia launcher.log:
    // solo se recarga a partir de la segunda pasada.
    if (theme !== 'dark') {
      await call('Page.reload');
      await sleep(800);
    }
    await waitReady();
    await setTheme(theme);
    await sleep(300);
    await shot(`${theme}-biblioteca`);
    await checkOverflow(`${theme}/biblioteca`);
    if (!(await selectGame())) fail(`no se encontró ${GAME} en la biblioteca`);
    if (!(await ev(`!!document.querySelector('[aria-current="true"][tabindex="0"]')`))) fail(`${theme}: la tarjeta seleccionada no es enfocable`);
    await sleep(500);
    // Los controles llegan con el estado del backend: se espera a que aparezcan.
    let controls = false;
    for (let i = 0; i < 20 && !controls; i++) {
      controls = await ev(`(() => { const h=[...document.querySelectorAll('h3')].find(e=>e.textContent.trim()==='Controles'); if (!h) return false; h.scrollIntoView({block:'center'}); return true; })()`);
      if (!controls) await sleep(250);
    }
    if (!controls) fail(`${theme}: la ficha de ${GAME} no muestra Controles`);
    await key('keyDown', 'KeyW', 'w', 87);
    await key('keyDown', 'KeyJ', 'j', 74);
    await sleep(250);
    await shot(`${theme}-ficha-teclas`);
    await key('keyUp', 'KeyW', 'w', 87);
    await key('keyUp', 'KeyJ', 'j', 74);

    // Estadísticas: se despliegan, se espera a los datos y se comprueba que no hay error.
    const statsOpened = await ev(`(() => { const s=[...document.querySelectorAll('aside summary')].find(e=>e.textContent.includes('Estadísticas')); if(!s) return false; s.click(); s.scrollIntoView({block:'start'}); return true; })()`);
    if (!statsOpened) fail(`${theme}: la ficha de ${GAME} no tiene «Estadísticas»`);
    else {
      for (let i = 0; i < 40 && (await ev(`/Leyendo puntuaciones/.test(document.body.innerText)`)); i++) await sleep(250);
      if (await ev(`/No se pudieron cargar las estadísticas|más antiguo que la interfaz/.test(document.body.innerText)`)) fail(`${theme}: las estadísticas de ${GAME} no cargan`);
      await sleep(200);
      await shot(`${theme}-ficha-estadisticas`);
    }

    // Vista de lista (portadas compactas) y vuelta a la cuadrícula.
    if (await openBy('Vista de lista')) {
      await sleep(400);
      await shot(`${theme}-lista`);
      await checkOverflow(`${theme}/lista`);
      await openBy('Vista de cuadrícula');
      await sleep(300);
    } else fail('no se encontró «Vista de lista»');

    for (const [label, name] of MODALS) {
      if (!(await openBy(label))) {
        fail(`no se encontró el botón «${label}»`);
        continue;
      }
      await sleep(400);
      // Diagnóstico y consola cargan datos del backend: se espera a que terminen.
      for (let i = 0; i < 40 && (await ev(`/Consultando|Cargando/.test(document.body.innerText)`)); i++) await sleep(250);
      await shot(`${theme}-${name}`);
      await checkOverflow(`${theme}/${name}`);
      // Accesibilidad: diálogo con nombre, foco dentro y Tab sin escaparse.
      if (!(await ev(`!!document.querySelector('[role="dialog"][aria-modal="true"][aria-label]')`))) fail(`${theme}/${name}: sin role=dialog/aria-modal/aria-label`);
      if (!(await ev(`!!document.querySelector('[role="dialog"]')?.contains(document.activeElement)`))) fail(`${theme}/${name}: el foco no entra en el modal`);
      let escaped = false;
      for (let i = 0; i < 20 && !escaped; i++) {
        await key('keyDown', 'Tab', 'Tab', 9);
        await key('keyUp', 'Tab', 'Tab', 9);
        escaped = !(await ev(`!!document.querySelector('[role="dialog"]')?.contains(document.activeElement)`));
      }
      if (escaped) fail(`${theme}/${name}: Tab saca el foco del modal`);
      // Esc debe cerrar cualquier modal.
      await key('keyDown', 'Escape', 'Escape', 27);
      await key('keyUp', 'Escape', 'Escape', 27);
      await sleep(300);
      const backTo = await ev(`(() => { const a = document.activeElement; return a ? (a.getAttribute('aria-label') || a.textContent.trim()) : ''; })()`);
      if (backTo !== label) fail(`${theme}/${name}: al cerrar, el foco no vuelve al botón (está en «${backTo}»)`);
      if (await dialogOpen()) {
        fail(`${name}: Esc no lo cierra`);
        await call('Page.reload');
        await sleep(800);
        await waitReady();
        await setTheme(theme);
      }
    }
  }
  if (restorePrefs) {
    for (const [k, v] of Object.entries(restorePrefs)) await ev(`window.danmakuAPI.setPreference(${JSON.stringify(k)}, ${JSON.stringify(v)})`);
    console.log(`preferencias restauradas: ${JSON.stringify(restorePrefs)}`);
  }
  sock.close();
} catch (e) {
  fail(String(e));
} finally {
  stopElectron();
}

console.log(failures ? `${failures} fallo(s)` : 'OK');
process.exit(failures ? 1 : 0);
