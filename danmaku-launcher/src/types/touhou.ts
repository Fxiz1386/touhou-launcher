export type TouhouEra = 'all' | 'windows_classic' | 'windows_modern' | 'fighting' | 'pc98' | 'spinoff';

export type GameDifficulty = 'Easy' | 'Normal' | 'Hard' | 'Lunatic' | 'Extra' | 'Phantasm';

export interface ShotType {
  id: string;
  name: string;
  japaneseName: string;
  subShot: string;
  description: string;
  bombSpellCard: string;
  speed: string; // e.g. "★★★☆☆"
  power: string; // e.g. "★★★★☆"
}

export interface PlayableCharacter {
  id: string;
  name: string;
  title: string;
  spriteColor: string;
  portraitSymbol: string;
  shotTypes: ShotType[];
}

export interface GameReplay {
  id: string;
  name: string;
  player: string;
  character: string;
  difficulty: GameDifficulty;
  date: string;
  score: number;
  stageReached: string;
  slowRate: string;
}

export interface GameConfig {
  resolution: '640x480' | '960x720' | '1280x960' | '1920x1080_Pillarbox';
  fullscreen: boolean;
  vpatch: boolean;
  fps60Lock: boolean;
  bgmVolume: number; // 0 - 100
  seVolume: number;  // 0 - 100
  thcrapLanguage: 'es_ES' | 'en_US' | 'ja_JP' | 'none';
  customArgs: string;
  winePrefix?: string;
  /** Modo de pantalla del backend (fullscreen_fsr, window_1280, ...). */
  displayMode?: string;
  /** Escritura de color de 32 bits soportada por el backend. */
  color32?: boolean;
  /** Zona muerta del mando (100-1000). */
  padDeadzone?: number;
}

export interface GameControlsInfo {
  movement: string;
  actions: { name: string; keys: string }[];
}

export interface TouhouGame {
  id: string;
  code: string; // e.g. "TH06", "TH07"
  number: number | string;
  titleRomaji: string;
  titleKanji: string;
  titleEnglish: string;
  subtitle: string;
  releaseYear: number;
  era: TouhouEra;
  themeColor: string; // Hex color
  accentColor: string; // Hex or Tailwind class
  bannerGradient: string;
  iconSymbol: string;
  synopsis: string;
  stageCount: number;
  bgmCount: number;
  installed: boolean;
  executablePath: string;
  lastPlayed: string | null;
  playTimeMinutes: number;
  highScore: number;
  /** El backend sabe leer sus puntuaciones (si es false, no hay «Récord»). */
  scoreSupported?: boolean;
  difficulties: GameDifficulty[];
  characters: PlayableCharacter[];
  replays: GameReplay[];
  config: GameConfig;
  isFavorite: boolean;
  /** Mapa de controles efectivo, provisto por el backend. */
  controls?: GameControlsInfo;
}

export interface RustIpcLog {
  id: string;
  timestamp: string;
  /** Momento de creación en ms (orden y filtros de la consola). */
  createdAt?: number;
  command: string;
  payload: Record<string, unknown>;
  response: Record<string, unknown>;
  status: 'success' | 'running' | 'error';
}

export interface BackendGameStatus {
  id: string;
  title: string;
  subtitle: string;
  era: string;
  installed: boolean;
  path: string | null;
  has_spanish: boolean;
  has_english: boolean;
  has_japanese: boolean;
  display_mode: string;
  language: string;
  color_32bit: boolean;
  fps_60: boolean;
  bgm_volume: number;
  se_volume: number;
  pad_deadzone: number;
  play_time_minutes?: number;
  play_time_seconds?: number;
  high_score?: number;
  score_supported?: boolean;
  last_played?: string | null;
  controls?: GameControlsInfo;
}

export interface BackendDetectedZip {
  /** `archive` = un juego (.zip/.7z/.rar); `bundle` = paquete de varios (.tar.zst). */
  kind?: 'archive' | 'bundle';
  path: string;
  fileName: string;
  gameId: string | null;
  gameTitle: string | null;
  sizeBytes?: number;
}

export interface BundleGameImport {
  id: string;
  filename: string;
  status: string;
  files_extracted: number;
}

export interface BundleFailedPackage {
  id?: string | null;
  filename?: string | null;
  reason: string;
}

export interface BundleImportResult {
  success: boolean;
  bundle?: string;
  bundle_sha256?: string;
  installed?: number;
  skipped?: number;
  games?: BundleGameImport[];
  error?: string;
  failed?: BundleFailedPackage[];
}

