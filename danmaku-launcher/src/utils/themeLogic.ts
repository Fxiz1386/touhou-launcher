/**
 * Temas de la interfaz: Oscuro (principal, por defecto) y Claro (alternativa,
 * paleta ZUN Pastel). Se eligen a mano; no hay cambio automático por hora.
 */
export type ThemeMode = 'dark' | 'light';

/** Con dos temas manuales, el tema efectivo es siempre el elegido. */
export type EffectiveTheme = ThemeMode;

export const DEFAULT_THEME: ThemeMode = 'dark';

/** Clave de localStorage (heredada; no renombrar o se pierde la preferencia). */
export const THEME_STORAGE_KEY = 'danmaku_theme_mode';

export interface ThemeConfig {
  id: ThemeMode;
  name: string;
  description: string;
  icon: 'sun' | 'moon';
  previewColors: string[]; // 3-4 hex swatches
}

export const THEME_OPTIONS: ThemeConfig[] = [
  {
    id: 'dark',
    name: 'Oscuro · Noche Escarlata',
    description: 'Tema principal. Contraste profundo estilo Gensokyo nocturno, cómodo en sesiones largas.',
    icon: 'moon',
    previewColors: ['#0d0c13', '#171523', '#e11d48', '#38bdf8'],
  },
  {
    id: 'light',
    name: 'Claro · ZUN Pastel',
    description: 'Inspirado en los libros de arte de ZUN y las portadas de CD: pergamino crema, sakura suave y jade.',
    icon: 'sun',
    previewColors: ['#fbf8f3', '#f3ede2', '#e11d48', '#10b981'],
  },
];

/**
 * Lee la preferencia guardada y migra los valores de versiones anteriores:
 * 'auto' (cambio por hora) pasa al tema por defecto, y los dos temas claros
 * antiguos ('zun_pastel' y el 'light' blanco/azul) se unifican en 'light'.
 */
export function parseStoredThemeMode(stored: string | null | undefined): ThemeMode {
  switch (stored) {
    case 'dark':
      return 'dark';
    case 'light':
    case 'zun_pastel':
      return 'light';
    default:
      return DEFAULT_THEME;
  }
}

export function resolveEffectiveTheme(mode: ThemeMode): EffectiveTheme {
  return mode;
}
