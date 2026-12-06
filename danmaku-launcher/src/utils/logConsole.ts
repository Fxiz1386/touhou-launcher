// Lógica pura de la consola de registros: une las acciones de la GUI
// (lanzar, guardar ajustes, desinstalar…) con el registro propio del launcher
// (proceso principal, llamadas al backend, mensajes de la interfaz).

import type { LauncherLogEntry, RustIpcLog } from '../types/touhou.ts';

export type ConsoleLevel = 'debug' | 'info' | 'warn' | 'error';
export type ConsoleSource = 'action' | 'launcher' | 'backend' | 'ui';

export interface ConsoleEntry {
  id: string;
  /** ms desde epoch. */
  time: number;
  level: ConsoleLevel;
  source: ConsoleSource;
  title: string;
  /** Solo para acciones: en curso / ok / error. */
  status?: RustIpcLog['status'];
  detail?: unknown;
  /** Registro del juego asociado (logs/<id>.log), si lo hay. */
  logPath?: string;
}

export const SOURCE_LABELS: Record<ConsoleSource, string> = {
  action: 'Acción',
  launcher: 'Launcher',
  backend: 'Backend',
  ui: 'Interfaz',
};

export const LEVEL_LABELS: Record<ConsoleLevel, string> = {
  debug: 'DEBUG',
  info: 'INFO',
  warn: 'AVISO',
  error: 'ERROR',
};

const LEVEL_RANK: Record<ConsoleLevel, number> = { debug: 0, info: 1, warn: 2, error: 3 };

const ACTION_TITLES: Record<string, string> = {
  launch_game: 'Lanzar',
  stop_game: 'Detener juego',
  write_binary_cfg: 'Guardar ajustes',
  uninstall_game: 'Desinstalar',
  open_directory: 'Abrir carpeta',
};

function gameOf(payload: Record<string, unknown>): string {
  const id = payload.gameId ?? payload.game_id;
  return typeof id === 'string' ? id.toUpperCase() : '';
}

/** Convierte una acción de la GUI en una entrada de consola. */
export function fromAction(log: RustIpcLog): ConsoleEntry {
  const base = ACTION_TITLES[log.command] ?? log.command;
  const game = gameOf(log.payload);
  const response = log.response ?? {};
  const logPath = typeof response.logPath === 'string' ? response.logPath : undefined;
  const error = typeof response.error === 'string' ? response.error : undefined;
  const title = [base, game].filter(Boolean).join(' ') + (log.status === 'error' && error ? `: ${error}` : '');
  return {
    id: log.id,
    time: log.createdAt ?? 0,
    level: log.status === 'error' ? 'error' : 'info',
    source: 'action',
    title,
    status: log.status,
    detail: { parámetros: log.payload, respuesta: log.response },
    logPath,
  };
}

/** Convierte una entrada del registro del launcher. */
export function fromLauncher(entry: LauncherLogEntry): ConsoleEntry {
  const time = Date.parse(entry.time);
  return {
    id: entry.id,
    time: Number.isNaN(time) ? 0 : time,
    level: entry.level,
    source: entry.source,
    title: entry.message,
    detail: entry.detail,
  };
}

/** Une ambas fuentes, de la más reciente a la más antigua. */
export function mergeEntries(actions: RustIpcLog[], launcher: LauncherLogEntry[]): ConsoleEntry[] {
  return [...actions.map(fromAction), ...launcher.map(fromLauncher)].sort((a, b) => b.time - a.time);
}

/** Agrega entradas nuevas sin duplicar ids y conserva solo las últimas `max`. */
export function appendLauncherEntries(
  prev: LauncherLogEntry[],
  incoming: LauncherLogEntry[],
  max = 500
): LauncherLogEntry[] {
  const seen = new Set(prev.map((e) => e.id));
  const fresh = incoming.filter((e) => !seen.has(e.id));
  if (fresh.length === 0) return prev;
  const next = [...prev, ...fresh];
  return next.length > max ? next.slice(next.length - max) : next;
}

export interface ConsoleFilter {
  sources: ConsoleSource[];
  /** Nivel mínimo visible. */
  minLevel: ConsoleLevel;
  query: string;
}

function detailText(detail: unknown): string {
  if (detail === undefined) return '';
  try {
    return JSON.stringify(detail);
  } catch {
    return String(detail);
  }
}

export function filterEntries(entries: ConsoleEntry[], filter: ConsoleFilter): ConsoleEntry[] {
  const q = filter.query.trim().toLowerCase();
  const min = LEVEL_RANK[filter.minLevel];
  return entries.filter((e) => {
    if (!filter.sources.includes(e.source)) return false;
    if (LEVEL_RANK[e.level] < min) return false;
    if (!q) return true;
    return `${e.title} ${detailText(e.detail)}`.toLowerCase().includes(q);
  });
}

export function countByLevel(entries: ConsoleEntry[]): Record<ConsoleLevel, number> {
  const counts: Record<ConsoleLevel, number> = { debug: 0, info: 0, warn: 0, error: 0 };
  for (const e of entries) counts[e.level] += 1;
  return counts;
}

function pad(n: number): string {
  return String(n).padStart(2, '0');
}

export function formatClock(ms: number): string {
  const d = new Date(ms);
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

/**
 * Texto plano para «Copiar», en orden cronológico (más fácil de leer pegado).
 * Con `home`, la carpeta personal se reemplaza por `~` para poder compartirlo.
 */
export function formatForCopy(entries: ConsoleEntry[], home?: string | null): string {
  const text = [...entries]
    .sort((a, b) => a.time - b.time)
    .map((e) => {
      const detail = e.detail === undefined ? '' : `\n    ${detailText(e.detail)}`;
      return `[${formatClock(e.time)}] ${LEVEL_LABELS[e.level].padEnd(5)} [${SOURCE_LABELS[e.source]}] ${e.title}${detail}`;
    })
    .join('\n');
  return home && home !== '/' ? text.split(home).join('~') : text;
}
