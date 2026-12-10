import { useEffect, useState, type ReactNode } from 'react';
import {
  Check,
  Download,
  FolderOpen,
  Keyboard,
  Loader2,
  Lock,
  Moon,
  Settings2,
  Sun,
  X,
} from 'lucide-react';
import ModalFrame from './ModalFrame.tsx';
import GamepadTester from './GamepadTester.tsx';
import { DANMAKU_MODE_LABELS, DANMAKU_MODE_ORDER } from './DanmakuCanvas.tsx';
import { THEME_OPTIONS } from '../utils/themeLogic.ts';
import type { LauncherPreferences, PreferenceKey } from '../types/touhou.ts';

interface Props {
  isOpen: boolean;
  onClose: () => void;
  values: LauncherPreferences;
  locked: Partial<Record<PreferenceKey, boolean>>;
  onChange: <K extends PreferenceKey>(key: K, value: LauncherPreferences[K]) => void;
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="space-y-3">
      <h4 className="text-xs font-mono font-semibold uppercase tracking-wider text-rose-400">{title}</h4>
      {children}
    </section>
  );
}

/** Interruptor accesible; bloqueado si una variable de entorno fija el valor. */
function Toggle({
  label,
  description,
  checked,
  locked,
  onChange,
}: {
  label: string;
  description?: string;
  checked: boolean;
  locked?: boolean;
  onChange: (v: boolean) => void;
}) {
  return (
    <div className="flex items-start justify-between gap-4 rounded-xl border border-line bg-page/50 px-4 py-3">
      <div className="min-w-0">
        <div className="text-sm font-medium text-ink">{label}</div>
        {description && <p className="mt-0.5 text-xs leading-relaxed text-muted">{description}</p>}
        {locked && (
          <p className="mt-1 flex items-center gap-1 text-xs text-amber-300">
            <Lock className="h-3 w-3" /> Fijado por el sistema (variable de entorno)
          </p>
        )}
      </div>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={label}
        disabled={locked}
        onClick={() => onChange(!checked)}
        className={`relative mt-0.5 h-6 w-11 shrink-0 rounded-full transition-colors disabled:cursor-not-allowed disabled:opacity-50 ${
          checked ? 'bg-rose-600' : 'bg-raised-2'
        }`}
      >
        <span
          aria-hidden="true"
          className={`absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow transition-transform ${
            checked ? 'translate-x-5' : 'translate-x-0'
          }`}
        />
      </button>
    </div>
  );
}

/**
 * Preferencias del launcher (no de cada juego: eso está en «Ajustes» de su
 * ficha). Cada cambio se guarda al instante en el proceso principal.
 */
