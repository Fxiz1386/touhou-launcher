import { useEffect, useRef, useState } from 'react';
import { Gamepad2 } from 'lucide-react';
import {
  activeActions,
  BTN,
  buttonLabel,
  isPressed,
  padDisplayName,
  padFamily,
  stateKey,
  stick,
  type PadFamily,
  type PadState,
} from '../utils/gamepadView.ts';

interface Live {
  id: string;
  mapping: string;
  state: PadState;
}

/**
 * Lee el primer mando conectado en cada fotograma (requestAnimationFrame)
 * mientras el componente está montado; solo repinta si algo cambia.
 */
function useLivePad(): Live | null {
  const [live, setLive] = useState<Live | null>(null);
  const lastKey = useRef('');
  useEffect(() => {
    let raf = 0;
    const tick = () => {
      const pad = Array.from(navigator.getGamepads?.() ?? []).find((p): p is Gamepad => p !== null);
      if (!pad) {
        if (lastKey.current !== 'none') {
          lastKey.current = 'none';
          setLive(null);
        }
      } else {
        const state: PadState = { buttons: pad.buttons.map((b) => b.value), axes: [...pad.axes] };
        const key = `${pad.id}#${stateKey(state)}`;
        if (key !== lastKey.current) {
          lastKey.current = key;
          setLive({ id: pad.id, mapping: pad.mapping, state });
        }
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, []);
  return live;
}

const ON = 'border-rose-400 bg-rose-500 text-white shadow-[0_0_12px_rgba(244,63,94,0.55)]';
const OFF = 'border-line bg-raised text-ink-2';

function Btn({ label, on, round = false, wide = false }: { label: string; on: boolean; round?: boolean; wide?: boolean }) {
  return (
    <span
      className={`inline-flex h-7 items-center justify-center border font-mono text-xs font-semibold transition-all duration-75 ${
        round ? 'w-7 rounded-full' : wide ? 'min-w-[3.25rem] rounded-md px-1.5' : 'w-7 rounded-md'
      } ${on ? `${ON} translate-y-px` : OFF}`}
    >
      {label}
    </span>
  );
}

function Trigger({ label, value }: { label: string; value: number }) {
  return (
    <span className="flex items-center gap-1.5">
      <span className={`w-7 text-center font-mono text-xs ${value > 0.05 ? 'text-rose-300' : 'text-muted'}`}>{label}</span>
      <span className="h-2 w-12 overflow-hidden rounded-full bg-raised" aria-hidden="true">
        <span className="block h-full rounded-full bg-chart" style={{ width: `${Math.round(value * 100)}%` }} />
      </span>
    </span>
  );
}

function Stick({ x, y, pressed, label }: { x: number; y: number; pressed: boolean; label: string }) {
  return (
    <span
      className={`relative inline-block h-14 w-14 rounded-full border-2 ${pressed ? 'border-rose-400' : 'border-line-strong'} bg-page/60`}
      title={label}
    >
      <span
        className={`absolute left-1/2 top-1/2 h-5 w-5 rounded-full transition-transform duration-75 ${
          pressed || x !== 0 || y !== 0 ? 'bg-rose-500' : 'bg-raised-2'
        }`}
        style={{ transform: `translate(calc(-50% + ${x * 16}px), calc(-50% + ${y * 16}px))` }}
      />
    </span>
  );
}

function Dpad({ s }: { s: PadState }) {
  return (
    <span className="inline-grid grid-cols-3 gap-0.5">
      <span />
      <Btn label="↑" on={isPressed(s, BTN.up)} />
      <span />
      <Btn label="←" on={isPressed(s, BTN.left)} />
      <span />
      <Btn label="→" on={isPressed(s, BTN.right)} />
      <span />
      <Btn label="↓" on={isPressed(s, BTN.down)} />
      <span />
    </span>
  );
}

function Face({ s, f }: { s: PadState; f: PadFamily }) {
  return (
    <span className="inline-grid grid-cols-3 gap-0.5">
      <span />
      <Btn round label={buttonLabel(f, BTN.north)} on={isPressed(s, BTN.north)} />
      <span />
      <Btn round label={buttonLabel(f, BTN.west)} on={isPressed(s, BTN.west)} />
      <span />
      <Btn round label={buttonLabel(f, BTN.east)} on={isPressed(s, BTN.east)} />
      <span />
      <Btn round label={buttonLabel(f, BTN.south)} on={isPressed(s, BTN.south)} />
      <span />
    </span>
  );
}

/** Mando dibujado que se ilumina en vivo, y el mapa del launcher. */
export default function GamepadTester() {
  const live = useLivePad();
  const idle: PadState = { buttons: [], axes: [] };
  const s = live?.state ?? idle;
  const f = live ? padFamily(live.id) : 'xbox';
  const ls = stick(s, 'left');
  const rs = stick(s, 'right');
  const actions = activeActions(s);

  return (
    <div className="space-y-3">
      <div
        className={`flex items-center gap-2.5 rounded-xl border px-4 py-3 text-xs ${
          live ? 'border-emerald-500/40 bg-emerald-950/30' : 'border-line bg-page/50'
        }`}
        aria-live="polite"
      >
        <Gamepad2 className={`h-4 w-4 shrink-0 ${live ? 'text-emerald-400' : 'text-muted'}`} />
        <div className="min-w-0">
          <div className="font-medium text-ink-2">{live ? padDisplayName(live.id) : 'Ningún mando detectado todavía'}</div>
          <div className="text-muted">
            {live
              ? live.mapping === 'standard'
                ? 'Pulsa botones o mueve los sticks para probarlo.'
                : 'Mapeo no estándar: los botones pueden no coincidir con el dibujo.'
              : 'Si ya está conectado, pulsa cualquier botón: por privacidad, el sistema no lo muestra hasta entonces.'}
          </div>
        </div>
      </div>

      <div className={`rounded-2xl border border-line bg-page/40 p-4 ${live ? '' : 'opacity-50'}`} aria-hidden={!live}>
        <div className="flex items-center justify-between">
          <span className="flex items-center gap-2">
            <Trigger label={buttonLabel(f, BTN.lt)} value={s.buttons[BTN.lt] ?? 0} />
            <Btn wide label={buttonLabel(f, BTN.lb)} on={isPressed(s, BTN.lb)} />
          </span>
          <span className="flex items-center gap-2">
            <Btn wide label={buttonLabel(f, BTN.rb)} on={isPressed(s, BTN.rb)} />
            <Trigger label={buttonLabel(f, BTN.rt)} value={s.buttons[BTN.rt] ?? 0} />
          </span>
        </div>
        <div className="mt-4 grid grid-cols-[auto_1fr_auto] items-center gap-4">
          <span className="flex flex-col items-center gap-3">
            <Stick label="Stick izquierdo" x={ls.x} y={ls.y} pressed={isPressed(s, BTN.ls)} />
            <Dpad s={s} />
          </span>
          <span className="flex items-center justify-center gap-1.5">
            <Btn wide label={buttonLabel(f, BTN.select)} on={isPressed(s, BTN.select)} />
            <Btn wide label={buttonLabel(f, BTN.home)} on={isPressed(s, BTN.home)} />
            <Btn wide label={buttonLabel(f, BTN.start)} on={isPressed(s, BTN.start)} />
          </span>
          <span className="flex flex-col items-center gap-3">
            <Face s={s} f={f} />
            <Stick label="Stick derecho" x={rs.x} y={rs.y} pressed={isPressed(s, BTN.rs)} />
          </span>
        </div>
      </div>

      <div className="divide-y divide-line/80 rounded-xl border border-line bg-page/50 text-xs text-ink-soft">
        {(
          [
            ['Navegar entre juegos', 'Cruceta / stick izquierdo', actions.navigate],
            ['Jugar el seleccionado', buttonLabel(f, BTN.south), actions.play],
            ['Cerrar ventana', `${buttonLabel(f, BTN.east)} (aquí no, para poder probarlo) · Esc`, actions.close],
          ] as const
        ).map(([what, keys, on]) => (
          <div key={what} className={`flex items-center justify-between gap-3 px-3 py-2 transition-colors ${on ? 'bg-rose-600/15' : ''}`}>
            <span className={on ? 'font-semibold text-rose-400' : ''}>{what}</span>
            <span className="rounded bg-raised px-2 py-0.5 font-mono text-ink-2">{keys}</span>
          </div>
        ))}
      </div>
    </div>
  );
}
