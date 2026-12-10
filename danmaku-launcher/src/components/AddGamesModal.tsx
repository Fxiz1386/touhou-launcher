import { useEffect, useState } from 'react';
import { ExternalLink, FolderOpen, Package, PackagePlus, X } from 'lucide-react';
import ModalFrame from './ModalFrame.tsx';
import ZipInstallerModal from './ZipInstallerModal.tsx';
import BundleImportModal from './BundleImportModal.tsx';
import type { RustIpcLog } from '../types/touhou.ts';
import { archiveKind } from '../utils/archiveLogic.ts';

const MORIYA_URL = 'https://moriyashrine.org/resources/categories/games.5/';

type Mode = 'archive' | 'bundle';

interface Props {
  isOpen: boolean;
  onClose: () => void;
  onGameInstalled: (gameCode: string) => void;
  onImported: () => void;
  onBusyChange: (busy: boolean) => void;
  onAddLog?: (
    command: string,
    payload: Record<string, unknown>,
    response: Record<string, unknown>,
    status?: RustIpcLog['status']
  ) => string;
  onUpdateLog?: (id: string, updates: Partial<Pick<RustIpcLog, 'response' | 'status' | 'payload'>>) => void;
}

/**
 * Un solo punto de entrada para añadir juegos: un archivo suelto (.zip/.7z/
 * .rar, un juego) o un paquete (.tar.zst, varias entregas). El flujo de cada
 * uno es el de siempre (ZipInstaller / BundleImport, integrados).
 */
export default function AddGamesModal({ isOpen, onClose, onGameInstalled, onImported, onBusyChange, onAddLog, onUpdateLog }: Props) {
  const [mode, setMode] = useState<Mode>('archive');
  const [counts, setCounts] = useState<{ archive: number; bundle: number }>({ archive: 0, bundle: 0 });
  // Archivo elegido con «Elegir archivo…»; la clave remonta el panel con él.
  const [picked, setPicked] = useState<{ path: string; key: number } | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!isOpen) return;
    setPicked(null);
    window.danmakuAPI
      ?.scanDownloads()
      .then((found) => {
        const archive = found.filter((f) => f.kind !== 'bundle').length;
        const bundle = found.filter((f) => f.kind === 'bundle').length;
        setCounts({ archive, bundle });
        // Si en Descargas solo hay paquetes, se empieza por ese flujo.
        setMode(archive === 0 && bundle > 0 ? 'bundle' : 'archive');
      })
      .catch(() => {});
  }, [isOpen]);

  if (!isOpen) return null;

  const reportBusy = (b: boolean) => {
    setBusy(b);
    onBusyChange(b);
  };

  const pickFile = async () => {
    const path = await window.danmakuAPI?.pickGameArchive?.();
    if (!path) return;
    const kind = archiveKind(path) ?? 'archive';
    setMode(kind);
    setPicked({ path, key: Date.now() });
  };

  const tab = (id: Mode, label: string, Icon: typeof Package) => (
    <button
      role="tab"
      aria-selected={mode === id}
      disabled={busy}
      onClick={() => {
        setMode(id);
        setPicked(null);
      }}
      className={`flex flex-1 items-center justify-center gap-2 rounded-lg px-3 py-2 text-xs font-semibold transition-colors disabled:opacity-50 ${
        mode === id ? 'bg-rose-600 text-on-accent shadow' : 'text-ink-soft hover:bg-raised'
      }`}
    >
      <Icon className="h-3.5 w-3.5" />
      {label}
      {counts[id] > 0 && (
        <span className={`rounded-full px-1.5 text-xs ${mode === id ? 'bg-black/20' : 'bg-raised-2 text-ink-2'}`} title="Encontrados en Descargas">
          {counts[id]}
        </span>
      )}
    </button>
  );

  const pickedFor = (m: Mode) => (picked && archiveKind(picked.path) === m ? picked : null);

  return (
    <ModalFrame label="Añadir juegos">
      <div className="relative flex max-h-[90vh] w-full max-w-lg flex-col overflow-hidden rounded-2xl border border-line bg-surface shadow-2xl">
        <div className="space-y-3 border-b border-line bg-page/70 px-6 py-4">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2.5">
              <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-rose-600/20 text-rose-400">
                <PackagePlus className="h-4 w-4" />
              </div>
              <div>
                <h3 className="text-sm font-bold text-ink">Añadir juegos</h3>
                <p className="text-xs text-muted">Desde un archivo descargado; no se borra el original</p>
              </div>
            </div>
            <button
              onClick={onClose}
              disabled={busy}
              aria-label="Cerrar"
              className="rounded-lg p-1.5 text-muted hover:bg-raised hover:text-ink disabled:cursor-not-allowed disabled:opacity-40"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <button
              onClick={pickFile}
              disabled={busy}
              className="flex items-center gap-1.5 rounded-lg border border-line-strong bg-raised px-3 py-1.5 text-xs font-medium text-ink-2 hover:bg-raised-2 disabled:opacity-50"
            >
              <FolderOpen className="h-3.5 w-3.5" /> Elegir archivo…
            </button>
            <button
              onClick={() => window.danmakuAPI?.openExternal?.(MORIYA_URL) ?? window.open(MORIYA_URL, '_blank')}
              className="flex items-center gap-1.5 rounded-lg px-2 py-1.5 text-xs text-muted hover:text-ink-2"
            >
              <ExternalLink className="h-3.5 w-3.5" /> ¿Dónde consigo los juegos?
            </button>
          </div>
          <div role="tablist" aria-label="Tipo de archivo" className="flex gap-1 rounded-xl border border-line bg-surface p-1">
            {tab('archive', 'Un juego (.zip, .7z, .rar)', Package)}
            {tab('bundle', 'Paquete de varios (.tar.zst)', PackagePlus)}
          </div>
        </div>

        <div className="flex-1 overflow-y-auto">
          {mode === 'archive' ? (
            <ZipInstallerModal
              key={pickedFor('archive')?.key ?? 'archive'}
              embedded
              initialPath={pickedFor('archive')?.path}
              isOpen
              onClose={onClose}
              onGameInstalled={onGameInstalled}
              onAddLog={onAddLog}
              onUpdateLog={onUpdateLog}
            />
          ) : (
            <BundleImportModal
              key={pickedFor('bundle')?.key ?? 'bundle'}
              embedded
              initialPath={pickedFor('bundle')?.path}
              isOpen
              onClose={onClose}
              onImported={onImported}
              onBusyChange={reportBusy}
            />
          )}
        </div>
      </div>
    </ModalFrame>
  );
}