export interface DoctorCheck {
  id: string;
  label: string;
  required: boolean;
  status: 'ok' | 'missing';
  detail: string;
  fix: string;
}

export interface DoctorDistro {
  id: string;
  name: string;
  package_manager: string;
}

export interface DoctorD3dx11 {
  status: 'ok' | 'missing';
  path: string | null;
  prefix: string;
  required_for: string[];
}

export interface DoctorReport {
  success: boolean;
  distro: DoctorDistro;
  checks: DoctorCheck[];
  d3dx11: DoctorD3dx11;
  th175_ready: boolean;
  /** Renderizador de los juegos: DXVK (ok) o WineD3D (missing). Ausente en backends viejos. */
  dxvk?: { status: 'ok' | 'missing'; detail: string };
  vulkan32?: { status: 'ok' | 'missing'; detail: string };
  missing_required: string[];
  missing_optional: string[];
  all_required_ok: boolean;
  error?: string;
}

export type RepairActionKind = 'packages' | 'wine_prefix' | 'winetricks' | 'manual';

export interface RepairAction {
  id: string;
  label: string;
  kind: RepairActionKind;
  needed: boolean;
  available: boolean;
  requires_root: boolean;
  needs_network: boolean;
  packages?: string[];
  command: string[];
  note?: string;
}

export interface RepairPlan {
  success: boolean;
  distro: DoctorDistro;
  actions: RepairAction[];
  error?: string;
}

export type RepairActionResultStatus = 'ok' | 'skipped' | 'failed';

export interface RepairActionResult {
  id: string;
  status: RepairActionResultStatus;
  output: string;
  error: string;
  /** Solo en fallos: motivo estable (cancelled|network|busy|disk|package|unknown). */
  reason?: string;
  /** Solo en fallos: explicación para el usuario con qué hacer. */
  hint?: string;
}

/** Paso en curso de `cli repair --apply` (evento `repair-progress`). */
export interface RepairStep {
  index: number;
  total: number;
  id: string;
  label: string;
}

export interface RepairResult {
  success: boolean;
  results: RepairActionResult[];
  plan: RepairPlan;
  code?: number;
  error?: string;
  stdout?: string;
  stderr?: string;
}

export interface UpdateInfo {
  status: 'update-available' | 'up-to-date' | 'unknown';
  localVersion: string;
  remoteVersion: string | null;
  notes?: string;
  sizeBytes?: number;
  autoUpdate: boolean;
}

export interface UpdateProgress {
  phase: 'downloading' | 'installing' | 'done' | 'error';
  received?: number;
  total?: number | null;
  percent?: number | null;
  remoteVersion?: string;
  error?: string;
}

/** Resultado de `launch-game` (ver electron/launch-result.cjs). */
export interface LaunchResult {
  success: boolean;
  output?: string;
  error?: string;
  logPath?: string | null;
  logTail?: string;
}

/** Fallo de lanzamiento que la GUI muestra en LaunchErrorBanner. */
export interface LaunchFailure {
  gameTitle: string;
  /** Frase tras el título; por defecto «no pudo iniciarse». */
  heading?: string;
  error: string;
  logPath: string | null;
  logTail: string;
}

/** Entrada del registro propio del launcher (proceso principal de Electron). */
export interface LauncherLogEntry {
  id: string;
  /** ISO 8601. */
  time: string;
  level: 'debug' | 'info' | 'warn' | 'error';
  source: 'launcher' | 'backend' | 'ui';
  message: string;
  detail?: unknown;
}

