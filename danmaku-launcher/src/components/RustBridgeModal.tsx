import { useMemo, useState } from 'react';
import {
  AlertCircle,
  AlertTriangle,
  Check,
  ChevronRight,
  Copy,
  FileText,
  Loader2,
  Search,
  Terminal,
  Trash2,
} from 'lucide-react';
import type { LauncherLogEntry, RustIpcLog } from '../types/touhou.ts';
import {
  type ConsoleEntry,
  type ConsoleLevel,
  type ConsoleSource,
  LEVEL_LABELS,
  SOURCE_LABELS,
  countByLevel,
  filterEntries,
  formatClock,
  formatForCopy,
  mergeEntries,
} from '../utils/logConsole.ts';

interface RustBridgeModalProps {
  isOpen: boolean;
  onClose: () => void;
  ipcLogs: RustIpcLog[];
  launcherLog?: LauncherLogEntry[];
  launcherLogPath?: string | null;
  /** Carpeta personal: «Copiar» la sustituye por ~. */
  homeDir?: string | null;
  onClearLogs?: () => void;
}

const ALL_SOURCES: ConsoleSource[] = ['action', 'launcher', 'backend', 'ui'];

const LEVEL_OPTIONS: { value: ConsoleLevel; label: string }[] = [
  { value: 'debug', label: 'Todo (con depuración)' },
  { value: 'info', label: 'Normal' },
  { value: 'warn', label: 'Avisos y errores' },
  { value: 'error', label: 'Solo errores' },
];

const LEVEL_STYLE: Record<ConsoleLevel, string> = {
  debug: 'text-neutral-500 border-neutral-700',
  info: 'text-sky-300 border-sky-800/70',
  warn: 'text-amber-300 border-amber-700/70',
  error: 'text-rose-300 border-rose-700/70',
};

const ROW_STYLE: Record<ConsoleLevel, string> = {
  debug: 'text-neutral-500',
  info: 'text-neutral-200',
  warn: 'text-amber-100 bg-amber-950/20',
  error: 'text-rose-100 bg-rose-950/25',
};

function DetailBlock({ entry }: { entry: ConsoleEntry }) {
  const [opening, setOpening] = useState(false);
  const [openError, setOpenError] = useState<string | null>(null);

  const openGameLog = async () => {
    if (!entry.logPath || !window.danmakuAPI?.openLaunchLog) return;
    setOpening(true);
    const res = await window.danmakuAPI.openLaunchLog(entry.logPath).catch((e) => ({ success: false, error: String(e) }));
    setOpening(false);
    setOpenError(res.success ? null : res.error ?? 'No se pudo abrir el registro');
  };

  return (
    <div className="ml-6 mt-1.5 mb-1 space-y-2">
      {entry.detail !== undefined && (
        <pre className="max-h-64 overflow-auto whitespace-pre-wrap break-all rounded bg-black/60 p-2 text-[11px] text-neutral-300">
          {typeof entry.detail === 'string' ? entry.detail : JSON.stringify(entry.detail, null, 2)}
        </pre>
      )}
      {entry.logPath && (
        <div className="flex items-center gap-2">
          <button
            onClick={openGameLog}
            disabled={opening}
            className="flex items-center gap-1.5 rounded border border-neutral-700 bg-neutral-800 px-2 py-1 text-[11px] text-neutral-200 hover:bg-neutral-700 disabled:opacity-50"
          >
            <FileText className="h-3 w-3" />
            Abrir registro del juego
          </button>
          {openError && <span className="text-[11px] text-rose-400">{openError}</span>}
        </div>
      )}
    </div>
  );
}

