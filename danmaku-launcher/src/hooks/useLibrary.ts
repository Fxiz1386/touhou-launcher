import { useCallback, useEffect, useMemo, useState } from 'react';
import { INITIAL_TOUHOU_GAMES } from '../data/touhouDatabase.ts';
import type { TouhouEra, TouhouGame } from '../types/touhou.ts';
import {
  filterGames,
  mergeBackendStatus,
  resolveQuickLaunchGame,
  sortGames,
  type SortMode,
} from '../utils/launcherLogic.ts';

const GAMES_STORAGE_KEY = 'danmaku_launcher_games';

/** Catálogo base + lo guardado en caché (instalado, tiempo, favoritos, ajustes). */
function loadCachedGames(): TouhouGame[] {
  try {
    const saved = localStorage.getItem(GAMES_STORAGE_KEY);
    if (!saved) return INITIAL_TOUHOU_GAMES;
    const parsed: TouhouGame[] = JSON.parse(saved);
    if (!Array.isArray(parsed) || parsed.length === 0) return INITIAL_TOUHOU_GAMES;
    const existing = new Map(parsed.map((g) => [g.id, g]));
    return INITIAL_TOUHOU_GAMES.map((initial) => {
      const cached = existing.get(initial.id);
      if (!cached) return initial;
      return {
        ...initial,
        installed: cached.installed,
        executablePath: cached.executablePath,
        lastPlayed: cached.lastPlayed,
        playTimeMinutes: cached.playTimeMinutes,
        highScore: cached.highScore,
        isFavorite: cached.isFavorite,
        config: { ...initial.config, ...cached.config },
      };
    });
  } catch {
    return INITIAL_TOUHOU_GAMES;
  }
}

/** Biblioteca: juegos, filtros, orden, selección y sincronía con el backend. */
export function useLibrary() {
  const [games, setGames] = useState<TouhouGame[]>(loadCachedGames);
  const [viewMode, setViewMode] = useState<'grid' | 'list'>('grid');
  const [selectedGameId, setSelectedGameId] = useState<string>('th06');
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedEra, setSelectedEra] = useState<TouhouEra>('all');
  const [sortMode, setSortMode] = useState<SortMode>('number');
  const [onlyInstalled, setOnlyInstalled] = useState(false);
  const [onlyFavorites, setOnlyFavorites] = useState(false);

  useEffect(() => {
    try {
      localStorage.setItem(GAMES_STORAGE_KEY, JSON.stringify(games));
    } catch {
      // Sin almacenamiento: la caché vale solo para esta sesión.
    }
  }, [games]);

  // El `installed` del backend siempre gana a la caché (mergeBackendStatus).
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

  useEffect(() => {
    refreshGamesStatus();
  }, [refreshGamesStatus]);

  const filteredGames = useMemo(
    () => sortGames(filterGames(games, searchQuery, selectedEra, onlyFavorites, onlyInstalled), sortMode),
    [games, searchQuery, selectedEra, onlyFavorites, onlyInstalled, sortMode]
  );
  const selectedGame = useMemo(
    () => games.find((g) => g.id === selectedGameId) || games[0],
    [games, selectedGameId]
  );
  const installedCount = useMemo(() => games.filter((g) => g.installed).length, [games]);
  // Sigue al juego seleccionado, nunca al último jugado.
  const quickLaunch = useMemo(() => resolveQuickLaunchGame(games, selectedGameId), [games, selectedGameId]);

  const selectNext = useCallback(() => {
    const i = filteredGames.findIndex((g) => g.id === selectedGameId);
    if (i < filteredGames.length - 1) setSelectedGameId(filteredGames[i + 1].id);
  }, [filteredGames, selectedGameId]);

  const selectPrev = useCallback(() => {
    const i = filteredGames.findIndex((g) => g.id === selectedGameId);
    if (i > 0) setSelectedGameId(filteredGames[i - 1].id);
  }, [filteredGames, selectedGameId]);

  const toggleFavorite = useCallback((gameId: string) => {
    setGames((prev) => prev.map((g) => (g.id === gameId ? { ...g, isFavorite: !g.isFavorite } : g)));
  }, []);

  const setGameConfig = useCallback((gameId: string, config: TouhouGame['config']) => {
    setGames((prev) => prev.map((g) => (g.id === gameId ? { ...g, config } : g)));
  }, []);

  return {
    games,
    filteredGames,
    selectedGame,
    selectedGameId,
    setSelectedGameId,
    installedCount,
    quickLaunch,
    viewMode,
    setViewMode,
    filters: {
      searchQuery,
      setSearchQuery,
      selectedEra,
      setSelectedEra,
      sortMode,
      setSortMode,
      onlyInstalled,
      setOnlyInstalled,
      onlyFavorites,
      setOnlyFavorites,
    },
    selectNext,
    selectPrev,
    toggleFavorite,
    setGameConfig,
    refreshGamesStatus,
  };
}
