import type { TouhouGame, TouhouEra, GameDifficulty, BackendGameStatus } from '../types/touhou.ts';

/** Defaults de lanzamiento de la GUI: pantalla completa FSR e inglés. */
export const DEFAULT_LAUNCH_DISPLAY_MODE = 'fullscreen_fsr';
export const DEFAULT_LAUNCH_LANGUAGE = 'en';

/**
 * Opciones con las que «Jugar» lanza un juego: las guardadas en su panel de
 * Ajustes y, si no hay, los defaults (FSR + inglés). Antes se lanzaba siempre
 * con los defaults y el backend los grababa encima de lo elegido.
 */
export function resolveLaunchOptions(config: Partial<TouhouGame['config']> | undefined): {
  displayMode: string;
  language: string;
} {
  const validModes = ['fullscreen_fsr', 'fullscreen_int', 'window_640', 'window_960', 'window_1280'];
  const displayMode =
    config?.displayMode && validModes.includes(config.displayMode)
      ? config.displayMode
      : DEFAULT_LAUNCH_DISPLAY_MODE;
  const language =
    config?.thcrapLanguage === 'es_ES' ? 'es' : config?.thcrapLanguage === 'ja_JP' ? 'ja' : DEFAULT_LAUNCH_LANGUAGE;
  return { displayMode, language };
}

/**
 * Filter touhou games based on query string, selected era, favorites filter, and installation status
 */
export function filterGames(
  games: TouhouGame[],
  query: string,
  era: TouhouEra,
  onlyFavorites: boolean = false,
  onlyInstalled: boolean = false
): TouhouGame[] {
  const cleanQuery = query.trim().toLowerCase();

  return games.filter((game) => {
    // Era filter
    if (era !== 'all') {
      if (era === 'fighting') {
        if (game.era !== 'fighting' && game.era !== 'spinoff') return false;
      } else if (game.era !== era) {
        return false;
      }
    }

    // Favorites filter
    if (onlyFavorites && !game.isFavorite) {
      return false;
    }

    // Installed filter
    if (onlyInstalled && !game.installed) {
      return false;
    }

    // Text search filter
    if (!cleanQuery) return true;

    const matchesCode = game.code.toLowerCase().includes(cleanQuery);
    const matchesKanji = game.titleKanji.includes(cleanQuery);
    const matchesRomaji = game.titleRomaji.toLowerCase().includes(cleanQuery);
    const matchesEnglish = game.titleEnglish.toLowerCase().includes(cleanQuery);
    const matchesCharacter = game.characters.some((c) =>
      c.name.toLowerCase().includes(cleanQuery)
    );

    return matchesCode || matchesKanji || matchesRomaji || matchesEnglish || matchesCharacter;
  });
}

export type SortMode = 'number' | 'playtime' | 'highscore' | 'title' | 'release';

/**
 * Sorts games according to selected criterion
 */
export function sortGames(games: TouhouGame[], sortMode: SortMode): TouhouGame[] {
  const cloned = [...games];

  switch (sortMode) {
    case 'number':
      return cloned.sort((a, b) => {
        const numA = typeof a.number === 'number' ? a.number : parseFloat(a.number.toString());
        const numB = typeof b.number === 'number' ? b.number : parseFloat(b.number.toString());
        return numA - numB;
      });
    case 'playtime':
      return cloned.sort((a, b) => b.playTimeMinutes - a.playTimeMinutes);
    case 'highscore':
      return cloned.sort((a, b) => b.highScore - a.highScore);
    case 'title':
      return cloned.sort((a, b) => a.titleRomaji.localeCompare(b.titleRomaji));
    case 'release':
      return cloned.sort((a, b) => b.releaseYear - a.releaseYear);
    default:
      return cloned;
  }
}

/**
 * Format raw game score into formatted string with commas or kanji notation
 */
export function formatScore(score: number): string {
  if (score === 0) return '-';
  return score.toLocaleString('en-US');
}

/**
 * Format minutes into readable human playtime
 */
export function formatPlaytime(minutes: number): string {
  if (minutes < 60) {
    return `${minutes} min`;
  }
  const hours = Math.floor(minutes / 60);
  const remainingMinutes = minutes % 60;
  if (remainingMinutes === 0) {
    return `${hours} h`;
  }
  return `${hours} h ${remainingMinutes} m`;
}

/**
 * Merge backend status over the local/cached game state. The backend is the
 * source of truth for `installed` (and stats), so stale localStorage values
 * must never override it.
 */