function LogRow({ entry, expanded, onToggle }: { entry: ConsoleEntry; expanded: boolean; onToggle: () => void }) {
  const expandable = entry.detail !== undefined || Boolean(entry.logPath);
  const running = entry.status === 'running';
  return (
    <li className={`rounded px-2 py-1 ${ROW_STYLE[entry.level]}`}>
      <button
        type="button"
        onClick={expandable ? onToggle : undefined}
        aria-expanded={expandable ? expanded : undefined}
        className={`flex w-full items-start gap-2 text-left ${expandable ? 'cursor-pointer' : 'cursor-default'}`}
      >
        <ChevronRight
          className={`mt-0.5 h-3 w-3 shrink-0 transition-transform ${expanded ? 'rotate-90' : ''} ${expandable ? 'text-neutral-500' : 'opacity-0'}`}
        />
        <span className="shrink-0 tabular-nums text-neutral-500">{formatClock(entry.time)}</span>
        <span className={`shrink-0 w-12 rounded border px-1 text-center text-[10px] font-bold ${LEVEL_STYLE[entry.level]}`}>
          {LEVEL_LABELS[entry.level]}
        </span>
        <span className="shrink-0 w-16 text-[10px] uppercase tracking-wide text-neutral-500">{SOURCE_LABELS[entry.source]}</span>
        <span className="min-w-0 flex-1 break-words">
          {entry.title}
          {running && (
            <span className="ml-2 inline-flex items-center gap-1 text-amber-300">
              <Loader2 className="h-3 w-3 animate-spin" /> en curso
            </span>
          )}
        </span>
      </button>
      {expanded && <DetailBlock entry={entry} />}
    </li>
  );
}

