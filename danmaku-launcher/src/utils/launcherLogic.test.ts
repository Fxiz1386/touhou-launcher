import test from 'node:test';
import assert from 'node:assert/strict';
import {
  filterGames,
  sortGames,
  formatScore,
  formatPlaytime,
  validateExecutablePath,
  getDifficultyZunFlavor,
  mergeBackendStatus,
  resolveQuickLaunchGame,
  DEFAULT_LAUNCH_DISPLAY_MODE,
  DEFAULT_LAUNCH_LANGUAGE,
  resolveLaunchOptions,
  supportedConfigFields,
  displayModesFor,
  resolveDisplayModeOption,
} from './launcherLogic.ts';
import type { TouhouGame, BackendGameStatus } from '../types/touhou.ts';

const mockGames: TouhouGame[] = [
  {
    id: 'th06',
    code: 'TH06',
    number: 6,
    titleRomaji: 'Koumakyou',
    titleKanji: '東方紅魔郷',
    titleEnglish: 'The Embodiment of Scarlet Devil',
    subtitle: '~ the Embodiment of Scarlet Devil',
    releaseYear: 2002,
    era: 'windows_classic',
    themeColor: '#dc2626',
    accentColor: 'crimson',
    bannerGradient: 'from-red-900 to-rose-950',
    iconSymbol: 'scarlet_bat',
    synopsis: 'Un incidente de niebla escarlata cubre Gensokyo.',
    stageCount: 6,
    bgmCount: 17,
    installed: true,
    executablePath: 'C:\\Games\\Touhou\\th06\\th06.exe',
    lastPlayed: '2026-10-18',
    playTimeMinutes: 145,
    highScore: 84520930,
    difficulties: ['Easy', 'Normal', 'Hard', 'Lunatic', 'Extra'],
    characters: [
      {
        id: 'reimu',
        name: 'Reimu Hakurei',
        title: 'Sacerdotisa del Paraíso',
        spriteColor: '#ef4444',
        portraitSymbol: 'yin_yang',
        shotTypes: [],
      },
    ],
    replays: [],
    config: {
      resolution: '960x720',
      fullscreen: false,
      vpatch: true,
      fps60Lock: true,
      bgmVolume: 80,
      seVolume: 75,
      thcrapLanguage: 'es_ES',
      customArgs: '',
    },
    isFavorite: true,
  },
  {
    id: 'th07',
    code: 'TH07',
    number: 7,
    titleRomaji: 'Youyoumu',
    titleKanji: '東方妖々夢',
    titleEnglish: 'Perfect Cherry Blossom',
    subtitle: '~ Perfect Cherry Blossom',
    releaseYear: 2003,
    era: 'windows_classic',
    themeColor: '#ec4899',
    accentColor: 'pink',
    bannerGradient: 'from-pink-900 to-rose-950',
    iconSymbol: 'cherry_petal',
    synopsis: 'La primavera no llega a Gensokyo.',
    stageCount: 6,
    bgmCount: 19,
    installed: false,
    executablePath: '',
    lastPlayed: null,
    playTimeMinutes: 30,
    highScore: 125000000,
    difficulties: ['Easy', 'Normal', 'Hard', 'Lunatic', 'Extra', 'Phantasm'],
    characters: [],
    replays: [],
    config: {
      resolution: '640x480',
      fullscreen: true,
      vpatch: false,
      fps60Lock: true,
      bgmVolume: 100,
      seVolume: 90,
      thcrapLanguage: 'none',
      customArgs: '',
    },
    isFavorite: false,
  },
  {
    id: 'th15',
    code: 'TH15',
    number: 15,
    titleRomaji: 'Kanjuden',
    titleKanji: '東方紺珠伝',
    titleEnglish: 'Legacy of Lunatic Kingdom',
    subtitle: '~ Legacy of Lunatic Kingdom',
    releaseYear: 2015,
    era: 'windows_modern',
    themeColor: '#6366f1',
    accentColor: 'indigo',
    bannerGradient: 'from-indigo-900 to-slate-950',
    iconSymbol: 'lunatic_moon',
    synopsis: 'Invasión desde la Capital Lunar.',
    stageCount: 6,
    bgmCount: 18,
    installed: true,
    executablePath: 'C:\\Games\\Touhou\\th15\\th15.exe',
    lastPlayed: '2026-10-15',
    playTimeMinutes: 210,
    highScore: 43200100,
    difficulties: ['Easy', 'Normal', 'Hard', 'Lunatic', 'Extra'],
    characters: [],
    replays: [],
    config: {
      resolution: '1280x960',
      fullscreen: false,
      vpatch: true,
      fps60Lock: true,
      bgmVolume: 85,
      seVolume: 85,
      thcrapLanguage: 'en_US',
      customArgs: '',
    },
    isFavorite: false,
  },
];

