import { useEffect, useState } from 'react';
import type { BackendDetectedZip, RustIpcLog } from '../types/touhou.ts';
import { fileNameOf, guessGameFromFilename, isPasswordError } from '../utils/archiveLogic.ts';

type AddLog = (
  command: string,
  payload: Record<string, unknown>,
  response: Record<string, unknown>,
  status?: RustIpcLog['status']
) => string;
type UpdateLog = (id: string, updates: Partial<Pick<RustIpcLog, 'response' | 'status' | 'payload'>>) => void;

export type InstallStep = 'idle' | 'extracting' | 'completed' | 'error';

interface Options {
  isOpen: boolean;
  onClose: () => void;
  onGameInstalled: (gameCode: string) => void;
  onAddLog?: AddLog;
  onUpdateLog?: UpdateLog;
  /** Archivo ya elegido desde «Añadir juegos». */
  initialPath?: string;
}

/** Estado del instalador: archivos de ~/Descargas, selección, contraseña e instalación. */
export function useZipInstaller({ isOpen, onClose, onGameInstalled, onAddLog, onUpdateLog, initialPath }: Options) {
  const [selectedPath, setSelectedPath] = useState(initialPath ?? '');
  const [selectedFileName, setSelectedFileName] = useState(initialPath ? fileNameOf(initialPath) : '');
  const [detectedDownloads, setDetectedDownloads] = useState<BackendDetectedZip[]>([]);
  const [installStep, setInstallStep] = useState<InstallStep>('idle');
  // Suposición por nombre de archivo (solo para el registro); el juego y la
  // carpeta reales llegan en la respuesta del backend (`installed`).
  const [detectedGame, setDetectedGame] = useState(initialPath ? guessGameFromFilename(fileNameOf(initialPath)) : '');
  const [installed, setInstalled] = useState<{ gameName: string; targetDir: string | null } | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [customPassword, setCustomPassword] = useState('');
  const [showPasswordInput, setShowPasswordInput] = useState(false);

  // Al abrir, busca archivos en ~/Descargas y preselecciona el primero.
  useEffect(() => {
    if (!isOpen || !window.danmakuAPI) return;
    window.danmakuAPI
      .scanDownloads()
      .then((all) => {
        // Los paquetes (.tar.zst) van por el flujo de importación.
        const zips = (all ?? []).filter((z) => z.kind !== 'bundle');
        if (zips.length === 0) return;
        setDetectedDownloads(zips);
        if (!selectedPath) {
          setSelectedPath(zips[0].path);
          setSelectedFileName(zips[0].fileName);
          if (zips[0].gameId) setDetectedGame(zips[0].gameId);
        }
      })
      .catch(console.error);
    // Solo al abrir: la selección del usuario no debe relanzar el escaneo.
  }, [isOpen]);

  const handlePickFile = async () => {
    if (!window.danmakuAPI) return;
    try {
      const picked = await window.danmakuAPI.pickZipFile();
      if (!picked) return;
      const name = fileNameOf(picked);
      setSelectedPath(picked);
      setSelectedFileName(name);
      setDetectedGame(guessGameFromFilename(name));
    } catch (e) {
      console.error('Failed to pick zip file:', e);
    }
  };

  const handleStartInstall = async (overridePassword?: string) => {
    if (!selectedPath) {
      await handlePickFile();
      return;
    }
    if (!window.danmakuAPI) {
      setInstallStep('error');
      setErrorMessage('El instalador solo funciona dentro del launcher de escritorio.');
      return;
    }

    setInstallStep('extracting');
    setErrorMessage(null);
    setInstalled(null);

    const pwdToUse = overridePassword !== undefined ? overridePassword : customPassword;
    const fileName = selectedFileName || fileNameOf(selectedPath);
    const logId = onAddLog?.(
      'extract_archive:start',
      {
        archive_path: selectedPath,
        file_name: fileName,
        detected_target: detectedGame || 'desconocido',
        extractor: '7z / Native Rust',
        password_mode: pwdToUse ? 'custom' : 'auto (moriyashrine.org)',
      },
      { status: 'extracting', message: `Descomprimiendo y procesando archivo ${fileName}...` },
      'running'
    );
    const failLog = (error: string) => {
      if (logId) onUpdateLog?.(logId, { status: 'error', response: { error } });
      onAddLog?.('install_game:error', { archive_path: selectedPath }, { error }, 'error');
    };

    try {
      const res = await window.danmakuAPI.installZip(selectedPath, pwdToUse || undefined);
      if (res.success) {
        const gameCode = res.game_id || detectedGame;
        setDetectedGame(gameCode);
        setInstalled({ gameName: res.game_name || res.game_id || 'el juego', targetDir: res.target_dir ?? null });
        setInstallStep('completed');
        if (logId) {
          onUpdateLog?.(logId, {
            status: 'success',
            response: { status: 'extracted', files_extracted: res.files_extracted, game_id: res.game_id, game_name: res.game_name },
          });
        }
        onAddLog?.(
          'install_game:success',
          {
            game_id: res.game_id || gameCode,
            game_name: res.game_name || detectedGame,
            target_dir: res.target_dir ?? null,
            files_extracted: res.files_extracted,
          },
          { status: 'ready_to_play' },
          'success'
        );
        onGameInstalled(gameCode);
      } else {
        setInstallStep('error');
        setErrorMessage(res.error || 'Error al descomprimir el archivo.');
        if (isPasswordError(res.error)) setShowPasswordInput(true);
        failLog(res.error || 'Fallo durante la extracción del archivo');
      }
    } catch (err) {
      setInstallStep('error');
      setErrorMessage(String(err));
      failLog(String(err));
    }
  };

  const resetAndClose = () => {
    setInstallStep('idle');
    setErrorMessage(null);
    onClose();
  };

  return {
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
  };
}
