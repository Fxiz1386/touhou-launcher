import test from 'node:test';
import assert from 'node:assert/strict';
import {
  appendLauncherEntries,
  countByLevel,
  filterEntries,
  formatForCopy,
  fromAction,
  mergeEntries,
} from './logConsole.ts';
import type { LauncherLogEntry, RustIpcLog } from '../types/touhou.ts';

const action = (over: Partial<RustIpcLog> = {}): RustIpcLog => ({
  id: 'a1',
  timestamp: '9:00:00',
  createdAt: Date.parse('2026-12-06T09:00:00Z'),
  command: 'launch_game',
  payload: { gameId: 'th15' },
  response: {},
  status: 'success',
  ...over,
});

const entry = (over: Partial<LauncherLogEntry> = {}): LauncherLogEntry => ({
  id: 'L1',
  time: '2026-12-06T09:00:05Z',
  level: 'info',
  source: 'backend',
  message: 'cli launch th15 → ok (110 ms)',
  ...over,
});

test('fromAction da un título legible, nivel según estado y log del juego', () => {
  const ok = fromAction(action({ response: { logPath: '/p/logs/th15.log' } }));
  assert.equal(ok.title, 'Lanzar TH15');
  assert.equal(ok.level, 'info');
  assert.equal(ok.logPath, '/p/logs/th15.log');

  const bad = fromAction(action({ status: 'error', response: { error: 'sin Wine' } }));
  assert.equal(bad.title, 'Lanzar TH15: sin Wine');
  assert.equal(bad.level, 'error');
});

test('mergeEntries ordena de la más reciente a la más antigua', () => {
  const merged = mergeEntries([action()], [entry()]);
  assert.deepEqual(merged.map((e) => e.id), ['L1', 'a1']);
});

test('appendLauncherEntries no duplica y recorta al máximo', () => {
  const a = entry({ id: 'x' });
  const b = entry({ id: 'y' });
  const prev = [a];
  assert.equal(appendLauncherEntries(prev, [a]), prev);
  assert.deepEqual(appendLauncherEntries(prev, [a, b]).map((e) => e.id), ['x', 'y']);
  assert.deepEqual(appendLauncherEntries([a, b], [entry({ id: 'z' })], 2).map((e) => e.id), ['y', 'z']);
});

test('filterEntries filtra por origen, nivel mínimo y texto (también en el detalle)', () => {
  const all = mergeEntries(
    [action()],
    [
      entry({ id: 'd', level: 'debug', message: 'cli status' }),
      entry({ id: 'w', level: 'warn', source: 'launcher', message: 'aviso', detail: { path: '~/pfx' } }),
    ]
  );
  const base = { sources: ['action', 'launcher', 'backend', 'ui'] as const, minLevel: 'info' as const, query: '' };
  assert.deepEqual(filterEntries(all, { ...base, sources: [...base.sources] }).map((e) => e.id).sort(), ['a1', 'w']);
  assert.deepEqual(filterEntries(all, { ...base, sources: ['backend'], minLevel: 'debug' }).map((e) => e.id), ['d']);
  assert.deepEqual(filterEntries(all, { ...base, sources: [...base.sources], query: 'PFX' }).map((e) => e.id), ['w']);
});

test('countByLevel y formatForCopy en orden cronológico', () => {
  const all = mergeEntries([action()], [entry({ level: 'error', detail: { code: 1 } })]);
  assert.deepEqual(countByLevel(all), { debug: 0, info: 1, warn: 0, error: 1 });
  const text = formatForCopy(all);
  const lines = text.split('\n');
  assert.match(lines[0], /INFO {2}\[Acción\] Lanzar TH15$/);
  assert.match(text, /ERROR \[Backend\] cli launch th15/);
  assert.match(text, /\{"code":1\}/);
});

test('formatForCopy cambia la carpeta personal por ~', () => {
  const all = mergeEntries([action({ response: { logPath: '/home/ana/TH/logs/th15.log' } })], []);
  assert.match(formatForCopy(all, '/home/ana'), /"~\/TH\/logs\/th15\.log"/);
  assert.doesNotMatch(formatForCopy(all, '/home/ana'), /\/home\/ana/);
});