export interface DanmakuAPI {
  getGamesStatus: () => Promise<BackendGameStatus[]>;
  launchGame: (payload: {
    gameId: string;
    displayMode?: string;
    language?: string;
    title?: string;
    coverKey?: string;
  }) => Promise<LaunchResult>;
  openLaunchLog?: (logPath: string) => Promise<{ success: boolean; error?: string }>;
  getLauncherLog?: () => Promise<{ entries: LauncherLogEntry[]; filePath: string | null; home?: string }>;
  onLauncherLog?: (callback: (entry: LauncherLogEntry) => void) => () => void;
  saveConfig: (payload: {
    gameId: string;
    color32?: boolean;
    fps60?: boolean;
    bgm?: number;
    se?: number;
    pad?: number;
    displayMode?: string;
    language?: string;
  }) => Promise<{ success: boolean; error?: string }>;
  openFolder: (gameId: string) => Promise<{ success: boolean; error?: string; path?: string }>;
  installZip: (zipPath: string, password?: string) => Promise<{ success: boolean; game_id?: string; game_name?: string; target_dir?: string; files_extracted?: number; error?: string }>;
  pickZipFile: () => Promise<string | null>;
  pickBundleFile: () => Promise<string | null>;
  pickGameArchive?: () => Promise<string | null>;
  importBundle: (payload: { bundlePath: string; force?: boolean }) => Promise<BundleImportResult>;
  scanDownloads: () => Promise<BackendDetectedZip[]>;
  uninstallGame: (payload: { gameId: string; keepSaves?: boolean }) => Promise<{ success: boolean; error?: string }>;
  updatePatches: (gameId: string) => Promise<{ success: boolean; message?: string; error?: string }>;
  stopGame: (gameId: string) => Promise<{ success: boolean }>;
  openExternal: (url: string) => Promise<{ success: boolean; error?: string }>;
  recordTelemetrySession: (payload: {
    gameId: string;
    playTimeSeconds?: number;
    highScore?: number;
    difficulty?: string;
    launchedAt?: string;
  }) => Promise<{ success: boolean; session?: TelemetrySessionRecord; stats?: GameTelemetryStats; error?: string }>;
  getTelemetryStats: (gameId?: string) => Promise<{ success: boolean; game_id?: string; stats?: GameTelemetryStats; overview?: GlobalTelemetryOverview; error?: string }>;
  getTelemetryRecent: (payload?: { gameId?: string; limit?: number }) => Promise<{ success: boolean; sessions?: TelemetrySessionRecord[]; error?: string }>;
  getDoctor: () => Promise<DoctorReport>;
  getSystemInfo?: () => Promise<SystemInfo>;
  getGameStats?: (gameId: string) => Promise<GameStatsResponse>;
  getAppInfo?: () => Promise<{ version: string; dataDir: string; appImage: boolean }>;
  openDataFolder?: () => Promise<{ success: boolean; error?: string }>;
  getPreferences?: () => Promise<PreferencesSnapshot>;
  setPreference?: <K extends PreferenceKey>(
    key: K,
    value: LauncherPreferences[K]
  ) => Promise<PreferencesSnapshot & { success: boolean; error?: string }>;
  importPreferences?: (values: Partial<LauncherPreferences>) => Promise<PreferencesSnapshot>;
  onPreferencesChanged?: (callback: (snapshot: PreferencesSnapshot) => void) => () => void;
  exportLogs?: () => Promise<ExportLogsResult>;
  showExportInFolder?: () => Promise<{ success: boolean; error?: string }>;
  getRepairPlan: () => Promise<RepairPlan>;
  runRepair: () => Promise<RepairResult>;
  onRepairProgress?: (callback: (step: RepairStep) => void) => () => void;
  getUpdateInfo: () => Promise<UpdateInfo>;
  installUpdate: () => Promise<{
    success: boolean;
    remoteVersion?: string;
    installedPath?: string;
    backupPath?: string;
    error?: string;
  }>;
  restartApp: () => Promise<{ success: boolean; error?: string }>;
  /** El arranque pide abrir el Diagnóstico (faltan componentes obligatorios). */
  onOpenSystemDoctor?: (callback: () => void) => () => void;
  onUpdateProgress: (callback: (progress: UpdateProgress) => void) => () => void;
  /** La ejecución actual es la primera (AppImage sin marca o override). */
  isFirstRun: boolean;
  /** Persiste la marca `.first-run-done` para no volver a abrir el doctor. */
  completeFirstRun: () => Promise<{ success: boolean; error?: string; skipped?: boolean }>;
}

export interface TelemetrySessionRecord {
  id: number;
  game_id: string;
  play_time_seconds: number;
  high_score: number;
  difficulty: string;
  launched_at: string;
}

export interface GameTelemetryStats {
  game_id: string;
  total_play_time_seconds: number;
  total_play_time_minutes: number;
  high_score: number;
  total_sessions: number;
  last_played: string | null;
  favorite_difficulty: string | null;
}

export interface GlobalTelemetryOverview {
  total_games_tracked: number;
  total_play_time_seconds: number;
  total_play_time_hours: number;
  total_sessions: number;
  db_path: string;
  games: GameTelemetryStats[];
}

