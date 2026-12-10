/**
 * @license
 * SPDX-License-Identifier: Apache-2.0
 */

import { useEffect, useRef, useState } from 'react';
import { Download, ExternalLink } from 'lucide-react';
import Navbar from './components/Navbar.tsx';
import UpdateBanner from './components/UpdateBanner.tsx';
import LaunchErrorBanner from './components/LaunchErrorBanner.tsx';
import DanmakuCanvas from './components/DanmakuCanvas.tsx';
import LibraryToolbar from './components/LibraryToolbar.tsx';
import GameGridView from './components/GameGridView.tsx';
import GameListView from './components/GameListView.tsx';
import GameDetailView from './components/GameDetailView.tsx';
import ZipInstallerModal from './components/ZipInstallerModal.tsx';
import BundleImportModal from './components/BundleImportModal.tsx';
import UninstallModal from './components/UninstallModal.tsx';
import LogConsoleModal from './components/LogConsoleModal.tsx';
import PreferencesModal from './components/PreferencesModal.tsx';
import SystemDoctorModal from './components/SystemDoctorModal.tsx';
import { useGamepad } from './hooks/useGamepad.ts';
import { useLibrary } from './hooks/useLibrary.ts';
import { useLogs } from './hooks/useLogs.ts';
import { useModals } from './hooks/useModals.ts';
import { usePreferences } from './hooks/usePreferences.ts';
import type { TouhouGame, LaunchFailure } from './types/touhou.ts';
import { resolveLaunchOptions } from './utils/launcherLogic.ts';
import { importantWarningCount } from './utils/systemInfoView.ts';

const MORIYA_URL = 'https://moriyashrine.org/resources/categories/games.5/';

