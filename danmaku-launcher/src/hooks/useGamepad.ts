import { useState, useEffect, useRef } from 'react';

interface UseGamepadOptions {
  onNavigateNext?: () => void;
  onNavigatePrev?: () => void;
  onSelect?: () => void;
  onBack?: () => void;
  /**
   * false mientras hay un juego en marcha: el mando es del juego, no del
   * launcher (antes la cruceta movía la biblioteca por detrás de la partida).
   */
  enabled?: boolean;
}

/**
 * Navegación con mando. El sondeo (requestAnimationFrame) solo corre cuando
 * hay un mando conectado, la ventana tiene el foco y `enabled` es true; en
 * reposo no consume nada.
 */
export function useGamepad(options: UseGamepadOptions = {}) {
  const [gamepadConnected, setGamepadConnected] = useState(false);
  const [gamepadName, setGamepadName] = useState<string>('');
  const [windowFocused, setWindowFocused] = useState(() =>
    typeof document === 'undefined' ? true : document.hasFocus()
  );
  const lastButtonStateRef = useRef<Record<number, boolean>>({});
  const lastAxisTimeRef = useRef<number>(0);

  // Las callbacks cambian en cada render: se leen desde una ref para no
  // reiniciar el bucle de sondeo cada vez.
  const optionsRef = useRef(options);
  optionsRef.current = options;
  const enabled = options.enabled ?? true;

  // Conexión/desconexión y foco de la ventana (solo eventos, sin sondeo).
  useEffect(() => {
    const refreshConnected = () => {
      const pads = navigator.getGamepads ? navigator.getGamepads() : [];
      const firstPad = Array.from(pads).find((p) => p !== null);
      setGamepadConnected(Boolean(firstPad));
      setGamepadName(firstPad ? firstPad.id : '');
    };
    const handleFocus = () => setWindowFocused(true);
    const handleBlur = () => setWindowFocused(false);

    window.addEventListener('gamepadconnected', refreshConnected);
    window.addEventListener('gamepaddisconnected', refreshConnected);
    window.addEventListener('focus', handleFocus);
    window.addEventListener('blur', handleBlur);
    refreshConnected();

    return () => {
      window.removeEventListener('gamepadconnected', refreshConnected);
      window.removeEventListener('gamepaddisconnected', refreshConnected);
      window.removeEventListener('focus', handleFocus);
      window.removeEventListener('blur', handleBlur);
    };
  }, []);

  const shouldPoll = gamepadConnected && windowFocused && enabled;

  useEffect(() => {
    if (!shouldPoll) return;

    // Al (re)activar, el estado actual de los botones cuenta como «ya pulsado»:
    // la A con la que se cerró el juego no relanza nada al volver.
    const prime = () => {
      const pad = Array.from(navigator.getGamepads ? navigator.getGamepads() : []).find((p) => p !== null);
      lastButtonStateRef.current = {};
      pad?.buttons.forEach((b, idx) => {
        lastButtonStateRef.current[idx] = b.pressed;
      });
      lastAxisTimeRef.current = Date.now();
    };
    prime();

    let rafId: number;
    const pollGamepad = () => {
      const pads = navigator.getGamepads ? navigator.getGamepads() : [];
      const pad = Array.from(pads).find((p) => p !== null);
      const opts = optionsRef.current;

      if (pad) {
        const now = Date.now();

        // Check D-Pad or Left Stick
        const axisX = pad.axes[0] || 0;
        const axisY = pad.axes[1] || 0;
        const dpadDown = pad.buttons[13]?.pressed;
        const dpadUp = pad.buttons[12]?.pressed;
        const dpadLeft = pad.buttons[14]?.pressed;
        const dpadRight = pad.buttons[15]?.pressed;

        if (now - lastAxisTimeRef.current > 200) {
          if (axisX > 0.5 || axisY > 0.5 || dpadDown || dpadRight) {
            opts.onNavigateNext?.();
            lastAxisTimeRef.current = now;
          } else if (axisX < -0.5 || axisY < -0.5 || dpadUp || dpadLeft) {
            opts.onNavigatePrev?.();
            lastAxisTimeRef.current = now;
          }
        }

        // Button 0 (A / Cross) -> Select
        if (pad.buttons[0]?.pressed && !lastButtonStateRef.current[0]) {
          opts.onSelect?.();
        }
        // Button 1 (B / Circle) -> Back
        if (pad.buttons[1]?.pressed && !lastButtonStateRef.current[1]) {
          opts.onBack?.();
        }

        // Store state
        pad.buttons.forEach((b, idx) => {
          lastButtonStateRef.current[idx] = b.pressed;
        });
      }

      rafId = requestAnimationFrame(pollGamepad);
    };

    rafId = requestAnimationFrame(pollGamepad);
    return () => cancelAnimationFrame(rafId);
  }, [shouldPoll]);

  return { gamepadConnected, gamepadName };
}
