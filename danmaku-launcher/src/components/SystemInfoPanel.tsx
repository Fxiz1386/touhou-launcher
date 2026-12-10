import { AlertCircle, AlertTriangle, CheckCircle2, Info, Loader2, RefreshCw } from 'lucide-react';
import type { SystemInfo, SystemWarning } from '../types/touhou.ts';
import { buildSections, sortedWarnings, type RowTone } from '../utils/systemInfoView.ts';

const WARNING_STYLE: Record<SystemWarning['level'], { box: string; icon: typeof AlertCircle }> = {
  error: { box: 'border-rose-500/40 bg-rose-950/40 text-rose-200', icon: AlertCircle },
  warn: { box: 'border-amber-500/40 bg-amber-950/30 text-amber-200', icon: AlertTriangle },
  info: { box: 'border-sky-500/30 bg-sky-950/30 text-sky-200', icon: Info },
};

const TONE: Record<RowTone, string> = {
  ok: 'text-emerald-300',
  bad: 'text-amber-300 font-semibold',
  plain: 'text-ink-2',
};

interface Props {
  info: SystemInfo | null;
  loading: boolean;
  onRefresh: () => void;
}

/** Pestaña «Sistema» de la consola: avisos arriba y el equipo por secciones. */
export default function SystemInfoPanel({ info, loading, onRefresh }: Props) {
  if (!info) {
    return (
      <div className="flex flex-1 items-center justify-center gap-2 py-16 text-sm text-muted">
        {loading ? (
          <>
            <Loader2 className="h-4 w-4 animate-spin" /> Analizando el sistema…
          </>
        ) : (
          'Sin información del sistema.'
        )}
      </div>
    );
  }
  if (!info.success) {
    return (
      <div className="m-6 rounded-lg border border-rose-500/40 bg-rose-950/40 p-4 text-sm text-rose-200">
        No se pudo obtener la información del sistema: {info.error ?? 'error desconocido'}
      </div>
    );
  }

  const warnings = sortedWarnings(info);
  const sections = buildSections(info);

  return (
    <div className="flex-1 space-y-4 overflow-y-auto p-6">
      <div className="flex items-center justify-between gap-3">
        {warnings.length === 0 ? (
          <p className="flex items-center gap-2 text-sm text-emerald-300">
            <CheckCircle2 className="h-4 w-4" /> No se detectó ningún problema conocido.
          </p>
        ) : (
          <p className="text-sm text-ink-soft">
            {warnings.length === 1 ? 'Un aviso' : `${warnings.length} avisos`} que pueden explicar fallos o bajones:
          </p>
        )}
        <button
          onClick={onRefresh}
          disabled={loading}
          className="flex shrink-0 items-center gap-1.5 rounded-lg border border-line-strong bg-raised px-3 py-1.5 text-xs text-ink-soft transition-colors hover:bg-raised-2 disabled:opacity-50"
        >
          <RefreshCw className={`h-3 w-3 ${loading ? 'animate-spin' : ''}`} />
          Volver a analizar
        </button>
      </div>

      {warnings.length > 0 && (
        <ul className="space-y-2">
          {warnings.map((w, i) => {
            const { box, icon: Icon } = WARNING_STYLE[w.level];
            return (
              <li key={i} className={`flex items-start gap-2 rounded-lg border px-3 py-2 text-sm ${box}`}>
                <Icon className="mt-0.5 h-4 w-4 shrink-0" />
                <span>{w.message}</span>
              </li>
            );
          })}
        </ul>
      )}

      <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
        {sections.map((section) => (
          <section key={section.title} className="rounded-xl border border-line bg-page/50 p-4">
            <h4 className="mb-2 text-xs font-mono font-semibold uppercase tracking-wider text-rose-400">{section.title}</h4>
            <dl className="space-y-1.5 text-xs">
              {section.rows.map((row) => (
                <div key={row.label} className="flex gap-3">
                  <dt className="w-28 shrink-0 text-muted">{row.label}</dt>
                  <dd className={`min-w-0 break-words ${TONE[row.tone]}`}>{row.value}</dd>
                </div>
              ))}
            </dl>
          </section>
        ))}
      </div>
    </div>
  );
}