export default function App() {
  const library = useLibrary();
  const { games, selectedGame, refreshGamesStatus } = library;
  const logs = useLogs();
  const { addIpcLog, updateIpcLog } = logs;
  const modals = useModals();
  const prefs = usePreferences();
  const { effectiveTheme, danmakuMode } = prefs;

  // Avisos del sistema (punto en «Sistema»): una sola consulta, unos segundos
  // después de arrancar para no retrasar la apertura.
  const [systemWarnings, setSystemWarnings] = useState(0);
  useEffect(() => {
    const t = window.setTimeout(() => {
      window.danmakuAPI
        ?.getSystemInfo?.()
        .then((info) => setSystemWarnings(importantWarningCount(info)))
        .catch(() => {});
    }, 4000);
    return () => window.clearTimeout(t);
  }, []);
  // Tras cerrar el Diagnóstico (quizá se reparó algo) se vuelve a comprobar.
  const lastModal = useRef(modals.openModal);
  useEffect(() => {
    if (lastModal.current === 'doctor' && modals.openModal !== 'doctor') {
      window.danmakuAPI?.getSystemInfo?.().then((info) => setSystemWarnings(importantWarningCount(info))).catch(() => {});
    }
    lastModal.current = modals.openModal;
  }, [modals.openModal]);

  // Partida en curso: solo el id y la hora de inicio. El contador lo lleva
  // RunningTimer, así la app no se repinta entera cada segundo.
  const [running, setRunning] = useState<{ gameId: string; since: number } | null>(null);
  const runningGameId = running?.gameId ?? null;
  const [launchFailure, setLaunchFailure] = useState<LaunchFailure | null>(null);
  const [gameToUninstall, setGameToUninstall] = useState<TouhouGame | null>(null);

  // Con cualquier modal abierto, flechas/mando no mueven la biblioteca de detrás.
  const anyModalOpen = modals.openModal !== null || gameToUninstall !== null;

  const closeModals = () => {
    modals.close();
    setGameToUninstall(null);
  };

  const failureTitle = (gameId: string) => {
    const target = games.find((g) => g.id === gameId);
    return target ? `${target.code} ${target.titleRomaji}` : gameId;
  };

  // Lanzar el juego (Wine + Gamescope + THCrap en el backend).
  const handleLaunchGame = async (game: TouhouGame) => {
    if (!game.installed) {
      library.setSelectedGameId(game.id);
      modals.open('zip');
      return;
    }
    // Un solo juego a la vez. Sin backend (p. ej. `npm run dev`) no se simula nada.
    if (runningGameId || !window.danmakuAPI) return;

    setLaunchFailure(null);
    setRunning({ gameId: game.id, since: Date.now() });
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
      setRunning(null);
      await refreshGamesStatus();
    }
  };

  const handleStopGame = async (gameId: string) => {
    if (window.danmakuAPI?.stopGame) {
      try {
        const res = await window.danmakuAPI.stopGame(gameId);
        addIpcLog('stop_game', { gameId }, { ...res });
      } catch (e) {
        addIpcLog('stop_game', { gameId }, { error: String(e) }, 'error');
      }
    }
    setRunning(null);
    await refreshGamesStatus();
  };

  // Guardar ajustes: se escriben en el .cfg binario del juego vía backend.
  const handleUpdateConfig = async (
    gameId: string,
    newConfig: Partial<TouhouGame['config']>
  ): Promise<boolean> => {
    const target = games.find((g) => g.id === gameId);
    if (!target) return false;
    const updatedConfig = { ...target.config, ...newConfig };
    library.setGameConfig(gameId, updatedConfig);

    // Sin backend no hay nada que confirme el guardado.
    if (!window.danmakuAPI) return false;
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
      addIpcLog('write_binary_cfg', { gameId, config: updatedConfig }, { ...res }, res?.success === false ? 'error' : 'success');
      return res?.success !== false;
    } catch (err) {
      addIpcLog('write_binary_cfg', { gameId }, { error: String(err) }, 'error');
      return false;
    }
  };

  // Desinstalar (el backend conserva las partidas si se pide).
  const handleConfirmUninstall = async (gameId: string, keepSaves: boolean) => {
    if (window.danmakuAPI) {
      try {
        const res = await window.danmakuAPI.uninstallGame({ gameId, keepSaves });
        addIpcLog('uninstall_game', { gameId, keepSaves }, { ...res }, res.success ? 'success' : 'error');
        if (!res.success) {
          setLaunchFailure({
            gameTitle: failureTitle(gameId),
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
      setLaunchFailure({
        gameTitle: failureTitle(gameId),
        heading: 'no se pudo abrir la carpeta',
        error: res.error ?? 'No se pudo abrir la carpeta del juego.',
        logPath: null,
        logTail: '',
      });
    }
  };

  const promptInstall = (game: TouhouGame) => {
    library.setSelectedGameId(game.id);
    modals.open('zip');
  };

  const { gamepadConnected, gamepadName } = useGamepad({
    // Durante la partida el mando es del juego: el launcher no lo escucha.
    enabled: runningGameId === null,
    onNavigateNext: () => {
      if (!anyModalOpen) library.selectNext();
    },
    onNavigatePrev: () => {
      if (!anyModalOpen) library.selectPrev();
    },
    onSelect: () => {
      if (!anyModalOpen && selectedGame?.installed && !runningGameId) handleLaunchGame(selectedGame);
    },
    onBack: closeModals,
  });

  // Teclado: flechas recorren la biblioteca y Escape cierra el modal abierto.
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (['input', 'textarea', 'select'].includes((e.target as HTMLElement)?.tagName?.toLowerCase())) return;
      if (e.key === 'Escape') {
        closeModals();
        return;
      }
      // Con un modal abierto las flechas no mueven la selección de detrás.
      if (anyModalOpen) return;
      if (e.key === 'ArrowRight' || e.key === 'ArrowDown') {
        e.preventDefault();
        library.selectNext();
      } else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') {
        e.preventDefault();
        library.selectPrev();
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  });

  const { quickLaunch } = library;

  return (
    <div className={`relative min-h-screen w-full bg-page text-ink flex flex-col font-sans selection:bg-rose-600 selection:text-white theme-${effectiveTheme} lg:h-screen lg:overflow-hidden`}>
      <DanmakuCanvas mode={danmakuMode} theme={effectiveTheme} paused={runningGameId !== null} />

      <Navbar
        onOpenLogConsole={() => modals.open('logs')}
        onOpenZipInstaller={() => modals.open('zip')}
        onOpenBundleImport={() => modals.open('bundle')}
        onOpenPreferences={() => modals.open('prefs')}
        gamepadConnected={gamepadConnected}
        systemWarnings={systemWarnings}
        onQuickLaunch={() => {
          if (quickLaunch.game && quickLaunch.canLaunch) handleLaunchGame(quickLaunch.game);
        }}
        quickLaunchGameName={quickLaunch.game?.code ?? null}
        quickLaunchEnabled={quickLaunch.canLaunch}
        onOpenSystemDoctor={() => modals.open('doctor')}
      />

      <UpdateBanner />

      {launchFailure && (
        <LaunchErrorBanner
          failure={launchFailure}
          onDismiss={() => setLaunchFailure(null)}
          onOpenSystemDoctor={() => {
            setLaunchFailure(null);
            modals.open('doctor');
          }}
        />
      )}

      {/* Aviso de bienvenida (sin juegos instalados) */}
      {library.installedCount === 0 && (
        <div className="welcome-banner mx-6 mb-4 flex flex-col md:flex-row items-center justify-between gap-4 rounded-xl border border-rose-500/30 bg-gradient-to-r from-rose-950/60 via-surface to-surface p-4 shadow-lg backdrop-blur-md">
          <div className="flex items-center gap-3.5">
            <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-rose-600/20 text-rose-400">
              <Download className="h-5 w-5" />
            </div>
            <div>
              <p className="text-sm font-bold text-ink">¡Bienvenido a Touhou Project Launcher!</p>
              <p className="text-xs text-ink-soft">
                Aún no tienes ningún juego instalado. Puedes descargar tus entregas favoritas de forma segura y completa desde <strong>Moriya Shrine</strong> (.zip o .7z). Al guardarlo en <code className="text-rose-300 font-mono">~/Descargas</code>, el launcher lo detectará automáticamente.
              </p>
            </div>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <button
              onClick={() => {
                if (window.danmakuAPI?.openExternal) window.danmakuAPI.openExternal(MORIYA_URL);
                else window.open(MORIYA_URL, '_blank');
              }}
              className="flex items-center gap-2 rounded-lg bg-rose-600 hover:bg-rose-500 text-on-accent px-4 py-2 text-xs font-semibold shadow transition-all cursor-pointer"
            >
              <ExternalLink className="h-3.5 w-3.5" />
              <span>Explorar Moriya Shrine</span>
            </button>
            <button
              onClick={() => modals.open('zip')}
              className="flex items-center gap-1.5 rounded-lg border border-line-strong bg-raised hover:bg-raised-2 text-ink-2 px-3 py-2 text-xs font-semibold transition-colors cursor-pointer"
            >
              <span>Instalar Archivo Local</span>
            </button>
            <button
              onClick={() => modals.open('bundle')}
              className="flex items-center gap-1.5 rounded-lg border border-line-strong bg-raised hover:bg-raised-2 text-ink-2 px-3 py-2 text-xs font-semibold transition-colors cursor-pointer"
            >
              <span>Importar juegos</span>
            </button>
          </div>
        </div>
      )}

      {/* Biblioteca a la izquierda, ficha del juego a la derecha */}
      <main className="relative z-10 flex-1 flex flex-col lg:flex-row overflow-hidden lg:min-h-0">
        <section
          aria-label="Catálogo de juegos Touhou"
          className="flex-1 flex flex-col border-r border-line/80 min-w-0 overflow-hidden lg:min-h-0"
        >
          <LibraryToolbar
            searchQuery={library.filters.searchQuery}
            onSearchChange={library.filters.setSearchQuery}
            selectedEra={library.filters.selectedEra}
            onSelectEra={library.filters.setSelectedEra}
            sortMode={library.filters.sortMode}
            onSortModeChange={library.filters.setSortMode}
            onlyInstalled={library.filters.onlyInstalled}
            onToggleOnlyInstalled={() => library.filters.setOnlyInstalled((v) => !v)}
            onlyFavorites={library.filters.onlyFavorites}
            onToggleOnlyFavorites={() => library.filters.setOnlyFavorites((v) => !v)}
            viewMode={library.viewMode}
            onViewModeChange={library.setViewMode}
            totalGamesCount={library.filteredGames.length}
            installedCount={library.installedCount}
            catalogCount={games.length}
          />

          <div className="flex-1 overflow-y-auto">
            {library.viewMode === 'grid' ? (
              <GameGridView
                games={library.filteredGames}
                selectedGameId={library.selectedGameId}
                onSelectGame={(g) => library.setSelectedGameId(g.id)}
                onLaunchGame={handleLaunchGame}
                onToggleFavorite={library.toggleFavorite}
                onInstallPrompt={promptInstall}
                runningGameId={runningGameId}
              />
            ) : (
              <GameListView
                games={library.filteredGames}
                selectedGameId={library.selectedGameId}
                onSelectGame={(g) => library.setSelectedGameId(g.id)}
                onLaunchGame={handleLaunchGame}
                onToggleFavorite={library.toggleFavorite}
                onInstallPrompt={promptInstall}
                runningGameId={runningGameId}
              />
            )}
          </div>
        </section>

        {selectedGame && (
          <aside
            aria-label="Panel de configuración y ejecución del juego"
            className="w-full lg:w-[clamp(560px,40vw,820px)] shrink-0 border-t lg:border-t-0 border-line flex flex-col bg-page/90 backdrop-blur-md lg:min-h-0 lg:overflow-hidden"
          >
            <GameDetailView
              game={selectedGame}
              onLaunch={handleLaunchGame}
              onStop={handleStopGame}
              isRunning={runningGameId === selectedGame.id}
              runningSince={running?.gameId === selectedGame.id ? running.since : null}
              onUpdateConfig={handleUpdateConfig}
              onInstallPrompt={() => modals.open('zip')}
              onOpenDirectory={handleOpenDirectory}
              onUninstallPrompt={(g) => setGameToUninstall(g)}
            />
          </aside>
        )}
      </main>

      {/* Modales */}
      <ZipInstallerModal
        isOpen={modals.isOpen('zip')}
        onClose={modals.close}
        onGameInstalled={() => refreshGamesStatus()}
        onAddLog={addIpcLog}
        onUpdateLog={updateIpcLog}
      />

      <BundleImportModal
        isOpen={modals.isOpen('bundle')}
        onClose={modals.close}
        onImported={refreshGamesStatus}
        onBusyChange={modals.setBundleBusy}
      />

      <UninstallModal
        game={gameToUninstall}
        isOpen={gameToUninstall !== null}
        onClose={() => setGameToUninstall(null)}
        onConfirmUninstall={handleConfirmUninstall}
      />

      <LogConsoleModal
        isOpen={modals.isOpen('logs')}
        onClose={modals.close}
        ipcLogs={logs.ipcLogs}
        launcherLog={logs.launcherLog}
        launcherLogPath={logs.launcherLogPath}
        homeDir={logs.homeDir}
        onClearLogs={logs.clearLogs}
      />

      <PreferencesModal
        isOpen={modals.isOpen('prefs')}
        onClose={modals.close}
        values={prefs.values}
        locked={prefs.locked}
        onChange={prefs.set}
        gamepadConnected={gamepadConnected}
        gamepadName={gamepadName}
      />

      <SystemDoctorModal isOpen={modals.isOpen('doctor')} onClose={modals.close} firstRun={modals.isFirstRun} />
    </div>
  );
}
