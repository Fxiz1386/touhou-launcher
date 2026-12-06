import { useState } from 'react';
import { AlertTriangle, ChevronDown, ChevronUp, FileText, Stethoscope, X } from 'lucide-react';
import type { LaunchFailure } from '../types/touhou.ts';

interface Props {
  failure: LaunchFailure;
  onDismiss: () => void;
  onOpenSystemDoctor: () => void;
}

/**
 * Aviso cuando un juego no llegó a abrirse (Wine, DLL faltante, Gamescope…).
 * Muestra el motivo, las últimas líneas del log y accesos al log y al
 * diagnóstico del sistema.
 */
export default function LaunchErrorBanner({ failure, onDismiss, onOpenSystemDoctor }: Props) {
  const [showDetails, setShowDetails] = useState(false);
  const [logError, setLogError] = useState<string | null>(null);

  const openLog = async () => {
    if (!failure.logPath || !window.danmakuAPI?.openLaunchLog) return;
    const res = await window.danmakuAPI.openLaunchLog(failure.logPath);
    setLogError(res.success ? null : res.error ?? 'No se pudo abrir el log.');
  };

  return (
    <div
      role="alert"
      className="mx-6 mt-3 mb-2 rounded-xl border border-rose-500/30 bg-gradient-to-r from-rose-950/60 via-neutral-900 to-neutral-900 px-4 py-3 shadow-lg backdrop-blur-md"
    >
      <div className="flex items-start gap-3">
        <div className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-rose-500/15 text-rose-300">
          <AlertTriangle className="h-4 w-4" />
        </div>
        <div className="min-w-0 flex-1">
          <p className="text-sm font-semibold text-neutral-100">
            {failure.gameTitle} {failure.heading ?? 'no pudo iniciarse'}
          </p>
          <p className="mt-0.5 break-words text-xs text-neutral-400">{failure.error}</p>

          <div className="mt-2 flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={onOpenSystemDoctor}
              className="inline-flex items-center gap-1.5 rounded-lg bg-rose-500/20 px-3 py-1.5 text-xs font-medium text-rose-100 hover:bg-rose-500/30"
            >
              <Stethoscope className="h-3.5 w-3.5" />
              Revisar sistema
            </button>
            {failure.logPath && (
              <button
                type="button"
                onClick={openLog}
                className="inline-flex items-center gap-1.5 rounded-lg bg-neutral-800 px-3 py-1.5 text-xs font-medium text-neutral-200 hover:bg-neutral-700"
              >
                <FileText className="h-3.5 w-3.5" />
                Abrir log
              </button>
            )}
            {failure.logTail && (
              <button
                type="button"
                onClick={() => setShowDetails((v) => !v)}
                aria-expanded={showDetails}
                className="inline-flex items-center gap-1 px-2 py-1.5 text-xs text-neutral-400 hover:text-neutral-200"
              >
                {showDetails ? <ChevronUp className="h-3.5 w-3.5" /> : <ChevronDown className="h-3.5 w-3.5" />}
                Detalles
              </button>
            )}
            {logError && <span className="text-xs text-rose-300">{logError}</span>}
          </div>

          {showDetails && failure.logTail && (
            <pre className="mt-2 max-h-48 overflow-auto whitespace-pre-wrap break-all rounded-lg bg-black/40 p-2 font-mono text-[11px] leading-relaxed text-neutral-300">
              {failure.logTail}
            </pre>
          )}
        </div>
        <button
          type="button"
          onClick={onDismiss}
          aria-label="Cerrar aviso"
          className="rounded-md p-1 text-neutral-500 hover:bg-neutral-800 hover:text-neutral-200"
        >
          <X className="h-4 w-4" />
        </button>
      </div>
    </div>
  );
}