test('filterGames matches title, code, and era', () => {
  // Test by code
  const resultTh06 = filterGames(mockGames, 'th06', 'all');
  assert.equal(resultTh06.length, 1);
  assert.equal(resultTh06[0].id, 'th06');

  // Test by era
  const resultModern = filterGames(mockGames, '', 'windows_modern');
  assert.equal(resultModern.length, 1);
  assert.equal(resultModern[0].id, 'th15');

  // Test favorites
  const favorites = filterGames(mockGames, '', 'all', true);
  assert.equal(favorites.length, 1);
  assert.equal(favorites[0].id, 'th06');

  // Test installed
  const installed = filterGames(mockGames, '', 'all', false, true);
  assert.equal(installed.length, 2);
});

test('sortGames sorts correctly', () => {
  const byPlaytime = sortGames(mockGames, 'playtime');
  assert.equal(byPlaytime[0].id, 'th15'); // 210 min

  const byHighscore = sortGames(mockGames, 'highscore');
  assert.equal(byHighscore[0].id, 'th07'); // 125,000,000

  const byNumber = sortGames(mockGames, 'number');
  assert.equal(byNumber[0].id, 'th06');
});

test('formatScore handles zero and large numbers', () => {
  assert.equal(formatScore(0), '-');
  assert.equal(formatScore(125000000), '125,000,000');
});

test('formatPlaytime formats minutes and hours', () => {
  assert.equal(formatPlaytime(45), '45 min');
  assert.equal(formatPlaytime(120), '2 h');
  assert.equal(formatPlaytime(145), '2 h 25 m');
});

test('validateExecutablePath verifies extension', () => {
  assert.equal(validateExecutablePath('').valid, false);
  assert.equal(validateExecutablePath('file.txt').valid, false);
  assert.equal(validateExecutablePath('th06.exe').valid, true);
  assert.equal(validateExecutablePath('/usr/bin/th06.sh').valid, true);
});

test('getDifficultyZunFlavor returns accurate descriptions', () => {
  const lunatic = getDifficultyZunFlavor('Lunatic');
  assert.match(lunatic.subtitle, /loca/);
  assert.match(lunatic.description, /lluvia de balas/);
});

test('los defaults de lanzamiento son EN + pantalla completa FSR', () => {
  assert.equal(DEFAULT_LAUNCH_DISPLAY_MODE, 'fullscreen_fsr');
  assert.equal(DEFAULT_LAUNCH_LANGUAGE, 'en');
  assert.deepEqual(resolveLaunchOptions(undefined), { displayMode: 'fullscreen_fsr', language: 'en' });
});

test('resolveQuickLaunchGame targets the selected installed game', () => {
  const result = resolveQuickLaunchGame(mockGames, 'th06');
  assert.equal(result.game?.id, 'th06');
  assert.equal(result.game?.code, 'TH06');
  assert.equal(result.canLaunch, true);
});

test('resolveQuickLaunchGame disables quick launch when the selected game is not installed', () => {
  const result = resolveQuickLaunchGame(mockGames, 'th07');
  assert.equal(result.game?.id, 'th07');
  assert.equal(result.game?.code, 'TH07');
  assert.equal(result.canLaunch, false);
});

test('resolveQuickLaunchGame returns null game for an invalid or missing selection', () => {
  for (const selection of [null, undefined, '', 'does-not-exist']) {
    const result = resolveQuickLaunchGame(mockGames, selection);
    assert.equal(result.game, null);
    assert.equal(result.canLaunch, false);
  }
});

