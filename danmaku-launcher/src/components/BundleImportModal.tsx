import { useEffect, useRef, useState } from 'react';
import {
  X,
  Archive,
  Sparkles,
  CheckCircle2,
  AlertCircle,
  FolderOpen,
  RotateCcw,
  Download,
} from 'lucide-react';
import type { BundleImportResult } from '../types/touhou.ts';

interface BundleImportModalProps {
  isOpen: boolean;
  onClose: () => void;
  onImported: () => void;
  onBusyChange?: (busy: boolean) => void;
}

type ImportStep = 'idle' | 'importing' | 'done' | 'error';

export default function BundleImportModal({
  isOpen,
  onClose,
  onImported,
  onBusyChange,
}: BundleImportModalProps) {
  const [selectedPath, setSelectedPath] = useState<string>('');
  const [selectedFileName, setSelectedFileName] = useState<string>('');
  const [force, setForce] = useState<boolean>(false);
  const [step, setStep] = useState<ImportStep>('idle');
  const [result, setResult] = useState<BundleImportResult | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  // Mantiene el callback actual sin re-ejecutar el efecto de desmontaje y
  // evita notificar dos veces el fin de una importación.
  const onBusyChangeRef = useRef(onBusyChange);
  const busyRef = useRef(false);

  useEffect(() => {
    onBusyChangeRef.current = onBusyChange;
  }, [onBusyChange]);

  useEffect(() => {
    return () => {
      if (busyRef.current) {
        busyRef.current = false;
        onBusyChangeRef.current?.(false);
      }
    };
  }, []);

  const setBusy = (busy: boolean) => {
    if (busyRef.current === busy) return;
    busyRef.current = busy;
    onBusyChangeRef.current?.(busy);
  };

  // Reinicia el estado transitorio cada vez que se abre el modal.
  useEffect(() => {
    if (isOpen) {
      setStep('idle');
      setResult(null);
      setErrorMessage(null);
    }
  }, [isOpen]);

  if (!isOpen) return null;

  const isImporting = step === 'importing';

  const handlePickFile = async () => {
    if (!window.danmakuAPI?.pickBundleFile) return;
    try {
      const picked = await window.danmakuAPI.pickBundleFile();
      if (picked) {
        setSelectedPath(picked);
        setSelectedFileName(picked.split('/').pop() || picked);
        setErrorMessage(null);
      }
    } catch (error) {
      console.error('Failed to pick bundle file:', error);
    }
  };

  const handleStartImport = async () => {
    if (!selectedPath || isImporting) return;

    if (!window.danmakuAPI?.importBundle) {
      setStep('error');
      setErrorMessage('El backend no está disponible para importar bundles.');
      return;
    }

    setBusy(true);
    setStep('importing');
    setResult(null);
    setErrorMessage(null);

    try {
      const res = await window.danmakuAPI.importBundle({
        bundlePath: selectedPath,
        force,
      });

      if (res && res.success) {
        setResult(res);
        setStep('done');
      } else {
        setResult(res ?? null);
        setErrorMessage(res?.error || 'La importación del bundle falló.');
        setStep('error');
      }
    } catch (error) {
      setResult(null);
      setErrorMessage(String(error));
      setStep('error');
    } finally {
      setBusy(false);
    }
  };

  const resetAndClose = () => {
    if (isImporting) return;
    setStep('idle');
    setResult(null);
    setErrorMessage(null);
    onClose();
  };

  const handleViewLibrary = () => {
    onImported();
    resetAndClose();
  };

  const importedIds = (result?.games || []).map((game) => game.id);
  const failedPackages = result?.failed || [];

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4 backdrop-blur-sm">
      <div className="relative w-full max-w-lg rounded-2xl border border-neutral-800 bg-neutral-900 shadow-2xl overflow-hidden">
        {/* Header */}
        <div className="flex items-center justify-between border-b border-neutral-800 px-6 py-4 bg-neutral-950/70">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-rose-600/20 text-rose-400">
              <Archive className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-neutral-100">
                Importar bundle de juegos (.tar.zst)
              </h3>
              <p className="text-[11px] text-neutral-400">
                Instala varias entregas de una sola vez desde un bundle oficial
              </p>
            </div>
          </div>
          <button
            onClick={resetAndClose}
            disabled={isImporting}
            className="rounded-lg p-1.5 text-neutral-400 hover:bg-neutral-800 hover:text-white disabled:opacity-40 disabled:cursor-not-allowed"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Content */}
        <div className="p-6 space-y-5">
          {step === 'idle' && (
            <>
              {/* File selector */}
              <div className="space-y-2">
                <label className="text-xs font-semibold text-neutral-200">
                  Bundle a importar (.tar.zst / .zst):
                </label>
                <div className="flex items-center gap-2">
                  <div className="flex-1 rounded-lg border border-neutral-800 bg-neutral-950 px-3 py-2 text-xs text-neutral-300 truncate font-mono">
                    {selectedFileName || 'Ningún bundle seleccionado'}
                  </div>
                  <button
                    onClick={handlePickFile}
                    className="flex items-center gap-1.5 rounded-lg border border-neutral-700 bg-neutral-800 px-3 py-2 text-xs font-semibold text-neutral-200 hover:bg-neutral-700 hover:text-white transition-colors shrink-0"
                  >
                    <FolderOpen className="h-3.5 w-3.5" />
                    <span>Elegir bundle (.tar.zst)</span>
                  </button>
                </div>
              </div>

              {/* Force / update toggle */}
              <label className="flex items-start gap-3 rounded-xl border border-neutral-800 bg-neutral-950 p-4 cursor-pointer">
                <input
                  type="checkbox"
                  checked={force}
                  onChange={(event) => setForce(event.target.checked)}
                  disabled={isImporting}
                  className="mt-0.5 h-4 w-4 shrink-0 rounded border-neutral-600 bg-neutral-900 accent-rose-600"
                />
                <span className="space-y-1">
                  <span className="block text-xs font-semibold text-neutral-200">
                    Reinstalar/actualizar juegos existentes (conserva partidas)
                  </span>
                  <span className="block text-[11px] text-neutral-400 leading-relaxed">
                    Sin esta opción, los juegos ya instalados se omiten. Con
                    «force» se reemplazan los archivos del juego, pero se
                    conservan las partidas guardadas.
                  </span>
                </span>
              </label>

              {/* Warning */}
              <div className="flex items-start gap-2.5 rounded-xl border border-amber-800/60 bg-amber-950/30 p-3.5">
                <AlertCircle className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
                <p className="text-[11px] text-amber-200/90 leading-relaxed">
                  El bundle puede pesar ~13 GB y tardar varios minutos. No
                  cierres la aplicación durante la importación.
                </p>
              </div>
            </>
          )}

          {step === 'importing' && (
            <div className="py-8 flex flex-col items-center justify-center text-center space-y-3">
              <div className="h-10 w-10 border-2 border-rose-500 border-t-transparent rounded-full animate-spin" />
              <p className="text-sm font-semibold text-neutral-200">
                Importando bundle de juegos...
              </p>
              <p className="text-xs text-rose-300 font-mono break-all max-w-sm">
                {selectedFileName || selectedPath}
              </p>
              <p className="text-[11px] text-neutral-400 max-w-sm leading-relaxed">
                Verificando el SHA-256, extrayendo paquetes e instalando en la
                biblioteca. Esto puede tardar varios minutos.
              </p>
            </div>
          )}

          {step === 'done' && result && (
            <div className="py-4 flex flex-col items-center justify-center text-center space-y-3">
              <div className="flex h-12 w-12 items-center justify-center rounded-full bg-emerald-500/20 text-emerald-400">
                <CheckCircle2 className="h-8 w-8" />
              </div>
              <h4 className="text-base font-bold text-neutral-100">
                ¡Bundle importado con éxito!
              </h4>
              <div className="flex items-center gap-4 text-xs">
                <span className="rounded-lg border border-emerald-800/70 bg-emerald-950/50 px-3 py-1.5 text-emerald-300 font-semibold">
                  Instalados: {result.installed ?? 0}
                </span>
                <span className="rounded-lg border border-neutral-700 bg-neutral-950 px-3 py-1.5 text-neutral-300 font-semibold">
                  Omitidos: {result.skipped ?? 0}
                </span>
              </div>
              {importedIds.length > 0 && (
                <div className="w-full rounded-xl border border-neutral-800 bg-neutral-950 p-3 text-left">
                  <span className="text-[10px] uppercase tracking-wide text-neutral-500">
                    Juegos procesados
                  </span>
                  <p className="mt-1 font-mono text-[11px] text-rose-300 break-all">
                    {importedIds.join(', ')}
                  </p>
                </div>
              )}
            </div>
          )}

          {step === 'error' && (
            <div className="py-4 flex flex-col items-center justify-center text-center space-y-3">
              <div className="flex h-12 w-12 items-center justify-center rounded-full bg-rose-500/20 text-rose-400">
                <AlertCircle className="h-8 w-8" />
              </div>
              <h4 className="text-base font-bold text-neutral-100">
                Error al importar el bundle
              </h4>
              <p className="text-xs text-rose-300 max-w-sm font-mono break-all">
                {errorMessage || 'Ocurrió un error inesperado.'}
              </p>

              {failedPackages.length > 0 && (
                <div className="w-full rounded-xl border border-rose-900/60 bg-neutral-950 p-3 text-left space-y-1.5">
                  <span className="text-[10px] uppercase tracking-wide text-neutral-500">
                    Paquetes con problemas
                  </span>
                  {failedPackages.map((item, index) => (
                    <p
                      key={`${item.id || item.filename || 'failed'}-${index}`}
                      className="text-[11px] text-neutral-300 font-mono break-all"
                    >
                      <strong className="text-rose-300">
                        {item.id || item.filename || 'desconocido'}
                      </strong>
                      {item.reason ? `: ${item.reason}` : ''}
                    </p>
                  ))}
                </div>
              )}

              <p className="text-[11px] text-neutral-400 max-w-sm">
                Archivo seleccionado:{' '}
                <span className="font-mono text-neutral-300 break-all">
                  {selectedFileName || selectedPath || 'ninguno'}
                </span>
              </p>
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="flex items-center justify-end gap-3 border-t border-neutral-800 bg-neutral-950/70 px-6 py-4">
          {step === 'done' ? (
            <button
              onClick={handleViewLibrary}
              className="rounded-lg bg-rose-600 hover:bg-rose-500 text-white px-5 py-2 text-xs font-semibold shadow transition-all cursor-pointer"
            >
              Ver biblioteca
            </button>
          ) : step === 'error' ? (
            <>
              <button
                onClick={resetAndClose}
                className="rounded-lg border border-neutral-700 px-4 py-2 text-xs font-medium text-neutral-300 hover:bg-neutral-800 transition-colors"
              >
                Cerrar
              </button>
              <button
                onClick={() => setStep('idle')}
                className="flex items-center gap-1.5 rounded-lg border border-neutral-700 bg-neutral-800 px-4 py-2 text-xs font-semibold text-neutral-200 hover:bg-neutral-700 transition-colors"
              >
                <FolderOpen className="h-3.5 w-3.5" />
                <span>Cambiar bundle</span>
              </button>
              <button
                onClick={handleStartImport}
                disabled={!selectedPath}
                className="flex items-center gap-1.5 rounded-lg bg-rose-600 hover:bg-rose-500 text-white px-5 py-2 text-xs font-semibold shadow transition-all disabled:opacity-50 disabled:cursor-not-allowed"
              >
                <RotateCcw className="h-3.5 w-3.5" />
                <span>Reintentar</span>
              </button>
            </>
          ) : (
            <>
              <button
                onClick={resetAndClose}
                disabled={isImporting}
                className="rounded-lg border border-neutral-700 px-4 py-2 text-xs font-medium text-neutral-300 hover:bg-neutral-800 transition-colors disabled:opacity-40 disabled:cursor-not-allowed"
              >
                Cancelar
              </button>
              <button
                onClick={handleStartImport}
                disabled={isImporting || !selectedPath}
                className="flex items-center gap-2 rounded-lg bg-rose-600 hover:bg-rose-500 text-white px-5 py-2 text-xs font-semibold shadow transition-all disabled:opacity-50 disabled:cursor-not-allowed"
              >
                {isImporting ? (
                  <>
                    <Download className="h-3.5 w-3.5 animate-pulse" />
                    <span>Importando...</span>
                  </>
                ) : (
                  <>
                    <Sparkles className="h-3.5 w-3.5" />
                    <span>Importar ahora</span>
                  </>
                )}
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
