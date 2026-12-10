import { useEffect, useMemo, useState } from 'react';
import { Info, Keyboard } from 'lucide-react';
import type { GameControlsInfo } from '../types/touhou.ts';
import { isNoteRow, labelForCode, parseKeys, rowIsActive, type KeyGroup } from '../utils/controlKeys.ts';

/**
 * Teclas que se están pulsando ahora mismo. Solo escucha eventos de teclado
 * mientras el panel está montado (sin sondeo ni temporizadores) y solo
 * actualiza el estado cuando el conjunto cambia, así que no compite con nada.
 */
function usePressedKeys(): ReadonlySet<string> {
  const [pressed, setPressed] = useState<ReadonlySet<string>>(() => new Set());

  useEffect(() => {
    const update = (label: string, down: boolean) =>
      setPressed((prev) => {
        if (prev.has(label) === down) return prev;
        const next = new Set(prev);
        if (down) next.add(label);
        else next.delete(label);
        return next;
      });
    const onDown = (e: KeyboardEvent) => {
      if (e.repeat) return;
      const label = labelForCode(e.code);
      if (label) update(label, true);
    };
    const onUp = (e: KeyboardEvent) => {
      const label = labelForCode(e.code);
      if (label) update(label, false);
    };
    // Al perder el foco no llega el keyup: se sueltan todas.
    const clear = () => setPressed((prev) => (prev.size === 0 ? prev : new Set()));
    window.addEventListener('keydown', onDown);
    window.addEventListener('keyup', onUp);
    window.addEventListener('blur', clear);
    return () => {
      window.removeEventListener('keydown', onDown);
      window.removeEventListener('keyup', onUp);
      window.removeEventListener('blur', clear);
    };
  }, []);

  return pressed;
}

function KeyCap({ label, active }: { label: string; active: boolean }) {
  const wide = label.length > 1 && !['↑', '↓', '←', '→'].includes(label);
  return (
    <kbd
      className={`inline-flex h-7 items-center justify-center rounded-md border font-mono text-[11px] font-semibold transition-all duration-75 ${
        wide ? 'min-w-[3rem] px-2' : 'w-7'
      } ${
        active
          ? 'translate-y-px border-rose-400 bg-rose-500 text-white shadow-[0_0_12px_rgba(244,63,94,0.55)]'
          : 'border-neutral-800 bg-neutral-800 text-neutral-200 shadow-[0_2px_0_rgba(0,0,0,0.45)]'
      }`}
    >
      {label}
    </kbd>
  );
}

const CROSS_ORDERS = [
  ['W', 'A', 'S', 'D'],
  ['↑', '←', '↓', '→'],
];

/** W/A/S/D y las flechas se dibujan en cruz, como en el teclado. */
function isCross(group: KeyGroup): boolean {
  return CROSS_ORDERS.some((order) => order.length === group.length && order.every((k, i) => group[i] === k));
}

function KeyGroupView({ group, pressed }: { group: KeyGroup; pressed: ReadonlySet<string> }) {
  if (isCross(group)) {
    const [up, left, down, right] = group;
    return (
      <span className="inline-grid grid-cols-3 gap-1">
        <span />
        <KeyCap label={up} active={pressed.has(up)} />
        <span />
        <KeyCap label={left} active={pressed.has(left)} />
        <KeyCap label={down} active={pressed.has(down)} />
        <KeyCap label={right} active={pressed.has(right)} />
      </span>
    );
  }
  return (
    <span className="inline-flex flex-wrap items-center gap-1">
      {group.map((k) => (
        <KeyCap key={k} label={k} active={pressed.has(k)} />
      ))}
    </span>
  );
}

function KeysView({ text, pressed }: { text: string; pressed: ReadonlySet<string> }) {
  const parsed = useMemo(() => parseKeys(text), [text]);
  if (parsed.groups.length === 0) {
    return <span className="font-mono text-neutral-200">{text}</span>;
  }
  return (
    <span className="flex flex-col gap-1">
      <span className="flex flex-wrap items-center gap-2">
        {parsed.groups.map((g, i) => (
          <span key={i} className="flex items-center gap-2">
            {i > 0 && <span className="text-[11px] text-neutral-500">o</span>}
            <KeyGroupView group={g} pressed={pressed} />
          </span>
        ))}
      </span>
      {parsed.hint && <span className="text-[11px] text-neutral-500">{parsed.hint}</span>}
    </span>
  );
}

export default function ControlsPanel({ controls }: { controls: GameControlsInfo }) {
  const pressed = usePressedKeys();
  const rows = [{ name: 'Movimiento', keys: controls.movement }, ...controls.actions];
  const keyRows = rows.filter((r) => !isNoteRow(r.name));
  const notes = rows.filter((r) => isNoteRow(r.name));

  return (
    <section className="rounded-xl border border-neutral-800 bg-neutral-900/70 p-5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h3 className="text-xs font-mono font-semibold uppercase text-rose-400 tracking-wider">Controles</h3>
        <span className="flex items-center gap-1.5 text-[11px] text-neutral-500">
          <Keyboard className="h-3.5 w-3.5" />
          Pulsa una tecla para probarla
        </span>
      </div>

      <dl className="mt-3 space-y-2.5 text-xs">
        {keyRows.map((row) => {
          const active = rowIsActive(parseKeys(row.keys), pressed);
          return (
            <div key={row.name} className="flex items-center gap-3">
              <dt
                className={`w-32 shrink-0 transition-colors ${
                  active ? 'font-semibold text-rose-400' : 'text-neutral-400'
                }`}
              >
                {row.name}
              </dt>
              <dd>
                <KeysView text={row.keys} pressed={pressed} />
              </dd>
            </div>
          );
        })}
      </dl>

      {notes.map((n, i) => (
        <p key={i} className="mt-3 flex gap-2 text-[11px] leading-relaxed text-neutral-400">
          <Info className="mt-0.5 h-3.5 w-3.5 shrink-0 text-rose-400" />
          {n.keys}
        </p>
      ))}
    </section>
  );
}
