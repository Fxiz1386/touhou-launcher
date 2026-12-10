// Lógica pura del probador de mando (mapeo «standard» de la Gamepad API).
//
// Índices estándar: 0 A, 1 B, 2 X, 3 Y, 4 LB, 5 RB, 6 LT, 7 RT, 8 Select,
// 9 Start, 10 stick izq. (pulsado), 11 stick der., 12–15 cruceta
// (arriba, abajo, izquierda, derecha), 16 Guía/Home. Ejes 0–1 stick izq.,
// 2–3 stick der.

export type PadFamily = 'xbox' | 'playstation' | 'nintendo' | 'generic';

export const BTN = {
  south: 0,
  east: 1,
  west: 2,
  north: 3,
  lb: 4,
  rb: 5,
  lt: 6,
  rt: 7,
  select: 8,
  start: 9,
  ls: 10,
  rs: 11,
  up: 12,
  down: 13,
  left: 14,
  right: 15,
  home: 16,
} as const;

/** Familia por el identificador que da el navegador (nombre / vendor). */
export function padFamily(id: string): PadFamily {
  const s = id.toLowerCase();
  if (/sony|dualsense|dualshock|playstation|054c/.test(s)) return 'playstation';
  if (/nintendo|pro controller|joy-con|057e/.test(s)) return 'nintendo';
  if (/xbox|x-box|microsoft|045e|xinput/.test(s)) return 'xbox';
  return 'generic';
}

const LABELS: Record<PadFamily, Record<number, string>> = {
  xbox: { 0: 'A', 1: 'B', 2: 'X', 3: 'Y', 4: 'LB', 5: 'RB', 6: 'LT', 7: 'RT', 8: 'View', 9: 'Menu', 16: 'Xbox' },
  playstation: { 0: '✕', 1: '○', 2: '□', 3: '△', 4: 'L1', 5: 'R1', 6: 'L2', 7: 'R2', 8: 'Create', 9: 'Options', 16: 'PS' },
  // Nintendo invierte A/B y X/Y respecto a Xbox en la posición física.
  nintendo: { 0: 'B', 1: 'A', 2: 'Y', 3: 'X', 4: 'L', 5: 'R', 6: 'ZL', 7: 'ZR', 8: '−', 9: '+', 16: 'Home' },
  generic: { 0: '1', 1: '2', 2: '3', 3: '4', 4: 'L1', 5: 'R1', 6: 'L2', 7: 'R2', 8: 'Select', 9: 'Start', 16: 'Home' },
};

export function buttonLabel(family: PadFamily, index: number): string {
  return LABELS[family][index] ?? `B${index}`;
}

/** Nombre corto del mando sin los ids USB que añade Chromium. */
export function padDisplayName(id: string): string {
  const cleaned = id.replace(/\s*\((?:STANDARD GAMEPAD\s*)?Vendor:.*\)\s*$/i, '').replace(/\s*\(.*\)\s*$/, '').trim();
  return cleaned || id;
}

export interface PadState {
  /** Valor 0–1 por botón (los gatillos son analógicos). */
  buttons: number[];
  axes: number[];
}

const DEADZONE = 0.25;

export function isPressed(state: PadState, index: number): boolean {
  return (state.buttons[index] ?? 0) > 0.5;
}

/** Stick con zona muerta: (x, y) en −1..1 o 0 si está en reposo. */
export function stick(state: PadState, which: 'left' | 'right'): { x: number; y: number } {
  const i = which === 'left' ? 0 : 2;
  const x = state.axes[i] ?? 0;
  const y = state.axes[i + 1] ?? 0;
  return Math.hypot(x, y) < DEADZONE ? { x: 0, y: 0 } : { x, y };
}

/** Acciones del launcher activas ahora (para iluminar el mapa). */
export function activeActions(state: PadState): { navigate: boolean; play: boolean; close: boolean } {
  const ls = stick(state, 'left');
  const navigate =
    [BTN.up, BTN.down, BTN.left, BTN.right].some((b) => isPressed(state, b)) || Math.abs(ls.x) > 0.5 || Math.abs(ls.y) > 0.5;
  return { navigate, play: isPressed(state, BTN.south), close: isPressed(state, BTN.east) };
}

/** Clave para repintar solo cuando algo cambia (redondeada para no repintar por ruido). */
export function stateKey(state: PadState): string {
  return [...state.buttons.map((v) => (v > 0.05 ? Math.round(v * 10) : 0)), '|', ...state.axes.map((v) => Math.round(v * 10))].join(',');
}
