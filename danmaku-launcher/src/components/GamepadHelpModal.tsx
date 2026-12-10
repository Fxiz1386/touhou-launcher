import { Gamepad2, Keyboard, X, CheckCircle2 } from 'lucide-react';

interface GamepadHelpModalProps {
  isOpen: boolean;
  onClose: () => void;
  gamepadConnected: boolean;
  gamepadName?: string;
}

export default function GamepadHelpModal({
  isOpen,
  onClose,
  gamepadConnected,
  gamepadName,
}: GamepadHelpModalProps) {
  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/85 p-4 backdrop-blur-md">
      <div className="relative w-full max-w-lg rounded-2xl border border-line bg-surface shadow-2xl overflow-hidden">
        {/* Header */}
        <div className="flex items-center justify-between border-b border-line px-6 py-4 bg-page/80">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-emerald-600/20 text-emerald-400">
              <Gamepad2 className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-ink">
                Navegación con Mando & Teclado
              </h3>
              <p className="text-[11px] text-muted">
                Atajos disponibles en la biblioteca
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="rounded-lg p-1.5 text-muted hover:bg-raised hover:text-ink"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Content */}
        <div className="p-6 space-y-5 text-xs">
          {/* Gamepad connection status */}
          <div
            className={`flex items-center justify-between rounded-xl p-3.5 border ${
              gamepadConnected
                ? 'border-emerald-500/40 bg-emerald-950/30 text-emerald-300'
                : 'border-line bg-page text-muted'
            }`}
          >
            <div className="flex items-center gap-2.5">
              <Gamepad2 className="h-4 w-4 text-emerald-400" />
              <div>
                <p className="font-semibold text-ink-2">
                  {gamepadConnected ? 'Mando Detectado' : 'Sin Mando Detectado'}
                </p>
                <p className="text-[11px] text-muted font-mono">
                  {gamepadName || 'Conecta un mando USB o Bluetooth (Xbox / DualSense / Steam Deck)'}
                </p>
              </div>
            </div>
            {gamepadConnected && <CheckCircle2 className="h-4 w-4 text-emerald-400 shrink-0" />}
          </div>

          {/* Mappings */}
          <div className="space-y-3">
            <h4 className="font-semibold text-ink-2 flex items-center gap-2">
              <Gamepad2 className="h-3.5 w-3.5 text-rose-400" />
              Controles en el Launcher
            </h4>
            {/* Solo los controles implementados en useGamepad.ts y el keydown de App.tsx. */}
            <div className="divide-y divide-line/80 rounded-xl border border-line bg-page/80 text-ink-soft">
              <div className="flex items-center justify-between p-2.5">
                <span>Navegar entre juegos</span>
                <span className="font-mono text-ink-2 bg-raised px-2 py-0.5 rounded">D-Pad / Stick izquierdo / Flechas</span>
              </div>
              <div className="flex items-center justify-between p-2.5">
                <span>Jugar el juego seleccionado</span>
                <span className="font-mono text-ink-2 bg-raised px-2 py-0.5 rounded">Botón A / Cruz</span>
              </div>
              <div className="flex items-center justify-between p-2.5">
                <span>Cerrar ventana</span>
                <span className="font-mono text-ink-2 bg-raised px-2 py-0.5 rounded">Botón B / Círculo / Escape</span>
              </div>
            </div>
          </div>

          <div className="space-y-2">
            <h4 className="font-semibold text-ink-2 flex items-center gap-2">
              <Keyboard className="h-3.5 w-3.5 text-sky-400" />
              Controles dentro del juego
            </h4>
            <p className="text-muted text-[11px]">
              Cada juego tiene sus propias teclas: consúltalas en la sección «Controles» de su panel.
            </p>
          </div>
        </div>

        {/* Footer */}
        <div className="border-t border-line bg-page/70 px-6 py-3 text-right">
          <button
            onClick={onClose}
            className="rounded-lg bg-raised hover:bg-raised-2 text-ink-2 px-4 py-1.5 text-xs font-medium transition-colors"
          >
            Entendido
          </button>
        </div>
      </div>
    </div>
  );
}
