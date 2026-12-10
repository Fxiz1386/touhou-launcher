import { useCallback, useEffect, useState } from 'react';
import { DANMAKU_MODE_ORDER, type DanmakuMode } from '../components/DanmakuCanvas.tsx';
import type { LauncherPreferences, PreferenceKey, PreferencesSnapshot } from '../types/touhou.ts';
import { parseStoredThemeMode, resolveEffectiveTheme, THEME_STORAGE_KEY, type ThemeMode } from '../utils/themeLogic.ts';

const DANMAKU_STORAGE_KEY = 'danmaku_background_mode';
const FONT_STORAGE_KEY = 'tl_font';
const TEXT_SCALE_STORAGE_KEY = 'tl_text_scale';
const TEXT_SCALES: LauncherPreferences['textScale'][] = [0.9, 1, 1.15, 1.3];

const DEFAULTS: LauncherPreferences = {
  theme: 'dark',
  background: 'sakura',
  minimizeOnPlay: true,
  discordPresence: true,
  checkUpdates: true,
  font: 'default',
  textScale: 1,
};

function readLocal(): Pick<LauncherPreferences, 'theme' | 'background' | 'font' | 'textScale'> {
  let theme: ThemeMode = DEFAULTS.theme;
  let background: DanmakuMode = DEFAULTS.background;
  let font: LauncherPreferences['font'] = DEFAULTS.font;
  let textScale: LauncherPreferences['textScale'] = DEFAULTS.textScale;
  try {
    theme = parseStoredThemeMode(localStorage.getItem(THEME_STORAGE_KEY));
    const bg = localStorage.getItem(DANMAKU_STORAGE_KEY) as DanmakuMode | null;
    if (bg && DANMAKU_MODE_ORDER.includes(bg)) background = bg;
    if (localStorage.getItem(FONT_STORAGE_KEY) === 'dyslexic') font = 'dyslexic';
    const scale = Number(localStorage.getItem(TEXT_SCALE_STORAGE_KEY));
    if ((TEXT_SCALES as number[]).includes(scale)) textScale = scale as LauncherPreferences['textScale'];
  } catch {
    // Sin almacenamiento: valores por defecto.
  }
  return { theme, background, font, textScale };
}

/** Copia rápida para pintar el tema al instante en el próximo arranque. */
function writeLocal(values: LauncherPreferences) {
  try {
    localStorage.setItem(THEME_STORAGE_KEY, values.theme);
    localStorage.setItem(DANMAKU_STORAGE_KEY, values.background);
    localStorage.setItem(FONT_STORAGE_KEY, values.font);
    localStorage.setItem(TEXT_SCALE_STORAGE_KEY, String(values.textScale));
  } catch {
    // Sin almacenamiento: no pasa nada, la fuente de verdad es preferences.json.
  }
}

/**
 * Preferencias del launcher. La fuente de verdad es el proceso principal
 * (userData/preferences.json); localStorage solo sirve para pintar el tema sin
 * parpadeo al arrancar y como origen de la migración única.
 */
export function usePreferences() {
  const [snapshot, setSnapshot] = useState<PreferencesSnapshot>(() => ({
    values: { ...DEFAULTS, ...readLocal() },
    locked: {},
  }));

  useEffect(() => {
    const api = window.danmakuAPI;
    const getPreferences = api?.getPreferences;
    if (!api || !getPreferences) return;
    let cancelled = false;
    (async () => {
      let snap = await getPreferences();
      // Migración única: lo elegido antes en esta máquina se conserva.
      const missing = (['theme', 'background'] as const).filter((k) => !(k in (snap.stored ?? {})));
      if (missing.length && api.importPreferences) {
        const local = readLocal();
        snap = await api.importPreferences(Object.fromEntries(missing.map((k) => [k, local[k]])));
      }
      if (!cancelled) setSnapshot({ values: snap.values, locked: snap.locked });
    })().catch(() => {});
    const unsubscribe = api.onPreferencesChanged?.((snap) => setSnapshot({ values: snap.values, locked: snap.locked }));
    return () => {
      cancelled = true;
      unsubscribe?.();
    };
  }, []);

  useEffect(() => writeLocal(snapshot.values), [snapshot.values]);

  // El tema también se refleja en <html> (estilos globales y barras del sistema).
  const effective = resolveEffectiveTheme(snapshot.values.theme);
  useEffect(() => {
    document.documentElement.setAttribute('data-theme', effective);
    document.documentElement.classList.toggle('dark', effective === 'dark');
  }, [effective]);

  // Accesibilidad: fuente y tamaño del texto en <html> (tokens de index.css).
  const { font, textScale } = snapshot.values;
  useEffect(() => {
    const root = document.documentElement;
    if (font === 'dyslexic') root.dataset.font = 'dyslexic';
    else delete root.dataset.font;
    root.style.setProperty('--tk-text-scale', String(textScale));
    if (textScale >= 1.15) root.dataset.textLarge = '';
    else delete root.dataset.textLarge;
  }, [font, textScale]);

  /** Cambia una preferencia (al instante en la UI; el principal la valida y guarda). */
  const set = useCallback(<K extends PreferenceKey>(key: K, value: LauncherPreferences[K]) => {
    setSnapshot((prev) => (prev.locked[key] ? prev : { ...prev, values: { ...prev.values, [key]: value } }));
    window.danmakuAPI
      ?.setPreference?.(key, value)
      .then((res) => {
        // Si el principal la rechaza, se vuelve a su valor real.
        if (!res.success) setSnapshot({ values: res.values, locked: res.locked });
      })
      .catch(() => {});
  }, []);

  const themeMode = snapshot.values.theme;
  const danmakuMode = snapshot.values.background;
  return {
    values: snapshot.values,
    locked: snapshot.locked,
    set,
    themeMode,
    effectiveTheme: resolveEffectiveTheme(themeMode),
    setThemeMode: (mode: ThemeMode) => set('theme', mode),
    danmakuMode,
    setDanmakuMode: (mode: DanmakuMode) => set('background', mode),
    cycleDanmakuMode: () =>
      set('background', DANMAKU_MODE_ORDER[(DANMAKU_MODE_ORDER.indexOf(danmakuMode) + 1) % DANMAKU_MODE_ORDER.length]),
  };
}
