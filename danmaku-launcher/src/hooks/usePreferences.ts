import { useEffect, useState } from 'react';
import { DANMAKU_MODE_ORDER, type DanmakuMode } from '../components/DanmakuCanvas.tsx';
import {
  parseStoredThemeMode,
  resolveEffectiveTheme,
  THEME_STORAGE_KEY,
  type EffectiveTheme,
  type ThemeMode,
} from '../utils/themeLogic.ts';

const DANMAKU_STORAGE_KEY = 'danmaku_background_mode';

/** Tema Oscuro/Claro elegido a mano; se guarda y se refleja en <html>. */
export function useTheme() {
  const [themeMode, setThemeMode] = useState<ThemeMode>(() => {
    try {
      return parseStoredThemeMode(localStorage.getItem(THEME_STORAGE_KEY));
    } catch {
      return parseStoredThemeMode(null);
    }
  });
  const effectiveTheme: EffectiveTheme = resolveEffectiveTheme(themeMode);

  useEffect(() => {
    try {
      localStorage.setItem(THEME_STORAGE_KEY, themeMode);
    } catch {
      // Sin almacenamiento: el tema vale solo para esta sesión.
    }
    document.documentElement.setAttribute('data-theme', effectiveTheme);
    document.documentElement.classList.toggle('dark', effectiveTheme === 'dark');
  }, [themeMode, effectiveTheme]);

  return { themeMode, setThemeMode, effectiveTheme };
}

/** Modo del fondo animado, con ciclo entre los modos disponibles. */
export function useDanmakuMode() {
  const [danmakuMode, setDanmakuMode] = useState<DanmakuMode>(() => {
    try {
      const saved = localStorage.getItem(DANMAKU_STORAGE_KEY) as DanmakuMode | null;
      return saved && DANMAKU_MODE_ORDER.includes(saved) ? saved : 'sakura';
    } catch {
      return 'sakura';
    }
  });

  useEffect(() => {
    try {
      localStorage.setItem(DANMAKU_STORAGE_KEY, danmakuMode);
    } catch {
      // Sin almacenamiento: el modo vale solo para esta sesión.
    }
  }, [danmakuMode]);

  const cycleDanmakuMode = () =>
    setDanmakuMode((m) => DANMAKU_MODE_ORDER[(DANMAKU_MODE_ORDER.indexOf(m) + 1) % DANMAKU_MODE_ORDER.length]);

  return { danmakuMode, cycleDanmakuMode };
}