export function mergeBackendStatus(
  games: TouhouGame[],
  backendGames: BackendGameStatus[]
): TouhouGame[] {
  if (!Array.isArray(backendGames) || backendGames.length === 0) {
    return games;
  }
  const byId = new Map(backendGames.map((game) => [game.id, game]));

  return games.map((game) => {
    const found = byId.get(game.id);
    if (!found) return game;
    return {
      ...game,
      installed: found.installed,
      executablePath: found.path ?? (found.installed ? game.executablePath : ''),
      playTimeMinutes: found.play_time_minutes ?? game.playTimeMinutes,
      highScore: found.high_score ?? game.highScore,
      scoreSupported: found.score_supported ?? game.scoreSupported,
      lastPlayed: found.last_played ?? game.lastPlayed,
      controls: found.controls ?? game.controls,
      config: {
        ...game.config,
        displayMode: found.display_mode,
        resolution:
          found.display_mode === 'window_1280'
            ? '1280x960'
            : found.display_mode === 'window_960'
            ? '960x720'
            : found.display_mode === 'window_640'
            ? '640x480'
            : '1920x1080_Pillarbox',
        fullscreen: found.display_mode.startsWith('fullscreen'),
        color32: found.color_32bit,
        fps60Lock: found.fps_60,
        bgmVolume: found.bgm_volume,
        seVolume: found.se_volume,
        padDeadzone: found.pad_deadzone,
        thcrapLanguage:
          found.language === 'en' ? 'en_US' : found.language === 'ja' ? 'ja_JP' : 'es_ES',
      },
    };
  });
}

export interface QuickLaunchResolution {
  /** Selected game, or null when the selection is invalid. */
  game: TouhouGame | null;
  /** Whether the selected game can actually be launched right now. */
  canLaunch: boolean;
}

/**
 * Resolves the game targeted by the top-bar quick launch action. It follows the
 * current library selection only (never the last played game). When the
 * selection is invalid `game` is null so the caller can hide the button; when
 * the selected game is not installed it is returned with `canLaunch: false`
 * so the caller can show a disabled control.
 */
export function resolveQuickLaunchGame(
  games: TouhouGame[],
  selectedGameId: string | null | undefined
): QuickLaunchResolution {
  if (!selectedGameId) {
    return { game: null, canLaunch: false };
  }

  const game = games.find((g) => g.id === selectedGameId) ?? null;
  if (!game) {
    return { game: null, canLaunch: false };
  }

  return { game, canLaunch: game.installed };
}

/**
 * Validates executable filename for Touhou game
 */
export function validateExecutablePath(path: string): { valid: boolean; reason?: string } {
  if (!path || path.trim().length === 0) {
    return { valid: false, reason: 'La ruta del ejecutable no puede estar vacía' };
  }
  const trimmed = path.trim();
  const lower = trimmed.toLowerCase();
  const hasValidExtension =
    lower.endsWith('.exe') || lower.endsWith('.sh') || lower.endsWith('.bat') || lower.endsWith('.app');

  if (!hasValidExtension) {
    return {
      valid: false,
      reason: 'El archivo debe ser un ejecutable válido (.exe, .sh, .bat o .app)',
    };
  }

  return { valid: true };
}

/**
 * Returns ZUN's official tongue-in-cheek descriptions for STG difficulties
 */
export function getDifficultyZunFlavor(diff: GameDifficulty): { subtitle: string; description: string; color: string } {
  switch (diff) {
    case 'Easy':
      return {
        subtitle: 'Para los que no juegan STG habitualmente',
        description: 'La densidad de balas es suave y los patrones son lentos. Ideal para disfrutar de la música y la historia sin sudar.',
        color: '#22c55e',
      };
    case 'Normal':
      return {
        subtitle: 'El estándar de Gensokyo',
        description: 'La experiencia auténtica diseñada por ZUN. Velocidad media y patrones justos que premian el movimiento milimétrico.',
        color: '#3b82f6',
      };
    case 'Hard':
      return {
        subtitle: 'Para veteranos del Danmaku',
        description: 'Balas a alta velocidad, cortinas complejas y menor margen de error en el hitbox.',
        color: '#f97316',
      };
    case 'Lunatic':
      return {
        subtitle: 'Solo para gente un poco loca (ZUN dixit)',
        description: 'Una lluvia de balas implacable donde el espacio entre proyectiles parece inexistente. Tu concentración debe ser absoluta.',
        color: '#ef4444',
      };
    case 'Extra':
      return {
        subtitle: 'El verdadero desafío tras terminar el juego',
        description: 'Un solo intento sin opción de continuar. El jefe final te esperará con sus Spell Cards más memorables y difíciles.',
        color: '#a855f7',
      };
    case 'Phantasm':
      return {
        subtitle: 'Más allá de la locura',
        description: 'Dificultad legendaria exclusiva para quienes dominaron el Extra Stage.',
        color: '#ec4899',
      };
  }
}

/** Qué controles del panel de Ajustes tienen efecto real para un juego. */
export interface DisplayModeOption {
  id: string;
  label: string;
}

const DEFAULT_DISPLAY_MODES: DisplayModeOption[] = [
  { id: 'fullscreen_fsr', label: 'Pantalla completa (FSR)' },
  { id: 'fullscreen_int', label: 'Pantalla completa (píxeles enteros)' },
  { id: 'window_1280', label: 'Ventana 1280×960' },
  { id: 'window_960', label: 'Ventana 960×720' },
  { id: 'window_640', label: 'Ventana 640×480' },
];

