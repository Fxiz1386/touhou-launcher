import { useCallback, useEffect, useState } from 'react';
import { ArrowUpCircle, Download, ExternalLink, RotateCw, X } from 'lucide-react';
import type { UpdateInfo, UpdateProgress } from '../types/touhou.ts';

const RELEASES_URL = 'https://github.com/Fxiz1386/touhou-launcher/releases';

type UpdatePhase = 'idle' | 'downloading' | 'installing' | 'done' | 'error';

function withV(version: string | null | undefined): string {
  if (!version) return 'v?';
  return /^v/i.test(version) ? version : `v${version}`;
}

function formatSize(bytes: number | undefined): string | null {
  if (typeof bytes !== 'number' || !Number.isFinite(bytes) || bytes <= 0) return null;
  const mb = bytes / (1024 * 1024);
  return `${mb >= 10 ? mb.toFixed(0) : mb.toFixed(1)} MB`;
}

function errorText(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

export default function UpdateBanner() {
  const [info, setInfo] = useState<UpdateInfo | null>(null);
  const [dismissed, setDismissed] = useState(false);
  const [phase, setPhase] = useState<UpdatePhase>('idle');
  const [percent, setPercent] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Consulta inicial: solo mostramos la franja si hay una versión nueva.
  useEffect(() => {
    const api = window.danmakuAPI;
    if (!api?.getUpdateInfo) return;

    let cancelled = false;
    api
      .getUpdateInfo()
      .then((result) => {
        if (cancelled || !result) return;
        if (result.status === 'update-available') setInfo(result);
      })
      .catch((err) => {
        console.warn('No se pudo comprobar la actualización:', err);
      });

    return () => {
      cancelled = true;
    };
  }, []);

  // Progreso enviado por el proceso principal durante la instalación.
  useEffect(() => {
    const api = window.danmakuAPI;
    if (!api?.onUpdateProgress) return;

    const unsubscribe = api.onUpdateProgress((event: UpdateProgress) => {
      if (!event || typeof event !== 'object') return;

      if (event.phase === 'downloading') {
        setPhase('downloading');
        setPercent(typeof event.percent === 'number' ? event.percent : null);
      } else if (event.phase === 'installing') {
        setPhase('installing');
        setPercent(null);
      } else if (event.phase === 'done') {
        setPhase('done');
        setPercent(null);
        setError(null);
        if (event.remoteVersion) {
          setInfo((prev) =>
            prev
              ? { ...prev, remoteVersion: event.remoteVersion ?? prev.remoteVersion }
              : prev
          );
        }
      } else if (event.phase === 'error') {
        setPhase('error');
        setPercent(null);
        setError(event.error || 'La actualización falló.');
      }
    });

    return () => {
      if (typeof unsubscribe === 'function') unsubscribe();
    };
  }, []);

  const openReleases = useCallback(() => {
    const api = window.danmakuAPI;
    if (api?.openExternal) {
      api.openExternal(RELEASES_URL).catch((err) => {
        console.warn('No se pudo abrir la página de releases:', err);
      });
      return;
    }
    window.open(RELEASES_URL, '_blank', 'noopener,noreferrer');
  }, []);

  const startUpdate = useCallback(async () => {
    if (!info) return;

    // Instalación que no es AppImage: solo se puede descargar manualmente.
    if (!info.autoUpdate) {
      openReleases();
      return;
    }

    const api = window.danmakuAPI;
    if (!api?.installUpdate) {
      openReleases();
      return;
    }

    setError(null);
    setPercent(null);
    setPhase('downloading');

    try {
      const result = await api.installUpdate();
      if (!result || result.success !== true) {
        setPhase('error');
        setError(result?.error || 'No se pudo instalar la actualización.');
      } else {
        // Normalmente el evento `done` ya cambió la fase; esto lo garantiza
        // aunque el proceso principal no llegue a emitirlo.
        setPhase((prev) => (prev === 'done' ? prev : 'done'));
      }
    } catch (err) {
      setPhase('error');
      setError(errorText(err));
    }
  }, [info, openReleases]);

  const restartApp = useCallback(async () => {
    const api = window.danmakuAPI;
    if (!api?.restartApp) return;
    try {
      await api.restartApp();
    } catch (err) {
      console.warn('No se pudo reiniciar la aplicación:', err);
    }
  }, []);

  if (!window.danmakuAPI || dismissed || !info || info.status !== 'update-available') {
    return null;
  }

  const sizeLabel = formatSize(info.sizeBytes);
  const busy = phase === 'downloading' || phase === 'installing';
  const showDownloadAction = !info.autoUpdate || phase === 'error';
  const primaryLabel =
    phase === 'done'
      ? 'Reiniciar ahora'
      : showDownloadAction
        ? 'Abrir descarga'
        : 'Actualizar ahora';

  const handlePrimary = () => {
    if (phase === 'done') {
      void restartApp();
      return;
    }
    if (showDownloadAction) {
      openReleases();
      return;
    }
    if (!busy) void startUpdate();
  };

  return (
    <div className="mx-6 mt-3 mb-2 flex flex-col gap-3 rounded-xl border border-sky-500/30 bg-gradient-to-r from-sky-950/60 via-neutral-900 to-neutral-900 px-4 py-3 shadow-lg backdrop-blur-md md:flex-row md:items-center md:justify-between">
      <div className="flex items-start gap-3">
        <div className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-sky-500/15 text-sky-300">
          <ArrowUpCircle className="h-4 w-4" />
        </div>
        <div className="min-w-0">
          <p className="text-sm font-semibold text-neutral-100">
            Hay una versión nueva: {withV(info.remoteVersion)} (tenés {withV(info.localVersion)})
          </p>
          <div className="mt-0.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-neutral-400">
            {sizeLabel && <span>Aproximadamente {sizeLabel}</span>}
            {phase === 'installing' && (
              <span className="text-sky-300">Verificando e instalando…</span>
            )}
            {phase === 'done' && (
              <span className="text-emerald-300">Actualización instalada</span>
            )}
            {phase === 'error' && <span className="text-rose-300">{error}</span>}
            {phase === 'idle' && !info.autoUpdate && (
              <span>
                Esta instalación no es un AppImage: descargá la nueva versión manualmente.
              </span>
            )}
          </div>

          {phase === 'downloading' && (
            <div className="mt-2 flex items-center gap-2">
              <div className="h-1.5 w-40 overflow-hidden rounded-full bg-neutral-800">
                <div
                  className={`h-full rounded-full bg-sky-400 transition-all ${
                    percent === null ? 'w-1/2 animate-pulse' : ''
                  }`}
                  style={percent === null ? undefined : { width: `${percent}%` }}
                />
              </div>
              <span className="text-[11px] tabular-nums text-neutral-400">
                {percent === null ? 'Descargando…' : `${percent}%`}
              </span>
            </div>
          )}
        </div>
      </div>

      <div className="flex shrink-0 items-center gap-2 self-start md:self-auto">
        <button
          type="button"
          onClick={handlePrimary}
          disabled={busy}
          className="flex items-center gap-1.5 rounded-lg bg-sky-600 px-3 py-1.5 text-xs font-semibold text-white shadow transition-colors hover:bg-sky-500 disabled:cursor-not-allowed disabled:opacity-60"
        >
          {phase === 'done' ? (
            <RotateCw className="h-3.5 w-3.5" />
          ) : showDownloadAction ? (
            <ExternalLink className="h-3.5 w-3.5" />
          ) : (
            <Download className="h-3.5 w-3.5" />
          )}
          <span>{primaryLabel}</span>
        </button>

        <button
          type="button"
          onClick={openReleases}
          disabled={busy}
          className="flex items-center gap-1.5 rounded-lg border border-neutral-700 bg-neutral-800/80 px-3 py-1.5 text-xs font-semibold text-neutral-200 transition-colors hover:bg-neutral-700 disabled:cursor-not-allowed disabled:opacity-60"
        >
          <ExternalLink className="h-3.5 w-3.5" />
          <span>Ver novedades</span>
        </button>

        {phase !== 'done' && (
          <button
            type="button"
            onClick={() => setDismissed(true)}
            disabled={busy}
            aria-label="Ocultar aviso de actualización"
            className="flex items-center gap-1 rounded-lg px-2 py-1.5 text-xs font-medium text-neutral-400 transition-colors hover:text-neutral-200 disabled:cursor-not-allowed disabled:opacity-60"
          >
            <X className="h-3.5 w-3.5" />
            <span>Ahora no</span>
          </button>
        )}
      </div>
    </div>
  );
}