export default function PreferencesModal({ isOpen, onClose, values, locked, onChange }: Props) {
  const [version, setVersion] = useState<string | null>(null);
  const [exporting, setExporting] = useState(false);
  const [exportMsg, setExportMsg] = useState<string | null>(null);

  useEffect(() => {
    if (!isOpen) return;
    setExportMsg(null);
    window.danmakuAPI?.getAppInfo?.().then((info) => setVersion(info.version)).catch(() => {});
  }, [isOpen]);

  if (!isOpen) return null;

  const exportLogs = async () => {
    if (!window.danmakuAPI?.exportLogs) return;
    setExporting(true);
    try {
      const res = await window.danmakuAPI.exportLogs();
      if (res.success) setExportMsg(`Guardado: ${res.path?.split('/').pop()}`);
      else if (!res.canceled) setExportMsg(res.error ?? 'No se pudieron exportar los registros');
    } finally {
      setExporting(false);
    }
  };

  return (
    <ModalFrame label="Preferencias">
      <div className="relative flex max-h-[90vh] w-full max-w-xl flex-col overflow-hidden rounded-2xl border border-line bg-surface shadow-2xl">
        <div className="flex items-center justify-between border-b border-line bg-page/70 px-6 py-4">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-rose-600/20 text-rose-400">
              <Settings2 className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-ink">Preferencias</h3>
              <p className="text-xs text-muted">Del launcher · los ajustes de cada juego están en su ficha</p>
            </div>
          </div>
          <button onClick={onClose} aria-label="Cerrar preferencias" className="rounded-lg p-1.5 text-muted hover:bg-raised hover:text-ink">
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 space-y-6 overflow-y-auto p-6">
          <Section title="Apariencia">
            <div role="radiogroup" aria-label="Tema" className="grid grid-cols-2 gap-2">
              {THEME_OPTIONS.map((t) => {
                const on = values.theme === t.id;
                return (
                  <button
                    key={t.id}
                    role="radio"
                    aria-checked={on}
                    onClick={() => onChange('theme', t.id)}
                    className={`flex items-center gap-3 rounded-xl border px-3 py-2.5 text-left transition-colors ${
                      on ? 'border-rose-500 bg-rose-600/10' : 'border-line bg-page/50 hover:bg-raised'
                    }`}
                  >
                    {t.icon === 'sun' ? <Sun className="h-4 w-4 text-amber-400" /> : <Moon className="h-4 w-4 text-rose-400" />}
                    <span className="min-w-0 flex-1">
                      <span className="block text-sm font-medium text-ink">{t.id === 'dark' ? 'Oscuro' : 'Claro'}</span>
                      <span className="mt-1 flex gap-1" aria-hidden="true">
                        {t.previewColors.map((c) => (
                          <span key={c} className="h-2.5 w-5 rounded-sm" style={{ backgroundColor: c }} />
                        ))}
                      </span>
                    </span>
                    {on && <Check className="h-4 w-4 text-rose-400" />}
                  </button>
                );
              })}
            </div>
            <div>
              <div className="mb-1.5 text-xs text-muted">Fondo animado</div>
              <div role="radiogroup" aria-label="Fondo animado" className="flex flex-wrap gap-1.5">
                {DANMAKU_MODE_ORDER.map((m) => {
                  const on = values.background === m;
                  return (
                    <button
                      key={m}
                      role="radio"
                      aria-checked={on}
                      onClick={() => onChange('background', m)}
                      className={`rounded-lg px-3 py-1.5 text-xs font-medium transition-colors ${
                        on ? 'bg-rose-600 text-on-accent' : 'bg-raised/80 text-ink-soft hover:bg-raised-2'
                      }`}
                    >
                      {DANMAKU_MODE_LABELS[m]}
                    </button>
                  );
                })}
              </div>
            </div>
          </Section>

          <Section title="Accesibilidad">
            <div>
              <div className="mb-1.5 text-xs text-muted">Tipo de letra</div>
              <div role="radiogroup" aria-label="Tipo de letra" className="grid grid-cols-2 gap-2">
                {(
                  [
                    ['default', 'Normal', "'Noto Sans JP', sans-serif"],
                    ['dyslexic', 'OpenDyslexic', "'OpenDyslexic', 'Noto Sans JP', sans-serif"],
                  ] as const
                ).map(([id, name, family]) => {
                  const on = values.font === id;
                  return (
                    <button
                      key={id}
                      role="radio"
                      aria-checked={on}
                      onClick={() => onChange('font', id)}
                      className={`rounded-xl border px-3 py-2.5 text-left transition-colors ${
                        on ? 'border-rose-500 bg-rose-600/10' : 'border-line bg-page/50 hover:bg-raised'
                      }`}
                    >
                      <span className="flex items-center justify-between text-sm font-medium text-ink">
                        {name}
                        {on && <Check className="h-4 w-4 text-rose-400" />}
                      </span>
                      {/* Muestra en su propia fuente, para comparar antes de elegir. */}
                      <span className="mt-1 block text-sm text-ink-soft" style={{ fontFamily: family }}>
                        Touhou Launcher · Aa Bb 123
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>
            <div>
              <div className="mb-1.5 text-xs text-muted">Tamaño del texto</div>
              <div role="radiogroup" aria-label="Tamaño del texto" className="flex flex-wrap gap-1.5">
                {([0.9, 1, 1.15, 1.3] as const).map((scale) => {
                  const on = values.textScale === scale;
                  return (
                    <button
                      key={scale}
                      role="radio"
                      aria-checked={on}
                      onClick={() => onChange('textScale', scale)}
                      className={`rounded-lg px-3 py-1.5 text-xs font-medium transition-colors ${
                        on ? 'bg-rose-600 text-on-accent' : 'bg-raised/80 text-ink-soft hover:bg-raised-2'
                      }`}
                    >
                      {Math.round(scale * 100)} %
                    </button>
                  );
                })}
              </div>
              <p className="mt-1.5 text-xs text-muted">Solo cambia el tamaño de las letras; el resto de la interfaz se mantiene.</p>
            </div>
            <p className="text-xs text-subtle">
              OpenDyslexic, de Abelardo González · SIL Open Font License 1.1
            </p>
          </Section>

          <Section title="Al jugar">
            <Toggle
              label="Minimizar el launcher mientras juegas"
              description="Deja libre la pantalla y la GPU para el juego; vuelve al terminar."
              checked={values.minimizeOnPlay}
              locked={locked.minimizeOnPlay}
              onChange={(v) => onChange('minimizeOnPlay', v)}
            />
            <Toggle
              label="Mostrar el juego en Discord"
              description="Tu perfil muestra el juego, la portada y el tiempo jugado (si Discord está abierto)."
              checked={values.discordPresence}
              locked={locked.discordPresence}
              onChange={(v) => onChange('discordPresence', v)}
            />
          </Section>

          <Section title="Actualizaciones">
            <Toggle
              label="Buscar actualizaciones al iniciar"
              description={
                values.checkUpdates
                  ? `Versión instalada: ${version ? `v${version}` : '…'}`
                  : 'Desactivado: no recibirás correcciones hasta que lo actives o descargues una versión nueva a mano.'
              }
              checked={values.checkUpdates}
              locked={locked.checkUpdates}
              onChange={(v) => onChange('checkUpdates', v)}
            />
          </Section>

          <Section title="Mando">
            <GamepadTester />
            <p className="flex items-center gap-1.5 text-xs text-muted">
              <Keyboard className="h-3.5 w-3.5" /> Las teclas de cada juego están en «Controles» de su ficha.
            </p>
          </Section>

          <Section title="Datos">
            <div className="flex flex-wrap items-center gap-2">
              <button
                onClick={() => window.danmakuAPI?.openDataFolder?.()}
                className="flex items-center gap-1.5 rounded-lg border border-line-strong bg-raised px-3 py-1.5 text-xs text-ink-soft hover:bg-raised-2"
              >
                <FolderOpen className="h-3.5 w-3.5" /> Abrir carpeta de datos
              </button>
              <button
                onClick={exportLogs}
                disabled={exporting}
                className="flex items-center gap-1.5 rounded-lg border border-line-strong bg-raised px-3 py-1.5 text-xs text-ink-soft hover:bg-raised-2 disabled:opacity-60"
              >
                {exporting ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Download className="h-3.5 w-3.5" />}
                Exportar registros (.zip)
              </button>
              {exportMsg && <span className="text-xs text-muted">{exportMsg}</span>}
            </div>
          </Section>
        </div>
      </div>
    </ModalFrame>
  );
}