test('resolveQuickLaunchGame does not fall back to the last played game', () => {
  // TH15 is the most recently played installed game, but TH06 is selected.
  const gamesWithRecentTh15 = mockGames.map((g) =>
    g.id === 'th15' ? { ...g, lastPlayed: '2026-12-04' } : g
  );
  const lastPlayed = gamesWithRecentTh15.find((g) => g.id === 'th15');
  const selected = gamesWithRecentTh15.find((g) => g.id === 'th06');
  assert.ok(lastPlayed && selected);
  assert.ok((lastPlayed.lastPlayed || '') > (selected.lastPlayed || ''));

  const result = resolveQuickLaunchGame(gamesWithRecentTh15, 'th06');
  assert.equal(result.game?.id, 'th06');
  assert.notEqual(result.game?.id, 'th15');

  // Selecting an uninstalled game must not redirect to the last played one either.
  const uninstalledSelection = resolveQuickLaunchGame(gamesWithRecentTh15, 'th07');
  assert.equal(uninstalledSelection.game?.id, 'th07');
  assert.equal(uninstalledSelection.canLaunch, false);
});

test('mergeBackendStatus lets backend installed status win over localStorage', () => {
  const backend: BackendGameStatus[] = [
    {
      id: 'th06',
      title: 'TH06',
      subtitle: '',
      era: 'DirectX 8 (2002)',
      installed: false,
      path: null,
      has_spanish: false,
      has_english: false,
      has_japanese: false,
      display_mode: 'fullscreen_fsr',
      language: 'en',
      color_32bit: true,
      fps_60: true,
      bgm_volume: 100,
      se_volume: 100,
      pad_deadzone: 600,
      play_time_minutes: 0,
      high_score: 0,
      last_played: null,
    },
    {
      id: 'th175',
      title: 'TH17.5',
      subtitle: '',
      era: 'DirectX 9 (2021)',
      installed: true,
      path: '/tmp/games/th175',
      has_spanish: false,
      has_english: false,
      has_japanese: true,
      display_mode: 'fullscreen_fsr',
      language: 'en',
      color_32bit: true,
      fps_60: true,
      bgm_volume: 100,
      se_volume: 100,
      pad_deadzone: 600,
      play_time_minutes: 12,
      high_score: 345,
      last_played: '2026-12-04',
    },
  ];
  const cached: TouhouGame[] = [
    { ...mockGames[0], id: 'th06', installed: true, executablePath: '/stale/th06' },
    { ...mockGames[0], id: 'th175', installed: false, executablePath: '' },
  ];

  const merged = mergeBackendStatus(cached, backend);
  assert.equal(merged[0].installed, false, 'backend false debe pisar el caché true');
  assert.equal(merged[0].executablePath, '');
  assert.equal(merged[1].installed, true, 'th175 debe reflejar el backend');
  assert.equal(merged[1].executablePath, '/tmp/games/th175');
  assert.equal(merged[1].playTimeMinutes, 12);
});

test('mergeBackendStatus propagates controls from the backend', () => {
  const controls = {
    movement: 'Flechas o W/A/S/D',
    actions: [
      { name: 'Disparo', keys: 'Z o J' },
      { name: 'Bomba', keys: 'X o K' },
      { name: 'Foco', keys: 'Shift o L' },
    ],
  };
  const backend: BackendGameStatus[] = [
    {
      id: 'th06',
      title: 'TH06',
      subtitle: '',
      era: 'DirectX 8 (2002)',
      installed: true,
      path: '/tmp/games/th06',
      has_spanish: false,
      has_english: true,
      has_japanese: true,
      display_mode: 'fullscreen_fsr',
      language: 'en',
      color_32bit: true,
      fps_60: true,
      bgm_volume: 100,
      se_volume: 100,
      pad_deadzone: 600,
      controls,
    },
  ];
  const cached: TouhouGame[] = [{ ...mockGames[0], id: 'th06', controls: undefined }];

  const merged = mergeBackendStatus(cached, backend);
  assert.deepEqual(merged[0].controls, controls);
});

test('filterGames matches spinoff era under fighting & spin-offs filter', () => {
  const spinoffGame: TouhouGame = {
    ...mockGames[0],
    id: 'th095',
    code: 'TH09.5',
    number: 9.5,
    era: 'spinoff',
  };
  const fightingGame: TouhouGame = {
    ...mockGames[0],
    id: 'th123',
    code: 'TH12.3',
    number: 12.3,
    era: 'fighting',
  };
  const regularGame: TouhouGame = {
    ...mockGames[0],
    id: 'th06',
    code: 'TH06',
    number: 6,
    era: 'windows_classic',
  };

  const results = filterGames([spinoffGame, fightingGame, regularGame], '', 'fighting');
  assert.equal(results.length, 2);
  assert.deepEqual(results.map(g => g.id), ['th095', 'th123']);
});