export default function RustBridgeModal({
  isOpen,
  onClose,
  ipcLogs,
  launcherLog = [],
  launcherLogPath = null,
  homeDir = null,
  onClearLogs,
}: RustBridgeModalProps) {
  const [copied, setCopied] = useState(false);
  const [sources, setSources] = useState<ConsoleSource[]>(ALL_SOURCES);
  const [minLevel, setMinLevel] = useState<ConsoleLevel>('info');
  const [query, setQuery] = useState('');
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [fileError, setFileError] = useState<string | null>(null);

  const all = useMemo(() => mergeEntries(ipcLogs, launcherLog), [ipcLogs, launcherLog]);
  const visible = useMemo(() => filterEntries(all, { sources, minLevel, query }), [all, sources, minLevel, query]);
  const counts = useMemo(() => countByLevel(all), [all]);

  if (!isOpen) return null;

  const toggleSource = (s: ConsoleSource) =>
    setSources((prev) => (prev.includes(s) ? prev.filter((x) => x !== s) : [...prev, s]));

  const toggleExpanded = (id: string) =>
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(formatForCopy(visible, homeDir));
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      setFileError('No se pudo copiar al portapapeles');
    }
  };

  const openLauncherFile = async () => {
    if (!launcherLogPath || !window.danmakuAPI?.openLaunchLog) return;
    const res = await window.danmakuAPI.openLaunchLog(launcherLogPath).catch((e) => ({ success: false, error: String(e) }));
    setFileError(res.success ? null : res.error ?? 'No se pudo abrir launcher.log');
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/85 p-4 backdrop-blur-md">
      <div className="relative flex max-h-[90vh] w-full max-w-5xl flex-col overflow-hidden rounded-2xl border border-neutral-800 bg-neutral-900 shadow-2xl">
        {/* Cabecera */}
        <div className="flex items-center justify-between gap-3 border-b border-neutral-800 bg-neutral-950/90 px-6 py-4">
          <div className="flex items-center gap-3">
            <div className="flex h-9 w-9 items-center justify-center rounded-lg border border-rose-500/30 bg-rose-600/20 text-rose-400">
              <Terminal className="h-5 w-5" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-neutral-100">Consola de registros</h3>
              <p className="text-[11px] text-neutral-400">
                Acciones de los juegos, eventos del launcher, llamadas al backend y mensajes de la interfaz
              </p>
            </div>
          </div>
          <div className="flex items-center gap-2 text-[11px]">
            {counts.error > 0 && (
              <button
                onClick={() => setMinLevel('error')}
                className="flex items-center gap-1 rounded-full border border-rose-700/60 bg-rose-950/40 px-2 py-0.5 text-rose-300"
                title="Ver solo errores"
              >
                <AlertCircle className="h-3 w-3" /> {counts.error}
              </button>
            )}
            {counts.warn > 0 && (
              <button
                onClick={() => setMinLevel('warn')}
                className="flex items-center gap-1 rounded-full border border-amber-700/60 bg-amber-950/40 px-2 py-0.5 text-amber-300"
                title="Ver avisos y errores"
              >
                <AlertTriangle className="h-3 w-3" /> {counts.warn}
              </button>
            )}
            <button
              onClick={onClose}
              aria-label="Cerrar consola"
              className="ml-1 rounded-lg p-1.5 text-neutral-400 transition-colors hover:bg-neutral-800 hover:text-white"
            >
              ✕
            </button>
          </div>
        </div>

        {/* Filtros */}
        <div className="flex flex-wrap items-center gap-3 border-b border-neutral-800 bg-neutral-950/40 px-6 py-2.5">
          <div className="flex items-center gap-1.5" role="group" aria-label="Origen">
            {ALL_SOURCES.map((s) => {
              const on = sources.includes(s);
              return (
                <button
                  key={s}
                  onClick={() => toggleSource(s)}
                  aria-pressed={on}
                  className={`rounded-md px-2.5 py-1 text-[11px] font-medium transition-colors ${
                    on ? 'bg-rose-600 text-white shadow' : 'bg-neutral-800/80 text-neutral-400 hover:bg-neutral-700'
                  }`}
                >
                  {SOURCE_LABELS[s]}
                </button>
              );
            })}
          </div>

          <select
            value={minLevel}
            onChange={(e) => setMinLevel(e.target.value as ConsoleLevel)}
            aria-label="Nivel mínimo"
            className="rounded-md border border-neutral-700 bg-neutral-800 px-2 py-1 text-[11px] text-neutral-200"
          >
            {LEVEL_OPTIONS.map((o) => (
              <option key={o.value} value={o.value}>
                {o.label}
              </option>
            ))}
          </select>

          <label className="flex min-w-[10rem] flex-1 items-center gap-1.5 rounded-md border border-neutral-700 bg-neutral-800 px-2 py-1">
            <Search className="h-3 w-3 text-neutral-500" />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Buscar (p. ej. th15, dxvk, error)"
              className="w-full bg-transparent text-[11px] text-neutral-200 outline-none placeholder:text-neutral-500"
            />
          </label>
        </div>

        {/* Registros */}
        <div className="flex-1 overflow-y-auto bg-black/80 p-3 font-mono text-xs">
          {visible.length === 0 ? (
            <div className="space-y-2 py-16 text-center text-neutral-500">
              <Terminal className="mx-auto h-8 w-8 opacity-30" />
              <p className="text-sm font-semibold text-neutral-400">
                {all.length === 0 ? 'Sin actividad todavía' : 'Ningún registro coincide con los filtros'}
              </p>
              <p className="mx-auto max-w-md text-xs">
                {all.length === 0
                  ? 'Aquí aparecen los lanzamientos, la reparación del sistema, los errores del launcher y cada llamada al backend.'
                  : 'Prueba a activar más orígenes o a bajar el nivel mínimo.'}
              </p>
            </div>
          ) : (
            <ul className="space-y-0.5">
              {visible.map((entry) => (
                <LogRow
                  key={entry.id}
                  entry={entry}
                  expanded={expanded.has(entry.id)}
                  onToggle={() => toggleExpanded(entry.id)}
                />
              ))}
            </ul>
          )}
        </div>

        {/* Pie */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-neutral-800 bg-neutral-950/90 px-6 py-3">
          <span className="font-mono text-[11px] text-neutral-400">
            {visible.length} de {all.length} {all.length === 1 ? 'registro' : 'registros'}
            {fileError && <span className="ml-3 text-rose-400">{fileError}</span>}
          </span>
          <div className="flex items-center gap-2">
            {onClearLogs && (
              <button
                onClick={onClearLogs}
                className="flex items-center gap-1.5 rounded-lg border border-neutral-700 bg-neutral-800 px-3 py-1.5 text-[11px] text-neutral-300 transition-colors hover:bg-neutral-700"
                title="Vacía la consola (launcher.log se conserva)"
              >
                <Trash2 className="h-3 w-3 text-neutral-400" />
                Limpiar
              </button>
            )}
            {launcherLogPath && (
              <button
                onClick={openLauncherFile}
                className="flex items-center gap-1.5 rounded-lg border border-neutral-700 bg-neutral-800 px-3 py-1.5 text-[11px] text-neutral-300 transition-colors hover:bg-neutral-700"
                title="Abre logs/launcher.log con el historial completo"
              >
                <FileText className="h-3 w-3 text-neutral-400" />
                Abrir launcher.log
              </button>
            )}
            <button
              onClick={handleCopy}
              disabled={visible.length === 0}
              className="flex items-center gap-1.5 rounded-lg bg-rose-600 px-3 py-1.5 text-[11px] font-semibold text-white shadow transition-colors hover:bg-rose-500 disabled:opacity-50"
              title="Copia los registros visibles (tu carpeta personal aparece como ~)"
            >
              {copied ? <Check className="h-3 w-3 text-emerald-300" /> : <Copy className="h-3 w-3" />}
              {copied ? 'Copiado' : 'Copiar'}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
