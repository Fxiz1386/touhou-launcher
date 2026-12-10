// Lógica pura de los modales: solo uno abierto a la vez y reglas de cierre.

export type ModalId = 'zip' | 'bundle' | 'logs' | 'gamepad' | 'theme' | 'doctor';

export interface CloseContext {
  /** Importación del bundle en curso: su modal no se puede cerrar. */
  bundleBusy: boolean;
}

/** ¿Se puede cerrar el modal abierto ahora mismo? */
export function canCloseModal(current: ModalId | null, ctx: CloseContext): boolean {
  if (current === null) return false;
  return !(current === 'bundle' && ctx.bundleBusy);
}

/** Formato mm:ss del tiempo de partida. */
export function formatTimer(totalSeconds: number): string {
  const s = Math.max(0, Math.floor(totalSeconds));
  const mins = Math.floor(s / 60);
  const secs = s % 60;
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
}