declare global {
  interface Window {
    danmakuAPI?: DanmakuAPI;
  }
}

/** `cli sysinfo`: equipo del jugador y avisos que explican problemas comunes. */
export interface SystemWarning {
  level: 'error' | 'warn' | 'info';
  message: string;
}

export interface SystemInfo {
  success: boolean;
  error?: string;
  launcher?: { version: string; backend: string; appimage: boolean; data_dir: string };
  system?: { os: string; os_id: string; kernel: string; session: string; desktop: string; locale: string };
  hardware?: {
    cpu: string | null;
    threads: number;
    ram_gb: number | null;
    gpus: { card: string; vendor: string; kernel_driver: string }[];
  };
  graphics?: {
    vulkan_available: boolean;
    vulkan_gpus: { name: string; driver: string; driver_info: string; api_version: string }[];
    vulkan32: { loader: boolean; drivers_for_gpu: string[]; ok: boolean };
  };
  wine?: { found: boolean; version: string | null; path: string; support_32bit: boolean };
  prefix?: { path: string; exists: boolean; arch: string | null; dxvk: boolean };
  tools?: { gamescope: string | null; gamescope_version: string | null; audio: string | null };
  storage?: { free_gb: number | null };
  warnings?: SystemWarning[];
}

/** `cli export-logs`: paquete .zip con todos los registros e información. */
export interface ExportLogsResult {
  success: boolean;
  canceled?: boolean;
  error?: string;
  path?: string;
  files?: number;
  logs?: string[];
  bytes?: number;
}

/** `cli game-stats`: score.dat verificado (TH10–TH12 por ahora) + sesiones del launcher. */
/** Easy…Extra, y Overdrive en TH13. */
export type StatsLevel = string;

export interface StatsRankingEntry {
  score: number;
  name: string;
  /** 1–6 fase, 7 Extra, 8 completado, 9 Extra completado, 10 Phantasm. */
  stage_progress: number;
  continues: number;
  /** UNIX; 0 si el juego no guarda la fecha completa. */
  date: number;
  slow_rate: number;
  /** TH07–TH08: «mm/dd» sin año. */
  date_label?: string;
  /** TH08: fallos y bombas de esa partida. */
  misses?: number;
  bombs?: number;
  /** TH16: estación de la partida. */
  season?: string;
}

export interface StatsCharacter {
  character: string;
  plays: number;
  /** Alineado con `GameScoreData.levels`. */
  clears: number[];
  play_time_seconds: number;
}

export interface GameScoreData {
  game_id: string;
  characters: string[];
  levels: StatsLevel[];
  /** TH06 no guarda partidas, tiempo ni clears. */
  has_play_counts: boolean;
  rankings: { character: string; level: StatsLevel; entries: StatsRankingEntry[] }[];
  per_character: StatsCharacter[];
  total: StatsCharacter;
  spellcards: {
    id: number;
    name: string;
    level: StatsLevel;
    attempts: number;
    captures: number;
    /** Modo práctica de cartas (TH13+). */
    practice_attempts: number;
    practice_captures: number;
  }[];
  practice: { level: StatsLevel; stage: number; stage_label: string; score: number; character: string }[];
}

export interface GameStatsResponse {
  success: boolean;
  error?: string;
  game_id?: string;
  supported?: boolean;
  reason?: string;
  sessions_total?: number;
  sessions_weekly?: { weeks_ago: number; seconds: number; sessions: number }[];
  insights?: { kind: string; text: string }[];
  data?: GameScoreData;
}

/** Preferencias del launcher (userData/preferences.json en el proceso principal). */
export interface LauncherPreferences {
  theme: 'dark' | 'light';
  background: 'sakura' | 'danmaku' | 'minimal' | 'off';
  minimizeOnPlay: boolean;
  discordPresence: boolean;
  checkUpdates: boolean;
  /** Fuente de la interfaz (OpenDyslexic para dislexia). */
  font: 'default' | 'dyslexic';
  /** Escala del texto (solo las letras). */
  textScale: 0.9 | 1 | 1.15 | 1.3;
}

export type PreferenceKey = keyof LauncherPreferences;

export interface PreferencesSnapshot {
  values: LauncherPreferences;
  /** Claves fijadas por una variable de entorno (la UI no deja cambiarlas). */
  locked: Partial<Record<PreferenceKey, boolean>>;
  /** Lo guardado en disco (para saber qué falta migrar). */
  stored?: Partial<LauncherPreferences>;
}
