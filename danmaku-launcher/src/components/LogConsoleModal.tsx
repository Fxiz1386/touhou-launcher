import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  AlertCircle,
  AlertTriangle,
  Check,
  ChevronRight,
  Copy,
  Download,
  FolderOpen,
  MonitorCog,
  FileText,
  Loader2,
  Search,
  Terminal,
  Trash2,
} from 'lucide-react';
import type { ExportLogsResult, LauncherLogEntry, RustIpcLog, SystemInfo } from '../types/touhou.ts';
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
import ModalFrame from './ModalFrame.tsx';
import SystemInfoPanel from './SystemInfoPanel.tsx';
import { importantWarningCount } from '../utils/systemInfoView.ts';

interface LogConsoleModalProps {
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
  debug: 'text-subtle border-line-strong',
  info: 'text-sky-300 border-sky-800/70',
  warn: 'text-amber-300 border-amber-700/70',
  error: 'text-rose-300 border-rose-700/70',
};

const ROW_STYLE: Record<ConsoleLevel, string> = {
  debug: 'text-subtle',
  info: 'text-ink-2',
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
        <pre className="max-h-64 overflow-auto whitespace-pre-wrap break-all rounded bg-black/60 p-2 text-xs text-ink-soft">
          {typeof entry.detail === 'string' ? entry.detail : JSON.stringify(entry.detail, null, 2)}
        </pre>
      )}
      {entry.logPath && (
        <div className="flex items-center gap-2">
          <button
            onClick={openGameLog}
            disabled={opening}
            className="flex items-center gap-1.5 rounded border border-line-strong bg-raised px-2 py-1 text-xs text-ink-2 hover:bg-raised-2 disabled:opacity-50"
          >
            <FileText className="h-3 w-3" />
            Abrir registro del juego
          </button>
          {openError && <span className="text-xs text-rose-400">{openError}</span>}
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
          className={`mt-0.5 h-3 w-3 shrink-0 transition-transform ${expanded ? 'rotate-90' : ''} ${expandable ? 'text-subtle' : 'opacity-0'}`}
        />
        <span className="shrink-0 tabular-nums text-subtle">{formatClock(entry.time)}</span>
        <span className={`shrink-0 w-12 rounded border px-1 text-center text-xs font-bold ${LEVEL_STYLE[entry.level]}`}>
          {LEVEL_LABELS[entry.level]}
        </span>
        <span className="shrink-0 w-[5.5em] text-xs uppercase tracking-wide text-subtle">{SOURCE_LABELS[entry.source]}</span>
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

export default function LogConsoleModal({
  isOpen,
  onClose,
  ipcLogs,
  launcherLog = [],
  launcherLogPath = null,
  homeDir = null,
  onClearLogs,
}: LogConsoleModalProps) {
  const [copied, setCopied] = useState(false);
  const [sources, setSources] = useState<ConsoleSource[]>(ALL_SOURCES);
  const [minLevel, setMinLevel] = useState<ConsoleLevel>('info');
  const [query, setQuery] = useState('');
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [fileError, setFileError] = useState<string | null>(null);
  const [tab, setTab] = useState<'logs' | 'system'>('logs');
  const [sysInfo, setSysInfo] = useState<SystemInfo | null>(null);
  const [sysLoading, setSysLoading] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [exported, setExported] = useState<ExportLogsResult | null>(null);

  const loadSystemInfo = useCallback(async () => {
    if (!window.danmakuAPI?.getSystemInfo) return;
    setSysLoading(true);
    try {
      setSysInfo(await window.danmakuAPI.getSystemInfo());
    } catch (e) {
      setSysInfo({ success: false, error: String(e) });
    } finally {
      setSysLoading(false);
    }
  }, []);

  // Al abrir la consola se analiza el sistema (≈0,3 s, una vez por apertura):
  // así la pestaña «Sistema» ya muestra cuántos avisos hay.
  useEffect(() => {
    if (!isOpen) return;
    setExported(null);
    void loadSystemInfo();
  }, [isOpen, loadSystemInfo]);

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

  const handleExport = async () => {
    if (!window.danmakuAPI?.exportLogs || exporting) return;
    setExporting(true);
    setFileError(null);
    setExported(null);
    try {
      const res = await window.danmakuAPI.exportLogs();
      if (res.success) setExported(res);
      else if (!res.canceled) setFileError(res.error ?? 'No se pudieron exportar los registros');
    } catch (e) {
      setFileError(String(e));
    } finally {
      setExporting(false);
    }
  };

  const sysWarnings = importantWarningCount(sysInfo);

  const openLauncherFile = async () => {
    if (!launcherLogPath || !window.danmakuAPI?.openLaunchLog) return;
    const res = await window.danmakuAPI.openLaunchLog(launcherLogPath).catch((e) => ({ success: false, error: String(e) }));
    setFileError(res.success ? null : res.error ?? 'No se pudo abrir launcher.log');
  };

  return (
    <ModalFrame label="Consola de registros" blur="md">
      <div className="relative flex max-h-[90vh] w-full max-w-5xl flex-col overflow-hidden rounded-2xl border border-line bg-surface shadow-2xl">
        {/* Cabecera */}
        <div className="flex items-center justify-between gap-3 border-b border-line bg-page/90 px-6 py-4">
          <div className="flex items-center gap-3">
            <div className="flex h-9 w-9 items-center justify-center rounded-lg border border-rose-500/30 bg-rose-600/20 text-rose-400">
              <Terminal className="h-5 w-5" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-ink">Consola de registros</h3>
              <p className="text-xs text-muted">
                Acciones de los juegos, eventos del launcher, llamadas al backend y mensajes de la interfaz
              </p>
            </div>
          </div>
          <div className="flex items-center gap-2 text-xs">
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
              className="ml-1 rounded-lg p-1.5 text-muted transition-colors hover:bg-raised hover:text-ink"
            >
              ✕
            </button>
          </div>
        </div>

        {/* Pestañas */}
        <div role="tablist" aria-label="Secciones de la consola" className="flex gap-1 border-b border-line bg-page/60 px-6 pt-2">
          {([
            ['logs', 'Registros', Terminal],
            ['system', 'Sistema', MonitorCog],
          ] as const).map(([id, label, Icon]) => (
            <button
              key={id}
              role="tab"
              aria-selected={tab === id}
              onClick={() => setTab(id)}
              className={`-mb-px flex items-center gap-1.5 rounded-t-lg border-b-2 px-3 py-2 text-xs font-semibold transition-colors ${
                tab === id ? 'border-rose-500 text-ink' : 'border-transparent text-muted hover:text-ink-2'
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
              {label}
              {id === 'system' && sysWarnings > 0 && (
                <span className="rounded-full bg-amber-500 px-1.5 text-xs font-bold text-black">{sysWarnings}</span>
              )}
            </button>
          ))}
        </div>

        {tab === 'system' ? (
          <SystemInfoPanel info={sysInfo} loading={sysLoading} onRefresh={loadSystemInfo} />
        ) : (
        <>
        {/* Filtros */}
        <div className="flex flex-wrap items-center gap-3 border-b border-line bg-page/40 px-6 py-2.5">
          <div className="flex items-center gap-1.5" role="group" aria-label="Origen">
            {ALL_SOURCES.map((s) => {
              const on = sources.includes(s);
              return (
                <button
                  key={s}
                  onClick={() => toggleSource(s)}
                  aria-pressed={on}
                  className={`rounded-md px-2.5 py-1 text-xs font-medium transition-colors ${
                    on ? 'bg-rose-600 text-on-accent shadow' : 'bg-raised/80 text-muted hover:bg-raised-2'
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
            className="rounded-md border border-line-strong bg-raised px-2 py-1 text-xs text-ink-2"
          >
            {LEVEL_OPTIONS.map((o) => (
              <option key={o.value} value={o.value}>
                {o.label}
              </option>
            ))}
          </select>

          <label className="flex min-w-[10rem] flex-1 items-center gap-1.5 rounded-md border border-line-strong bg-raised px-2 py-1">
            <Search className="h-3 w-3 text-subtle" />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Buscar (p. ej. th15, dxvk, error)"
              className="w-full bg-transparent text-xs text-ink-2 outline-none placeholder:text-subtle"
            />
          </label>
        </div>

        {/* Registros */}
        <div className="flex-1 overflow-y-auto bg-black/80 p-3 font-mono text-xs">
          {visible.length === 0 ? (
            <div className="space-y-2 py-16 text-center text-subtle">
              <Terminal className="mx-auto h-8 w-8 opacity-30" />
              <p className="text-sm font-semibold text-muted">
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
        </>
        )}

        {/* Pie */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-line bg-page/90 px-6 py-3">
          <span className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted">
            {exported ? (
              <>
                <span className="flex items-center gap-1.5 text-emerald-300">
                  <Check className="h-3.5 w-3.5" />
                  Guardado: {exported.path?.split('/').pop()} ({Math.max(1, Math.round((exported.bytes ?? 0) / 1024))} KB)
                </span>
                <button
                  onClick={() => window.danmakuAPI?.showExportInFolder?.()}
                  className="flex items-center gap-1 text-ink-soft underline-offset-2 hover:underline"
                >
                  <FolderOpen className="h-3 w-3" /> Mostrar en la carpeta
                </button>
              </>
            ) : tab === 'logs' ? (
              <span className="font-mono">
                {visible.length} de {all.length} {all.length === 1 ? 'registro' : 'registros'}
              </span>
            ) : (
              <span>Para pedir ayuda, exporta todo y comparte el .zip: tu carpeta personal y tu usuario no aparecen.</span>
            )}
            {fileError && <span className="text-rose-400">{fileError}</span>}
          </span>
          <div className="flex items-center gap-2">
            {onClearLogs && (
              <button
                onClick={onClearLogs}
                className="flex items-center gap-1.5 rounded-lg border border-line-strong bg-raised px-3 py-1.5 text-xs text-ink-soft transition-colors hover:bg-raised-2"
                title="Vacía la consola (launcher.log se conserva)"
              >
                <Trash2 className="h-3 w-3 text-muted" />
                Limpiar
              </button>
            )}
            {launcherLogPath && (
              <button
                onClick={openLauncherFile}
                className="flex items-center gap-1.5 rounded-lg border border-line-strong bg-raised px-3 py-1.5 text-xs text-ink-soft transition-colors hover:bg-raised-2"
                title="Abre logs/launcher.log con el historial completo"
              >
                <FileText className="h-3 w-3 text-muted" />
                Abrir launcher.log
              </button>
            )}
            {tab === 'logs' && (
            <button
              onClick={handleCopy}
              disabled={visible.length === 0}
              className="flex items-center gap-1.5 rounded-lg border border-line-strong bg-raised px-3 py-1.5 text-xs text-ink-soft transition-colors hover:bg-raised-2 disabled:opacity-50"
              title="Copia los registros visibles (tu carpeta personal aparece como ~)"
            >
              {copied ? <Check className="h-3 w-3 text-emerald-300" /> : <Copy className="h-3 w-3 text-muted" />}
              {copied ? 'Copiado' : 'Copiar'}
            </button>
            )}
            {window.danmakuAPI?.exportLogs && (
              <button
                onClick={handleExport}
                disabled={exporting}
                className="flex items-center gap-1.5 rounded-lg bg-rose-600 px-3 py-1.5 text-xs font-semibold text-on-accent shadow transition-colors hover:bg-rose-500 disabled:opacity-60"
                title="Guarda un .zip con todos los registros (también los de depuración y de cada juego), el diagnóstico y la información del sistema"
              >
                {exporting ? <Loader2 className="h-3 w-3 animate-spin" /> : <Download className="h-3 w-3" />}
                {exporting ? 'Exportando…' : 'Exportar todo (.zip)'}
              </button>
            )}
          </div>
        </div>
      </div>
    </ModalFrame>
  );
}