test('sortGames sorts games by number including spin-offs and TH19/TH20', () => {
  const games: TouhouGame[] = [
    { ...mockGames[0], id: 'th19', number: 19 },
    { ...mockGames[0], id: 'th06', number: 6 },
    { ...mockGames[0], id: 'th095', number: 9.5 },
    { ...mockGames[0], id: 'th20', number: 20 },
    { ...mockGames[0], id: 'th128', number: 12.8 },
  ];

  const sorted = sortGames(games, 'number');
  assert.deepEqual(sorted.map(g => g.id), ['th06', 'th095', 'th128', 'th19', 'th20']);
});


test('resolveLaunchOptions usa lo guardado en Ajustes y cae a FSR + inglés', () => {
  assert.deepEqual(resolveLaunchOptions(undefined), { displayMode: 'fullscreen_fsr', language: 'en' });
  assert.deepEqual(
    resolveLaunchOptions({ displayMode: 'window_960', thcrapLanguage: 'es_ES' }),
    { displayMode: 'window_960', language: 'es' }
  );
  assert.deepEqual(
    resolveLaunchOptions({ displayMode: '1920x1080_Pillarbox', thcrapLanguage: 'none' }),
    { displayMode: 'fullscreen_fsr', language: 'en' }
  );
  assert.equal(resolveLaunchOptions({ thcrapLanguage: 'ja_JP' }).language, 'ja');
});

test('displayModesFor ofrece solo la ventana nativa 1280×720 en TH13.5/TH14.5', () => {
  const th145 = displayModesFor('th145');
  assert.deepEqual(th145.map((m) => m.id), ['fullscreen_fsr', 'fullscreen_int', 'window_1280']);
  assert.equal(th145[2].label, 'Ventana 1280×720');
  assert.equal(displayModesFor('th12').length, 5);
  assert.equal(displayModesFor('th12')[2].label, 'Ventana 1280×960');

  // Un modo guardado que el juego no ofrece se muestra como su equivalente.
  assert.equal(resolveDisplayModeOption('th145', 'window_640'), 'window_1280');
  assert.equal(resolveDisplayModeOption('th145', 'window_960'), 'window_1280');
  assert.equal(resolveDisplayModeOption('th145', 'fullscreen_int'), 'fullscreen_int');
  assert.equal(resolveDisplayModeOption('th12', 'window_640'), 'window_640');
  assert.ok(supportedConfigFields('th145').note?.includes('1280×720'));
  // TH13.5 comparte el escritor de window_mode (QA 2026-12-06).
  assert.deepEqual(displayModesFor('th135').map((m) => m.id), ['fullscreen_fsr', 'fullscreen_int', 'window_1280']);
  assert.ok(supportedConfigFields('th135').note?.includes('1280×720'));
});

test('supportedConfigFields refleja los escritores reales de config.rs', () => {
  // Sin escritor de .cfg: TH09 y los de lucha solo aplican pantalla e idioma.
  for (const id of ['th09', 'th075', 'th105', 'th123', 'th135', 'th145', 'th155', 'th175']) {
    const f = supportedConfigFields(id);
    assert.equal(f.displayMode, true, id);
    assert.equal(f.language, true, id);
    assert.equal(f.bgmVolume || f.seVolume || f.padDeadzone || f.color32 || f.fps60Lock, false, id);
    assert.ok(f.note, id);
  }
  // PC-98 no usa THCrap: tampoco idioma.
  assert.equal(supportedConfigFields('th01').language, false);

  const th06 = supportedConfigFields('th06');
  assert.equal(th06.bgmVolume, false);
  assert.equal(th06.seVolume, false);
  assert.equal(th06.color32 && th06.fps60Lock && th06.padDeadzone, true);

  for (const id of ['th07', 'th08']) {
    const f = supportedConfigFields(id);
    assert.equal(f.padDeadzone, true);
    assert.equal(f.bgmVolume || f.seVolume || f.color32, false);
  }

  for (const id of ['th13', 'th14', 'th143', 'th15', 'th16', 'th165', 'th17', 'th18', 'th185', 'th19']) {
    const f = supportedConfigFields(id);
    assert.equal(f.color32, false, id);
    assert.equal(f.bgmVolume && f.seVolume && f.fps60Lock, true, id);
  }

  const th12 = supportedConfigFields('th12');
  assert.equal(th12.note, null);
  assert.equal(th12.color32 && th12.bgmVolume && th12.seVolume && th12.padDeadzone && th12.fps60Lock, true);
});