/** Juegos 16:9 cuya ventana tiene un único tamaño nativo (1280×720) y cuyo
 * `window_mode` escribe config.rs. */
const NATIVE_720P_WINDOW_IDS = ['th135', 'th145'];

/**
 * Modos de pantalla que tienen sentido para un juego. TH13.5 y TH14.5 solo tienen su
 * ventana nativa 1280×720: los tamaños 4:3 no existen en ellos, así que se
 * ofrece una única ventana (guardada como `window_1280`).
 */
export function displayModesFor(gameId: string): DisplayModeOption[] {
  if (NATIVE_720P_WINDOW_IDS.includes(gameId)) {
    return [
      DEFAULT_DISPLAY_MODES[0],
      DEFAULT_DISPLAY_MODES[1],
      { id: 'window_1280', label: 'Ventana 1280×720' },
    ];
  }
  return DEFAULT_DISPLAY_MODES;
}

/**
 * Valor del selector para un modo guardado: si el juego no ofrece ese modo
 * (p. ej. `window_640` en TH14.5), se muestra la ventana equivalente.
 */
export function resolveDisplayModeOption(gameId: string, mode: string): string {
  const modes = displayModesFor(gameId);
  if (modes.some((m) => m.id === mode)) return mode;
  if (mode.startsWith('window')) {
    return modes.find((m) => m.id.startsWith('window'))?.id ?? modes[0].id;
  }
  return modes[0].id;
}

export interface SupportedConfigFields {
  displayMode: boolean;
  language: boolean;
  bgmVolume: boolean;
  seVolume: boolean;
  padDeadzone: boolean;
  color32: boolean;
  fps60Lock: boolean;
  /** Nota breve para el panel cuando algún ajuste no aplica (null si todo aplica). */
  note: string | null;
}

// Juegos sin escritor de .cfg en el backend (rama `_ => Ok(())` de
// `apply_game_config_in_prefix` en th12-launcher/src/config.rs).
const PC98_IDS = ['th01', 'th02', 'th03', 'th04', 'th05'];
// Juegos del motor moderno sin byte de profundidad de color en su .cfg.
const NO_COLOR32_IDS = ['th13', 'th14', 'th143', 'th15', 'th16', 'th165', 'th17', 'th18', 'th185', 'th19'];
const CFG_WRITER_IDS = [
  'th06', 'th07', 'th08', 'th095', 'th10', 'th11', 'th12', 'th125', 'th128',
  ...NO_COLOR32_IDS, 'th20',
];

/**
 * Función pura que refleja qué ajustes aplica de verdad el backend Rust
 * (`config.rs`). El modo de pantalla se usa siempre al lanzar (Gamescope /
 * RetroArch); el idioma es de THCrap, que no se usa en PC-98.
 */
export function supportedConfigFields(gameId: string): SupportedConfigFields {
  const all: SupportedConfigFields = {
    displayMode: true,
    language: !PC98_IDS.includes(gameId),
    bgmVolume: true,
    seVolume: true,
    padDeadzone: true,
    color32: true,
    fps60Lock: true,
    note: null,
  };
  const noCfg = { bgmVolume: false, seVolume: false, padDeadzone: false, color32: false, fps60Lock: false };

  if (NATIVE_720P_WINDOW_IDS.includes(gameId)) {
    // config.rs solo escribe `window_mode` en system.dat (pantalla completa o
    // la ventana nativa 1280×720); el resto se ajusta dentro del juego.
    return {
      ...all,
      ...noCfg,
      note: 'Este juego solo admite el modo de pantalla (pantalla completa o su ventana nativa 1280×720) y el idioma; el resto se ajusta dentro del juego.',
    };
  }
  if (!CFG_WRITER_IDS.includes(gameId)) {
    return {
      ...all,
      ...noCfg,
      note: all.language
        ? 'Este juego no admite ajustes de configuración: solo se aplican el modo de pantalla y el idioma al jugar.'
        : 'Este juego no admite ajustes de configuración: solo se aplica el modo de pantalla al jugar.',
    };
  }
  switch (gameId) {
    case 'th06':
      return { ...all, bgmVolume: false, seVolume: false, note: 'Los volúmenes BGM/SE no se aplican en este juego.' };
    case 'th07':
    case 'th08':
      // El .cfg solo recibe la zona muerta; modo de pantalla y FPS van por
      // vpatch.ini, que solo se reescribe si la entrega lo trae.
      return {
        ...all,
        ...noCfg,
        padDeadzone: true,
        fps60Lock: true,
        note: 'Solo se aplica la zona muerta del mando; el bloqueo a 60 FPS requiere vpatch en la carpeta del juego.',
      };
    case 'th095':
      return { ...all, padDeadzone: false, note: 'La zona muerta del mando no se aplica en este juego.' };
    case 'th20':
      return { ...all, padDeadzone: false, note: 'La zona muerta del mando no se aplica en este juego.' };
    default:
      if (NO_COLOR32_IDS.includes(gameId)) {
        return { ...all, color32: false, note: 'El color de 32 bits no se aplica en este juego.' };
      }
      return all;
  }
}
