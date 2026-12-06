/**
 * @license
 * SPDX-License-Identifier: Apache-2.0
 */

import { useState, useEffect, useMemo, useCallback, useRef } from 'react';
import { Download, ExternalLink } from 'lucide-react';
import Navbar from './components/Navbar.tsx';
import UpdateBanner from './components/UpdateBanner.tsx';
import LaunchErrorBanner from './components/LaunchErrorBanner.tsx';
import DanmakuCanvas, { DANMAKU_MODE_ORDER, type DanmakuMode } from './components/DanmakuCanvas.tsx';
import LibraryToolbar from './components/LibraryToolbar.tsx';
import GameGridView from './components/GameGridView.tsx';
import GameListView from './components/GameListView.tsx';
import GameDetailView from './components/GameDetailView.tsx';
import ZipInstallerModal from './components/ZipInstallerModal.tsx';
import BundleImportModal from './components/BundleImportModal.tsx';
import UninstallModal from './components/UninstallModal.tsx';
import RustBridgeModal from './components/RustBridgeModal.tsx';
import GamepadHelpModal from './components/GamepadHelpModal.tsx';
import ThemeSelectorModal from './components/ThemeSelectorModal.tsx';
import SystemDoctorModal from './components/SystemDoctorModal.tsx';
import { useGamepad } from './hooks/useGamepad.ts';
import { appendLauncherEntries } from './utils/logConsole.ts';
import { INITIAL_TOUHOU_GAMES } from './data/touhouDatabase.ts';
import type { TouhouGame, TouhouEra, GameDifficulty, RustIpcLog, LauncherLogEntry, LaunchFailure } from './types/touhou.ts';
import {
  filterGames,
  sortGames,
  type SortMode,
  resolveLaunchOptions,
  mergeBackendStatus,
  resolveQuickLaunchGame,
} from './utils/launcherLogic.ts';
import {
  type ThemeMode,
  type EffectiveTheme,
  resolveEffectiveTheme,
  parseStoredThemeMode,
  THEME_STORAGE_KEY,
} from './utils/themeLogic.ts';

