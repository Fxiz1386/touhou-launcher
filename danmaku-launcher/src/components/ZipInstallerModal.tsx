import { X, Archive, Sparkles, CheckCircle2, ShieldCheck, FolderOpen, AlertCircle, KeyRound, Lock } from 'lucide-react';
import type { RustIpcLog } from '../types/touhou.ts';
import ModalFrame from './ModalFrame.tsx';
import { useZipInstaller } from '../hooks/useZipInstaller.ts';

interface ZipInstallerModalProps {
  isOpen: boolean;
  onClose: () => void;
  onGameInstalled: (gameCode: string) => void;
  onAddLog?: (
    command: string,
    payload: Record<string, unknown>,
    response: Record<string, unknown>,
    status?: 'success' | 'running' | 'error'
  ) => string;
  onUpdateLog?: (
    id: string,
    updates: Partial<Pick<RustIpcLog, 'response' | 'status' | 'payload'>>
  ) => void;
  /** Dentro de «Añadir juegos»: sin marco ni cabecera propios. */
  embedded?: boolean;
  /** Archivo ya elegido (desde «Añadir juegos»). */
  initialPath?: string;
}

export default function ZipInstallerModal({
  isOpen,
  onClose,
  onGameInstalled,
  onAddLog,
  onUpdateLog,
  embedded = false,
  initialPath,
}: ZipInstallerModalProps) {
  const {
    selectedPath,
    setSelectedPath,
    selectedFileName,
    setSelectedFileName,
    detectedDownloads,
    installStep,
    setInstallStep,
    detectedGame,
    setDetectedGame,
    installed,
    errorMessage,
    customPassword,
    setCustomPassword,
    showPasswordInput,
    setShowPasswordInput,
    handlePickFile,
    handleStartInstall,
    resetAndClose,
  } = useZipInstaller({ isOpen, onClose, onGameInstalled, onAddLog, onUpdateLog, initialPath });

  if (!isOpen) return null;

  const body = (
    <>
        {/* Content */}
        <div className="p-6 space-y-5">
          {installStep === 'idle' && (
            <>
              {/* File selector */}
              <div className="space-y-2">
                <label className="text-xs font-semibold text-ink-2">
                  Archivo comprimido a instalar (.ZIP, .7z, .RAR):
                </label>
                
                {detectedDownloads.length > 0 && (
                  <div className="mb-2">
                    <span className="text-xs text-muted mb-1 block">Encontrado en ~/Descargas:</span>
                    <div className="space-y-1">
                      {detectedDownloads.map((d) => (
                        <button
                          key={d.path}
                          onClick={() => {
                            setSelectedPath(d.path);
                            setSelectedFileName(d.fileName);
                            if (d.gameId) setDetectedGame(d.gameId);
                          }}
                          className={`w-full text-left px-3 py-2 rounded-lg border text-xs flex items-center justify-between transition-colors ${
                            selectedPath === d.path
                              ? 'border-rose-500 bg-rose-950/40 text-rose-200'
                              : 'border-line bg-page/60 text-ink-soft hover:border-line-strong'
                          }`}
                        >
                          <span className="font-mono truncate">{d.fileName}</span>
                          <span className="text-xs bg-raised text-muted px-1.5 py-0.5 rounded ml-2 shrink-0">
                            {d.gameId || 'Detectado'}
                          </span>
                        </button>
                      ))}
                    </div>
                  </div>
                )}

                <div className="flex items-center gap-2">
                  <div className="flex-1 rounded-lg border border-line bg-page px-3 py-2 text-xs text-ink-soft truncate font-mono">
                    {selectedFileName || 'Ningún archivo seleccionado'}
                  </div>
                  <button
                    onClick={handlePickFile}
                    className="flex items-center gap-1.5 rounded-lg border border-line-strong bg-raised px-3 py-2 text-xs font-semibold text-ink-2 hover:bg-raised-2 hover:text-ink transition-colors shrink-0"
                  >
                    <FolderOpen className="h-3.5 w-3.5" />
                    <span>Examinar...</span>
                  </button>
                </div>
              </div>

              {/* Optional password input for encrypted archives */}
              <div className="rounded-xl border border-line bg-page/70 p-3.5 space-y-2">
                <button
                  type="button"
                  onClick={() => setShowPasswordInput(!showPasswordInput)}
                  className="flex items-center justify-between w-full text-xs font-semibold text-ink-soft hover:text-ink transition-colors"
                >
                  <div className="flex items-center gap-2">
                    <KeyRound className="h-4 w-4 text-amber-400" />
                    <span>Contraseña de Descompresión</span>
                  </div>
                  <span className="text-xs text-amber-400/90 font-mono bg-amber-950/50 px-2 py-0.5 rounded border border-amber-800/60">
                    {showPasswordInput ? 'Ocultar' : 'moriyashrine.org (Auto)'}
                  </span>
                </button>
                {showPasswordInput && (
                  <div className="pt-2 border-t border-line/80 space-y-2">
                    <div className="flex items-center gap-2">
                      <input
                        type="text"
                        value={customPassword}
                        onChange={(e) => setCustomPassword(e.target.value)}
                        placeholder="moriyashrine.org (o deja vacío para auto)"
                        className="flex-1 rounded-lg border border-line-strong bg-surface px-3 py-1.5 text-xs text-ink placeholder-subtle focus:border-rose-500 focus:outline-none font-mono"
                      />
                      <button
                        type="button"
                        onClick={() => setCustomPassword('moriyashrine.org')}
                        className="rounded-lg border border-line-strong bg-raised hover:bg-raised-2 text-ink-2 px-2.5 py-1.5 text-xs font-semibold transition-colors shrink-0 font-mono"
                      >
                        Moriya
                      </button>
                    </div>
                    <p className="text-xs text-muted leading-relaxed">
                      El instalador prueba automáticamente las contraseñas conocidas de Moriya Shrine (<code className="text-amber-300">moriyashrine.org</code>). Puedes especificar una personalizada si el archivo lo requiere.
                    </p>
                  </div>
                )}
              </div>

              {/* Japanese Shift-JIS fix toggle */}
              <div className="rounded-xl border border-line bg-page p-4 space-y-2">
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2 text-xs font-semibold text-ink-2">
                    <ShieldCheck className="h-4 w-4 text-emerald-400" />
                    <span>Corrección de Codificación Shift-JIS (Anti-Mojibake)</span>
                  </div>
                  <span className="text-xs bg-emerald-950 border border-emerald-800/80 text-emerald-400 px-2 py-0.5 rounded font-medium">
                    Automático
                  </span>
                </div>
                <p className="text-xs text-muted leading-relaxed">
                  Evita que los nombres japoneses de pistas de audio y ejecutables se extraigan con caracteres rotos/corruptos (<code className="text-rose-300">mojibake</code>) en Linux.
                </p>
              </div>

              {/* Destination folder */}
              <div className="rounded-xl border border-line bg-page p-3 text-xs text-ink-soft">
                <span className="text-subtle">Destino de instalación:</span>
                <p className="text-muted mt-0.5">Se detectará al instalar, según el contenido del archivo.</p>
              </div>
            </>
          )}

          {installStep === 'extracting' && (
            <div className="py-8 flex flex-col items-center justify-center text-center space-y-3">
              <div className="h-10 w-10 border-2 border-emerald-500 border-t-transparent rounded-full animate-spin" />
              <p className="text-sm font-semibold text-ink-2">
                Extrayendo y desofuscando Shift-JIS...
              </p>
              <p className="text-xs text-emerald-400 font-mono">
                Extrayendo · Ordenando carpetas · Restaurando partidas guardadas
              </p>
            </div>
          )}

          {installStep === 'completed' && (
            <div className="py-6 flex flex-col items-center justify-center text-center space-y-3">
              <div className="flex h-12 w-12 items-center justify-center rounded-full bg-emerald-500/20 text-emerald-400">
                <CheckCircle2 className="h-8 w-8" />
              </div>
              <h4 className="text-base font-bold text-ink">
                ¡Juego instalado con éxito!
              </h4>
              <p className="text-xs text-ink-soft max-w-sm">
                Se instaló <strong className="text-rose-300">{installed?.gameName ?? detectedGame}</strong>: archivo extraído, carpetas ordenadas, instaladores sobrantes eliminados, partidas de <code className="font-mono">backups/</code> restauradas y compatibilidad aplicada.
              </p>
              {installed?.targetDir && (
                <p className="text-xs font-mono text-muted break-all">{installed.targetDir}</p>
              )}
            </div>
          )}

          {installStep === 'error' && (
            <div className="py-4 flex flex-col items-center justify-center text-center space-y-3">
              <div className="flex h-12 w-12 items-center justify-center rounded-full bg-rose-500/20 text-rose-400">
                <AlertCircle className="h-8 w-8" />
              </div>
              <h4 className="text-base font-bold text-ink">
                Error en la instalación
              </h4>
              <p className="text-xs text-rose-300 max-w-sm font-mono break-all">
                {errorMessage || 'Ocurrió un error inesperado al procesar el archivo.'}
              </p>

              {(errorMessage?.toLowerCase().includes('contraseña') || errorMessage?.toLowerCase().includes('password') || showPasswordInput) && (
                <div className="w-full max-w-md bg-page p-4 rounded-xl border border-line space-y-2 text-left">
                  <div className="flex items-center justify-between text-xs font-semibold text-ink-2">
                    <span className="flex items-center gap-1.5">
                      <Lock className="h-3.5 w-3.5 text-amber-400" />
                      Introduce la contraseña del archivo:
                    </span>
                    <button
                      type="button"
                      onClick={() => setCustomPassword('moriyashrine.org')}
                      className="text-xs text-rose-400 hover:text-rose-300 underline font-mono"
                    >
                      moriyashrine.org
                    </button>
                  </div>
                  <div className="flex items-center gap-2">
                    <input
                      type="text"
                      value={customPassword}
                      onChange={(e) => setCustomPassword(e.target.value)}
                      placeholder="Ej: moriyashrine.org"
                      className="flex-1 rounded-lg border border-line-strong bg-surface px-3 py-2 text-xs text-ink placeholder-subtle focus:border-rose-500 focus:outline-none font-mono"
                    />
                    <button
                      onClick={() => handleStartInstall(customPassword)}
                      className="rounded-lg bg-rose-600 hover:bg-rose-500 text-on-accent px-4 py-2 text-xs font-semibold shadow transition-all shrink-0 cursor-pointer"
                    >
                      Descomprimir
                    </button>
                  </div>
                </div>
              )}
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="flex items-center justify-end gap-3 border-t border-line bg-page/70 px-6 py-4">
          {installStep === 'completed' ? (
            <button
              onClick={resetAndClose}
              className="rounded-lg bg-rose-600 hover:bg-rose-500 text-on-accent px-5 py-2 text-xs font-semibold shadow transition-all"
            >
              Listo, Ver en Biblioteca
            </button>
          ) : installStep === 'error' ? (
            <>
              <button
                onClick={resetAndClose}
                className="rounded-lg border border-line-strong px-4 py-2 text-xs font-medium text-ink-soft hover:bg-raised transition-colors"
              >
                Cerrar
              </button>
              <button
                onClick={() => setInstallStep('idle')}
                className="rounded-lg bg-rose-600 hover:bg-rose-500 text-on-accent px-5 py-2 text-xs font-semibold shadow transition-all"
              >
                Reintentar
              </button>
            </>
          ) : (
            <>
              <button
                onClick={resetAndClose}
                disabled={installStep !== 'idle'}
                className="rounded-lg border border-line-strong px-4 py-2 text-xs font-medium text-ink-soft hover:bg-raised transition-colors"
              >
                Cancelar
              </button>
              <button
                onClick={() => handleStartInstall()}
                disabled={installStep !== 'idle' || !selectedPath}
                className="flex items-center gap-2 rounded-lg bg-rose-600 hover:bg-rose-500 text-on-accent px-5 py-2 text-xs font-semibold shadow transition-all disabled:opacity-50 cursor-pointer"
              >
                <Sparkles className="h-3.5 w-3.5" />
                <span>Instalar Ahora</span>
              </button>
            </>
          )}
        </div>
    </>
  );
  if (embedded) return body;

  return (
    <ModalFrame label="Instalador de archivos">
      <div className="relative w-full max-w-lg rounded-2xl border border-line bg-surface shadow-2xl overflow-hidden">
        {/* Header */}
        <div className="flex items-center justify-between border-b border-line px-6 py-4 bg-page/70">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-rose-600/20 text-rose-400">
              <Archive className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-ink">
                Instalador de Archivos (.ZIP / .7z / .RAR)
              </h3>
              <p className="text-xs text-muted">
                Detección inteligente de juegos y desofuscación Shift-JIS en Linux
              </p>
            </div>
          </div>
          <button
            onClick={resetAndClose}
            className="rounded-lg p-1.5 text-muted hover:bg-raised hover:text-ink"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {body}
      </div>
    </ModalFrame>
  );
}