export default function App() {
  // Navigation & View states
  const [viewMode, setViewMode] = useState<'grid' | 'list'>('grid');
  const [selectedGameId, setSelectedGameId] = useState<string>('th06');

  // Filters & Sorting
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedEra, setSelectedEra] = useState<TouhouEra>('all');
  const [sortMode, setSortMode] = useState<SortMode>('number');
  const [onlyInstalled, setOnlyInstalled] = useState(false);
  const [onlyFavorites, setOnlyFavorites] = useState(false);

  // Games Database
  const [games, setGames] = useState<TouhouGame[]>(() => {
    const saved = localStorage.getItem('danmaku_launcher_games');
    if (saved) {
      try {
        const parsed: TouhouGame[] = JSON.parse(saved);
        if (Array.isArray(parsed) && parsed.length > 0) {
          const existingMap = new Map(parsed.map((g) => [g.id, g]));
          return INITIAL_TOUHOU_GAMES.map((initialGame) => {
            const savedGame = existingMap.get(initialGame.id);
            if (savedGame) {
              return {
                ...initialGame,
                installed: savedGame.installed,
                executablePath: savedGame.executablePath,
                lastPlayed: savedGame.lastPlayed,
                playTimeMinutes: savedGame.playTimeMinutes,
                highScore: savedGame.highScore,
                isFavorite: savedGame.isFavorite,
                config: { ...initialGame.config, ...savedGame.config },
              };
            }
            return initialGame;
          });
        }
      } catch (e) {
        return INITIAL_TOUHOU_GAMES;
      }
    }
    return INITIAL_TOUHOU_GAMES;
  });

  // Save to localStorage
  useEffect(() => {
    localStorage.setItem('danmaku_launcher_games', JSON.stringify(games));
  }, [games]);

  // Process execution state
  const [runningGameId, setRunningGameId] = useState<string | null>(null);
  const [runningSeconds, setRunningSeconds] = useState(0);
  const [launchFailure, setLaunchFailure] = useState<LaunchFailure | null>(null);

  // Danmaku ambient canvas mode
  const [danmakuMode, setDanmakuMode] = useState<DanmakuMode>(() => {
    try {
      const saved = localStorage.getItem('danmaku_background_mode') as DanmakuMode | null;
      return saved && DANMAKU_MODE_ORDER.includes(saved) ? saved : 'sakura';
    } catch {
      return 'sakura';
    }
  });
  useEffect(() => {
    try {
      localStorage.setItem('danmaku_background_mode', danmakuMode);
    } catch {
      // Sin almacenamiento: el modo vale solo para esta sesión.
    }
  }, [danmakuMode]);

  // Modals state
  const [isZipInstallerOpen, setIsZipInstallerOpen] = useState(false);
  const [isBundleImportOpen, setIsBundleImportOpen] = useState(false);
  const [bundleImportBusy, setBundleImportBusy] = useState(false);
  const [isRustBridgeOpen, setIsRustBridgeOpen] = useState(false);
  const [isGamepadHelpOpen, setIsGamepadHelpOpen] = useState(false);
  const [isThemeSelectorOpen, setIsThemeSelectorOpen] = useState(false);

  // Primera ejecución (AppImage sin marca o TOUHOU_FIRST_RUN=1): el doctor se
  // abre solo y, al cerrarlo, se escribe la marca para no repetirlo.
  const [isFirstRun, setIsFirstRun] = useState(() => window.danmakuAPI?.isFirstRun ?? false);
  const firstRunHandledRef = useRef(false);
  const [isSystemDoctorOpen, setIsSystemDoctorOpen] = useState(
    () => window.danmakuAPI?.isFirstRun ?? false
  );
  const [gameToUninstall, setGameToUninstall] = useState<TouhouGame | null>(null);

  // El arranque detectó componentes obligatorios ausentes: abrir el Diagnóstico.
  useEffect(() => {
    const unsubscribe = window.danmakuAPI?.onOpenSystemDoctor?.(() => setIsSystemDoctorOpen(true));
    return () => unsubscribe?.();
  }, []);

  const handleCloseSystemDoctor = useCallback(() => {
    setIsSystemDoctorOpen(false);
    if (!isFirstRun || firstRunHandledRef.current) return;
    firstRunHandledRef.current = true;
    window.danmakuAPI?.completeFirstRun?.().catch((err) => {
      console.warn('No se pudo registrar el fin de la primera ejecución:', err);
    });
    setIsFirstRun(false);
  }, [isFirstRun]);

  // Tema: Oscuro por defecto o Claro, elegido a mano (migra 'auto'/'zun_pastel').
  const [themeMode, setThemeMode] = useState<ThemeMode>(() => {
    try {
      return parseStoredThemeMode(localStorage.getItem(THEME_STORAGE_KEY));
    } catch {
      return parseStoredThemeMode(null);
    }
  });
  const effectiveTheme: EffectiveTheme = resolveEffectiveTheme(themeMode);

  // Sincroniza la clase del <html> y guarda la preferencia.
  useEffect(() => {
    try {
      localStorage.setItem(THEME_STORAGE_KEY, themeMode);
    } catch {
      // Sin almacenamiento: el tema vale solo para esta sesión.
    }
    document.documentElement.setAttribute('data-theme', effectiveTheme);
    document.documentElement.classList.toggle('dark', effectiveTheme === 'dark');
  }, [themeMode, effectiveTheme]);

  // IPC communication log
  // Registro de llamadas reales al backend (antes empezaba con una entrada inventada).
  const [ipcLogs, setIpcLogs] = useState<RustIpcLog[]>([]);

  const addIpcLog = useCallback(
    (
      command: string,
      payload: Record<string, unknown>,
      response: Record<string, unknown>,
      status: 'success' | 'running' | 'error' = 'success'
    ) => {
      const id = `log_${Date.now()}_${Math.random().toString(36).substring(2, 6)}`;
      setIpcLogs((prev) => [
        {
          id,
          timestamp: new Date().toLocaleTimeString(),
          createdAt: Date.now(),
          command,
          payload,
          response,
          status,
        },
        ...prev.slice(0, 99),
      ]);
      return id;
    },
    []
  );

  // Registro propio del launcher (proceso principal): historial + entradas en vivo.
  const [launcherLog, setLauncherLog] = useState<LauncherLogEntry[]>([]);
  const [launcherLogPath, setLauncherLogPath] = useState<string | null>(null);
  const [homeDir, setHomeDir] = useState<string | null>(null);
  useEffect(() => {
    const api = window.danmakuAPI;
    if (!api?.onLauncherLog) return;
    const unsubscribe = api.onLauncherLog((entry) =>
      setLauncherLog((prev) => appendLauncherEntries(prev, [entry]))
    );
    api.getLauncherLog?.()
      .then(({ entries, filePath, home }) => {
        setLauncherLog((prev) => appendLauncherEntries(entries, prev));
        setLauncherLogPath(filePath);
        setHomeDir(home ?? null);
      })
      .catch(() => {});
    return unsubscribe;
  }, []);

  const updateIpcLog = useCallback(
    (
      id: string,
      updates: Partial<Pick<RustIpcLog, 'response' | 'status' | 'payload'>>
    ) => {
      setIpcLogs((prev) =>
        prev.map((l) => (l.id === id ? { ...l, ...updates } : l))
      );
    },
    []
  );

  // Sync real game statuses from Rust backend. `mergeBackendStatus` guarantees
  // that the backend's `installed` flag wins over the localStorage cache.
  const refreshGamesStatus = useCallback(async () => {
    if (!window.danmakuAPI) return;
    try {
      const backendGames = await window.danmakuAPI.getGamesStatus();
      console.log('DanmakuLauncher: Loaded games from Rust backend:', backendGames.length);
      if (Array.isArray(backendGames) && backendGames.length > 0) {
        setGames((prev) => mergeBackendStatus(prev, backendGames));
      }
    } catch (e) {
      console.warn('Backend games status failed:', e);
    }
  }, []);

  // Initial load: refresh real games from the Rust backend.
  useEffect(() => {
    refreshGamesStatus();
  }, [refreshGamesStatus]);

  // Running game timer
  useEffect(() => {
    let interval: number;
    if (runningGameId) {
      interval = window.setInterval(() => {
        setRunningSeconds((s) => s + 1);
      }, 1000);
    } else {
      setRunningSeconds(0);
    }
    return () => clearInterval(interval);
  }, [runningGameId]);

  // Filtered & Sorted Games list
  const filteredGames = useMemo(() => {
    const filtered = filterGames(games, searchQuery, selectedEra, onlyFavorites, onlyInstalled);
    return sortGames(filtered, sortMode);
  }, [games, searchQuery, selectedEra, onlyFavorites, onlyInstalled, sortMode]);

  // Selected Game object
  const selectedGame = useMemo(() => {
    return games.find((g) => g.id === selectedGameId) || games[0];
  }, [games, selectedGameId]);

  // Installed count
  const installedCount = useMemo(() => {
    return games.filter((g) => g.installed).length;
  }, [games]);

  // Gamepad navigation support
  const handleGamepadNavigateNext = useCallback(() => {
    const currentIndex = filteredGames.findIndex((g) => g.id === selectedGameId);
    if (currentIndex < filteredGames.length - 1) {
      setSelectedGameId(filteredGames[currentIndex + 1].id);
    }
  }, [filteredGames, selectedGameId]);

  const handleGamepadNavigatePrev = useCallback(() => {
    const currentIndex = filteredGames.findIndex((g) => g.id === selectedGameId);
    if (currentIndex > 0) {
      setSelectedGameId(filteredGames[currentIndex - 1].id);
    }
  }, [filteredGames, selectedGameId]);

  // Con cualquier modal abierto, flechas/mando no mueven la biblioteca de detrás.
  const anyModalOpen =
    isZipInstallerOpen ||
    isBundleImportOpen ||
    isRustBridgeOpen ||
    isGamepadHelpOpen ||
    isThemeSelectorOpen ||
    isSystemDoctorOpen ||
    gameToUninstall !== null;

  const { gamepadConnected, gamepadName } = useGamepad({
    // Durante la partida el mando es del juego: el launcher no lo escucha.
    enabled: runningGameId === null,
    onNavigateNext: () => {
      if (!anyModalOpen) handleGamepadNavigateNext();
    },
    onNavigatePrev: () => {
      if (!anyModalOpen) handleGamepadNavigatePrev();
    },
    onSelect: () => {
      if (!anyModalOpen && selectedGame && selectedGame.installed && !runningGameId) {
        handleLaunchGame(selectedGame, selectedGame.characters[0]?.id || 'reimu', 'Normal');
      }
    },
    onBack: () => {
      setIsZipInstallerOpen(false);
      if (!bundleImportBusy) setIsBundleImportOpen(false);
      setIsRustBridgeOpen(false);
      setIsGamepadHelpOpen(false);
      setIsThemeSelectorOpen(false);
      handleCloseSystemDoctor();
      setGameToUninstall(null);
    },
  });

  // Navegación por teclado: flechas para moverse por la biblioteca, Escape cierra modales.
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (['input', 'textarea', 'select'].includes((e.target as HTMLElement)?.tagName?.toLowerCase())) {
        return;
      }

      // Con un modal abierto las flechas no deben mover la selección de detrás.
      if (anyModalOpen && e.key !== 'Escape') return;

      if (e.key === 'ArrowRight' || e.key === 'ArrowDown') {
        e.preventDefault();
        handleGamepadNavigateNext();
      } else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') {
        e.preventDefault();
        handleGamepadNavigatePrev();
      } else if (e.key === 'Escape') {
        setIsZipInstallerOpen(false);
        if (!bundleImportBusy) setIsBundleImportOpen(false);
        setIsRustBridgeOpen(false);
        setIsGamepadHelpOpen(false);
        setIsThemeSelectorOpen(false);
        handleCloseSystemDoctor();
        setGameToUninstall(null);
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [handleGamepadNavigateNext, handleGamepadNavigatePrev, handleCloseSystemDoctor, bundleImportBusy, anyModalOpen]);

  // Action: Launch game (Real Wine + Gamescope + THCrap Execution)
  const handleLaunchGame = async (game: TouhouGame, characterId: string, difficulty: GameDifficulty) => {
    if (!game.installed) {
      setSelectedGameId(game.id);
      setIsZipInstallerOpen(true);
      return;
    }

    // Un solo juego a la vez: el temporizador y «Detener» siguen a uno.
    // Sin backend (p. ej. `npm run dev` en navegador) no se simula nada.
    if (runningGameId || !window.danmakuAPI) return;

    setLaunchFailure(null);
    setRunningGameId(game.id);
    setRunningSeconds(0);

    const { displayMode, language } = resolveLaunchOptions(game.config);

    // Una sola entrada por partida: «en curso» y se completa al cerrar el juego.
    const logId = addIpcLog('launch_game', { gameId: game.id, displayMode, language }, {}, 'running');
    try {
      const res = await window.danmakuAPI.launchGame({
        gameId: game.id,
        displayMode,
        language,
        // Nombre e icono de la ventana del juego en el dock.
        title: `${game.code} · ${game.titleEnglish}`,
        coverKey: game.code.replace('.', '_'),
      });
      updateIpcLog(logId, { response: { ...res }, status: res.success ? 'success' : 'error' });
      if (!res.success) {
        setLaunchFailure({
          gameTitle: `${game.code} ${game.titleRomaji}`,
          error: res.error ?? 'El juego no pudo iniciarse.',
          logPath: res.logPath ?? null,
          logTail: res.logTail ?? '',
        });
      }
    } catch (err) {
      updateIpcLog(logId, { response: { error: String(err) }, status: 'error' });
      setLaunchFailure({ gameTitle: `${game.code} ${game.titleRomaji}`, error: String(err), logPath: null, logTail: '' });
    } finally {
      // Al terminar el proceso: liberar el estado y refrescar tiempo/récord.
      setRunningGameId(null);
      await refreshGamesStatus();
    }
  };

  // Action: Stop game (Reaper)
  const handleStopGame = async (gameId: string) => {
    if (window.danmakuAPI?.stopGame) {
      try {
        const res = await window.danmakuAPI.stopGame(gameId);
        addIpcLog('stop_game', { gameId }, { ...res });
      } catch (e) {
        addIpcLog('stop_game', { gameId }, { error: String(e) }, 'error');
      }
    }
    setRunningGameId(null);
    await refreshGamesStatus();
  };

  // Action: Toggle favorite
  const handleToggleFavorite = (gameId: string) => {
    setGames((prev) =>
      prev.map((g) => (g.id === gameId ? { ...g, isFavorite: !g.isFavorite } : g))
    );
  };

  // Action: Update game config (Real binary .cfg sync)
  const handleUpdateConfig = async (
    gameId: string,
    newConfig: Partial<TouhouGame['config']>
  ): Promise<boolean> => {
    const targetGame = games.find((g) => g.id === gameId);
    if (!targetGame) return false;
    const updatedConfig = { ...targetGame.config, ...newConfig };

    setGames((prev) =>
      prev.map((g) => (g.id === gameId ? { ...g, config: updatedConfig } : g))
    );

    if (window.danmakuAPI) {
      const displayMode = updatedConfig.displayMode || (updatedConfig.fullscreen ? 'fullscreen_fsr' : updatedConfig.resolution);
      const language = updatedConfig.thcrapLanguage === 'es_ES' ? 'es' : updatedConfig.thcrapLanguage === 'ja_JP' ? 'ja' : 'en';
      try {
        const res = await window.danmakuAPI.saveConfig({
          gameId,
          color32: updatedConfig.color32 ?? true,
          fps60: updatedConfig.fps60Lock,
          bgm: updatedConfig.bgmVolume,
          se: updatedConfig.seVolume,
          pad: updatedConfig.padDeadzone ?? 600,
          displayMode,
          language,
        });
        addIpcLog(
          'write_binary_cfg',
          { gameId, config: updatedConfig },
          { ...res },
          res?.success === false ? 'error' : 'success'
        );
        return res?.success !== false;
      } catch (err) {
        addIpcLog('write_binary_cfg', { gameId }, { error: String(err) }, 'error');
        return false;
      }
    }
    // Sin backend no hay nada que confirme el guardado.
    return false;
  };

  // Action: Install game from ZIP / Downloads
  const handleInstallGame = async (_gameCode: string) => {
    await refreshGamesStatus();
  };

  // Action: Uninstall game (Real removal + preserve saves)
  const handleConfirmUninstall = async (gameId: string, keepSaves: boolean) => {
    if (window.danmakuAPI) {
      try {
        const res = await window.danmakuAPI.uninstallGame({ gameId, keepSaves });
        addIpcLog('uninstall_game', { gameId, keepSaves }, { ...res }, res.success ? 'success' : 'error');
        if (!res.success) {
          const target = games.find((g) => g.id === gameId);
          setLaunchFailure({
            gameTitle: target ? `${target.code} ${target.titleRomaji}` : gameId,
            heading: 'no se pudo desinstalar',
            error: res.error ?? 'El backend no confirmó la desinstalación.',
            logPath: null,
            logTail: '',
          });
        }
        await refreshGamesStatus();
      } catch (err) {
        addIpcLog('uninstall_game', { gameId }, { error: String(err) }, 'error');
      }
    }
    setGameToUninstall(null);
  };

  // Action: Open local directory in file manager
  const handleOpenDirectory = async (gameId: string) => {
    if (!window.danmakuAPI) return;
    let res: { success: boolean; error?: string; path?: string };
    try {
      res = await window.danmakuAPI.openFolder(gameId);
    } catch (err) {
      res = { success: false, error: String(err) };
    }
    addIpcLog('open_directory', { gameId }, { ...res }, res.success ? 'success' : 'error');
    if (!res.success) {
      const target = games.find((g) => g.id === gameId);
      setLaunchFailure({
        gameTitle: target ? `${target.code} ${target.titleRomaji}` : gameId,
        heading: 'no se pudo abrir la carpeta',
        error: res.error ?? 'No se pudo abrir la carpeta del juego.',
        logPath: null,
        logTail: '',
      });
    }
  };

  // Cycle danmaku mode
  const handleCycleDanmaku = () => {
    const nextIdx = (DANMAKU_MODE_ORDER.indexOf(danmakuMode) + 1) % DANMAKU_MODE_ORDER.length;
    setDanmakuMode(DANMAKU_MODE_ORDER[nextIdx]);
  };

  // Quick launch helper: sigue al juego seleccionado, nunca al último jugado.
  const quickLaunch = useMemo(
    () => resolveQuickLaunchGame(games, selectedGameId),
    [games, selectedGameId]
  );

  return (
    <div className={`relative min-h-screen w-full bg-neutral-950 text-neutral-100 flex flex-col font-sans selection:bg-rose-600 selection:text-white theme-${effectiveTheme} lg:h-screen lg:overflow-hidden`}>
      {/* Danmaku Ambient Background Canvas */}
      <DanmakuCanvas mode={danmakuMode} theme={effectiveTheme} paused={runningGameId !== null} />

      {/* Top Navigation Bar */}
      <Navbar
        onOpenRustBridge={() => setIsRustBridgeOpen(true)}
        onOpenZipInstaller={() => setIsZipInstallerOpen(true)}
        onOpenBundleImport={() => setIsBundleImportOpen(true)}
        onOpenGamepadHelp={() => setIsGamepadHelpOpen(true)}
        gamepadConnected={gamepadConnected}
        danmakuMode={danmakuMode}
        onToggleDanmaku={handleCycleDanmaku}
        onQuickLaunch={() => {
          if (quickLaunch.game && quickLaunch.canLaunch) {
            handleLaunchGame(quickLaunch.game, quickLaunch.game.characters[0]?.id || 'reimu', 'Normal');
          }
        }}
        quickLaunchGameName={quickLaunch.game?.code ?? null}
        quickLaunchEnabled={quickLaunch.canLaunch}
        themeMode={themeMode}
        effectiveTheme={effectiveTheme}
        onOpenThemeSelector={() => setIsThemeSelectorOpen(true)}
        onOpenSystemDoctor={() => setIsSystemDoctorOpen(true)}
      />

      <UpdateBanner />

      {launchFailure && (
        <LaunchErrorBanner
          failure={launchFailure}
          onDismiss={() => setLaunchFailure(null)}
          onOpenSystemDoctor={() => {
            setLaunchFailure(null);
            setIsSystemDoctorOpen(true);
          }}
        />
      )}

      {/* Onboarding Moriya Shrine Banner if no games installed */}
      {installedCount === 0 && (
        <div className="welcome-banner mx-6 mb-4 flex flex-col md:flex-row items-center justify-between gap-4 rounded-xl border border-rose-500/30 bg-gradient-to-r from-rose-950/60 via-neutral-900 to-neutral-900 p-4 shadow-lg backdrop-blur-md">
          <div className="flex items-center gap-3.5">
            <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-rose-600/20 text-rose-400">
              <Download className="h-5 w-5" />
            </div>
            <div>
              <p className="text-sm font-bold text-neutral-100">
                ¡Bienvenido a Touhou Project Launcher!
              </p>
              <p className="text-xs text-neutral-300">
                Aún no tienes ningún juego instalado. Puedes descargar tus entregas favoritas de forma segura y completa desde <strong>Moriya Shrine</strong> (.zip o .7z). Al guardarlo en <code className="text-rose-300 font-mono">~/Descargas</code>, el launcher lo detectará automáticamente.
              </p>
            </div>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <button
              onClick={() => {
                if (window.danmakuAPI?.openExternal) {
                  window.danmakuAPI.openExternal('https://moriyashrine.org/resources/categories/games.5/');
                } else {
                  window.open('https://moriyashrine.org/resources/categories/games.5/', '_blank');
                }
              }}
              className="flex items-center gap-2 rounded-lg bg-rose-600 hover:bg-rose-500 text-white px-4 py-2 text-xs font-semibold shadow transition-all cursor-pointer"
            >
              <ExternalLink className="h-3.5 w-3.5" />
              <span>Explorar Moriya Shrine</span>
            </button>
            <button
              onClick={() => setIsZipInstallerOpen(true)}
              className="flex items-center gap-1.5 rounded-lg border border-neutral-700 bg-neutral-800 hover:bg-neutral-700 text-neutral-200 px-3 py-2 text-xs font-semibold transition-colors cursor-pointer"
            >
              <span>Instalar Archivo Local</span>
            </button>
            <button
              onClick={() => setIsBundleImportOpen(true)}
              className="flex items-center gap-1.5 rounded-lg border border-neutral-700 bg-neutral-800 hover:bg-neutral-700 text-neutral-200 px-3 py-2 text-xs font-semibold transition-colors cursor-pointer"
            >
              <span>Importar juegos</span>
            </button>
          </div>
        </div>
      )}

      {/* Main Workspace: Split View with Library and Detail Panel */}
      <main className="relative z-10 flex-1 flex flex-col lg:flex-row overflow-hidden lg:min-h-0">
        {/* Left / Top Library Section */}
        <section
          aria-label="Catálogo de juegos Touhou"
          className="flex-1 flex flex-col border-r border-neutral-800/80 min-w-0 overflow-hidden lg:min-h-0"
        >
          {/* Library Toolbar */}
          <LibraryToolbar
            searchQuery={searchQuery}
            onSearchChange={setSearchQuery}
            selectedEra={selectedEra}
            onSelectEra={setSelectedEra}
            sortMode={sortMode}
            onSortModeChange={setSortMode}
            onlyInstalled={onlyInstalled}
            onToggleOnlyInstalled={() => setOnlyInstalled((v) => !v)}
            onlyFavorites={onlyFavorites}
            onToggleOnlyFavorites={() => setOnlyFavorites((v) => !v)}
            viewMode={viewMode}
            onViewModeChange={setViewMode}
            totalGamesCount={filteredGames.length}
            installedCount={installedCount}
          />

          {/* Library Content: Grid vs List */}
          <div className="flex-1 overflow-y-auto">
            {viewMode === 'grid' ? (
              <GameGridView
                games={filteredGames}
                selectedGameId={selectedGameId}
                onSelectGame={(g) => setSelectedGameId(g.id)}
                onLaunchGame={(g) =>
                  handleLaunchGame(g, g.characters[0]?.id || 'reimu', 'Normal')
                }
                onToggleFavorite={handleToggleFavorite}
                onInstallPrompt={(g) => {
                  setSelectedGameId(g.id);
                  setIsZipInstallerOpen(true);
                }}
                runningGameId={runningGameId}
              />
            ) : (
              <GameListView
                games={filteredGames}
                selectedGameId={selectedGameId}
                onSelectGame={(g) => setSelectedGameId(g.id)}
                onLaunchGame={(g) =>
                  handleLaunchGame(g, g.characters[0]?.id || 'reimu', 'Normal')
                }
                onToggleFavorite={handleToggleFavorite}
                onInstallPrompt={(g) => {
                  setSelectedGameId(g.id);
                  setIsZipInstallerOpen(true);
                }}
                runningGameId={runningGameId}
              />
            )}
          </div>
        </section>

        {/* Right Detail Panel: 5 Organized Tabs */}
        {selectedGame && (
          <aside
            aria-label="Panel de configuración y ejecución del juego"
            className="w-full lg:w-[clamp(560px,40vw,820px)] shrink-0 border-t lg:border-t-0 border-neutral-800 flex flex-col bg-neutral-950/90 backdrop-blur-md lg:min-h-0 lg:overflow-hidden"
          >
            <GameDetailView
              game={selectedGame}
              onLaunch={handleLaunchGame}
              onStop={handleStopGame}
              isRunning={runningGameId === selectedGame.id}
              runningSeconds={runningSeconds}
              onUpdateConfig={handleUpdateConfig}
              onInstallPrompt={() => setIsZipInstallerOpen(true)}
              onOpenDirectory={handleOpenDirectory}
              onUninstallPrompt={(g) => setGameToUninstall(g)}
            />
          </aside>
        )}
      </main>

      {/* Modals */}
      <ZipInstallerModal
        isOpen={isZipInstallerOpen}
        onClose={() => setIsZipInstallerOpen(false)}
        onGameInstalled={(code) => handleInstallGame(code)}
        availableGames={games}
        onAddLog={addIpcLog}
        onUpdateLog={updateIpcLog}
      />

      <BundleImportModal
        isOpen={isBundleImportOpen}
        onClose={() => setIsBundleImportOpen(false)}
        onImported={refreshGamesStatus}
        onBusyChange={setBundleImportBusy}
      />

      <UninstallModal
        game={gameToUninstall}
        isOpen={gameToUninstall !== null}
        onClose={() => setGameToUninstall(null)}
        onConfirmUninstall={handleConfirmUninstall}
      />

      <RustBridgeModal
        isOpen={isRustBridgeOpen}
        onClose={() => setIsRustBridgeOpen(false)}
        ipcLogs={ipcLogs}
        launcherLog={launcherLog}
        launcherLogPath={launcherLogPath}
        homeDir={homeDir}
        onClearLogs={() => {
          setIpcLogs([]);
          setLauncherLog([]);
        }}
      />

      <GamepadHelpModal
        isOpen={isGamepadHelpOpen}
        onClose={() => setIsGamepadHelpOpen(false)}
        gamepadConnected={gamepadConnected}
        gamepadName={gamepadName}
      />

      <ThemeSelectorModal
        isOpen={isThemeSelectorOpen}
        onClose={() => setIsThemeSelectorOpen(false)}
        currentMode={themeMode}
        onSelectMode={(mode) => setThemeMode(mode)}
      />

      <SystemDoctorModal
        isOpen={isSystemDoctorOpen}
        onClose={handleCloseSystemDoctor}
        firstRun={isFirstRun}
      />
    </div>
  );
}
