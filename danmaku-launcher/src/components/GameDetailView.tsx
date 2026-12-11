import { useEffect, useState } from 'react';
import {
  Play,
  Square,
  FolderOpen,
  Trash2,
  Settings2,
  Clock3,
  Trophy,
  PackageOpen,
  CheckCircle2,
  AlertTriangle,
} from 'lucide-react';
import type { TouhouGame, GameDifficulty, GameConfig } from '../types/touhou.ts';
import {
  displayModesFor,
  formatPlaytime,
  formatScore,
  resolveDisplayModeOption,
  supportedConfigFields,
} from '../utils/launcherLogic.ts';
import GameCoverArt from './GameCoverArt.tsx';
import ControlsPanel from './ControlsPanel.tsx';
import RunningTimer from './RunningTimer.tsx';
import GameStatsSection from './GameStatsSection.tsx';

interface GameDetailViewProps {
  game: TouhouGame;
  onLaunch: (game: TouhouGame, characterId: string, difficulty: GameDifficulty) => void;
  onStop: (gameId: string) => void;
  isRunning: boolean;
  /** Inicio de la partida en curso (ms), o null si no se está jugando. */
  runningSince: number | null;
  /** Devuelve true si el backend confirmó el guardado. */
  onUpdateConfig: (gameId: string, newConfig: Partial<TouhouGame['config']>) => Promise<boolean>;
  onInstallPrompt: (game: TouhouGame) => void;
  onOpenDirectory: (gameId: string) => void;
  onUninstallPrompt: (game: TouhouGame) => void;
}

function eraLabel(era: TouhouGame['era']): string {
  switch (era) {
    case 'pc98':
      return 'PC-98';
    case 'windows_classic':
      return 'Windows clásico';
    case 'windows_modern':
      return 'Windows moderno';
    case 'fighting':
      return 'Lucha';
    case 'spinoff':
      return 'Spin-off';
    default:
      return 'Touhou';
  }
}

export default function GameDetailView({
  game,
  onLaunch,
  onStop,
  isRunning,
  runningSince,
  onUpdateConfig,
  onInstallPrompt,
  onOpenDirectory,
  onUninstallPrompt,
}: GameDetailViewProps) {
  const [draft, setDraft] = useState<GameConfig>(game.config);
  // Resultado del último guardado: éxito o error real del backend.
  const [savedNotice, setSavedNotice] = useState<'saved' | 'error' | null>(null);
  const [saving, setSaving] = useState(false);
  const supported = supportedConfigFields(game.id);

  useEffect(() => {
    setDraft({
      ...game.config,
      thcrapLanguage:
        game.config.thcrapLanguage === 'none' ? 'en_US' : game.config.thcrapLanguage,
    });
    setSavedNotice(null);
  }, [game.id, game.config]);

  const updateDraft = (patch: Partial<GameConfig>) => {
    setDraft((prev) => ({ ...prev, ...patch }));
  };

  const handleDisplayModeChange = (mode: string) => {
    const patch: Partial<GameConfig> = {
      displayMode: mode,
      fullscreen: mode.startsWith('fullscreen'),
    };
    if (mode === 'window_1280') patch.resolution = '1280x960';
    else if (mode === 'window_960') patch.resolution = '960x720';
    else if (mode === 'window_640') patch.resolution = '640x480';
    else patch.resolution = '1920x1080_Pillarbox';
    updateDraft(patch);
  };

  const handleSave = async () => {
    setSaving(true);
    let ok = false;
    try {
      ok = await onUpdateConfig(game.id, draft);
    } catch {
      ok = false;
    }
    setSaving(false);
    setSavedNotice(ok ? 'saved' : 'error');
    if (ok) window.setTimeout(() => setSavedNotice(null), 2500);
  };

  const displayModes = displayModesFor(game.id);
  const currentDisplayMode = resolveDisplayModeOption(
    game.id,
    draft.displayMode || (draft.fullscreen ? 'fullscreen_fsr' : 'window_1280'),
  );

  return (
    <div className="flex h-full flex-col overflow-y-auto bg-page/60">
      {/* Header: portada, identidad del juego y estado */}
      <div
        className={`banner-hero relative w-full border-b border-line bg-gradient-to-r ${game.bannerGradient} p-5 sm:p-6`}
      >
        <div className="flex items-start gap-4 sm:gap-5 min-w-0">
          <div className="w-24 sm:w-28 shrink-0 rounded-lg overflow-hidden border border-white/10 shadow-2xl">
            <GameCoverArt game={game} size="compact" showBadges={false} />
          </div>

          <div className="space-y-1.5 flex-1 min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <span className="font-mono text-xs font-bold text-rose-400 bg-black/50 px-2 py-0.5 rounded border border-rose-500/30">
                {game.code}
              </span>
              <span className="font-serif text-xl sm:text-2xl font-bold text-on-accent tracking-wider">
                {game.titleKanji}
              </span>
              <span className="text-xs text-on-accent/80 font-mono">({game.releaseYear})</span>
            </div>

            <h2 className="text-base sm:text-lg font-bold text-on-accent leading-snug break-words">
              {game.titleEnglish}
            </h2>
            <p className="text-xs font-mono text-on-accent/70">
              {game.subtitle} · {eraLabel(game.era)}
            </p>

            <div className="flex flex-wrap items-center gap-2 pt-1 text-xs">
              <span className="inline-flex items-center gap-1.5 bg-black/40 px-2.5 py-1 rounded-md border border-white/5">
                {game.installed ? (
                  <>
                    <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400" />
                    <span className="text-emerald-300">Instalado</span>
                  </>
                ) : (
                  <>
                    <PackageOpen className="h-3.5 w-3.5 text-amber-400" />
                    <span className="text-amber-300">No instalado</span>
                  </>
                )}
              </span>
              <span className="inline-flex items-center gap-1.5 bg-black/40 px-2.5 py-1 rounded-md border border-white/5">
                <Clock3 className="h-3.5 w-3.5 text-on-accent/70" />
                <span className="text-on-accent/70">Tiempo jugado:</span>
                <strong className="text-on-accent font-mono">{formatPlaytime(game.playTimeMinutes)}</strong>
              </span>
              {/* Sin lector de puntuaciones (lucha, spin-offs, PC-98) no hay récord que mostrar. */}
              {game.scoreSupported !== false && (
                <span className="inline-flex items-center gap-1.5 bg-black/40 px-2.5 py-1 rounded-md border border-white/5">
                  <Trophy className="h-3.5 w-3.5 text-amber-400" />
                  <span className="text-on-accent/70">Récord:</span>
                  <strong className="text-amber-400 font-mono">{formatScore(game.highScore)}</strong>
                </span>
              )}
            </div>
          </div>
        </div>

        {/* Acciones principales */}
        <div className="mt-5 flex flex-wrap items-center gap-3 border-t border-white/10 pt-4">
          {isRunning ? (
            <>
              <div className="flex items-center gap-2.5 rounded-xl border border-emerald-500/40 bg-emerald-950/70 px-4 py-2.5 shadow-lg">
                <div className="h-3 w-3 rounded-full bg-emerald-400 animate-ping" />
                <div className="flex flex-col">
                  <span className="text-xs font-bold text-emerald-300 tracking-wider">
                    JUEGO EN EJECUCIÓN
                  </span>
                  <span className="text-xs font-mono text-emerald-400">
                    Tiempo: {runningSince !== null ? <RunningTimer since={runningSince} /> : '00:00'}
                  </span>
                </div>
              </div>
              <button
                onClick={() => onStop(game.id)}
                className="flex items-center gap-2 rounded-xl bg-red-700 hover:bg-red-600 text-on-accent px-5 py-2.5 text-xs font-bold shadow-lg transition-transform active:scale-95 cursor-pointer"
                title="Cierra el juego y limpia procesos Wine"
              >
                <Square className="h-4 w-4 fill-current" />
                <span>Detener</span>
              </button>
            </>
          ) : game.installed ? (
            <>
              <button
                onClick={() => onLaunch(game, game.characters[0]?.id || 'reimu', 'Normal')}
                className="group flex items-center justify-center gap-2.5 rounded-xl bg-gradient-to-r from-rose-600 via-red-600 to-rose-700 hover:from-rose-500 hover:to-red-600 text-on-accent px-7 py-3 text-sm font-bold shadow-xl shadow-rose-950/50 transition-all active:scale-95 border border-rose-400/40 cursor-pointer"
              >
                <Play className="h-4 w-4 fill-current transition-transform group-hover:scale-110" />
                <span className="tracking-wide">JUGAR</span>
              </button>
              <button
                onClick={() => onOpenDirectory(game.id)}
                className="flex items-center gap-2 rounded-xl border border-line-strong bg-raised/80 hover:bg-raised text-ink px-4 py-2.5 text-xs font-semibold transition-colors cursor-pointer"
              >
                <FolderOpen className="h-4 w-4 text-amber-400" />
                <span>Abrir carpeta</span>
              </button>
              <button
                onClick={() => onUninstallPrompt(game)}
                className="ml-auto flex items-center gap-2 rounded-xl border border-red-900/50 bg-red-950/30 hover:bg-red-950/60 text-red-300 px-4 py-2.5 text-xs font-semibold transition-colors cursor-pointer"
              >
                <Trash2 className="h-4 w-4" />
                <span>Desinstalar</span>
              </button>
            </>
          ) : (
            <button
              onClick={() => onInstallPrompt(game)}
              className="flex items-center justify-center gap-2 rounded-xl bg-rose-600 hover:bg-rose-500 text-on-accent px-5 py-2.5 text-xs font-bold shadow-lg transition-transform active:scale-95 cursor-pointer"
            >
              <PackageOpen className="h-4 w-4" />
              <span>Instalar archivo (.zip / .7z / .rar)</span>
            </button>
          )}
        </div>
      </div>

      {/* Descripción */}
      <div className="p-6 space-y-5">
        <section className="rounded-xl border border-line bg-surface/70 p-5">
          <h3 className="text-xs font-mono font-semibold uppercase text-rose-400 tracking-wider">
            Descripción
          </h3>
          <p className="mt-2 text-sm text-ink-soft leading-relaxed">{game.synopsis}</p>
        </section>

        {game.controls && <ControlsPanel controls={game.controls} />}

        {game.installed && <GameStatsSection gameId={game.id} isRunning={isRunning} />}

        {/* Ajustes opcionales, plegados por defecto */}
        <details className="group rounded-xl border border-line bg-surface/70">
          <summary className="flex cursor-pointer list-none items-center justify-between gap-3 px-5 py-4 text-sm font-semibold text-ink">
            <span className="flex items-center gap-2">
              <Settings2 className="h-4 w-4 text-rose-400" />
              Ajustes
            </span>
            <span className="text-xs font-normal text-muted">
              Opcional · se guardan en el perfil del juego
            </span>
          </summary>

          <div className="space-y-5 border-t border-line px-5 pb-5 pt-4">
            {supported.note && (
              <p className="flex items-start gap-2 rounded-lg border border-amber-500/30 bg-amber-950/30 px-3 py-2 text-xs text-amber-200">
                <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-400" />
                <span>{supported.note}</span>
              </p>
            )}
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
              <label className="space-y-1.5 text-xs text-ink-soft">
                <span className="font-semibold">Modo de pantalla</span>
                <select
                  value={currentDisplayMode}
                  onChange={(e) => handleDisplayModeChange(e.target.value)}
                  className="w-full rounded-lg border border-line-strong bg-page px-3 py-2 text-xs text-ink focus:border-rose-500 focus:outline-none disabled:opacity-40"
                >
                  {displayModes.map((mode) => (
                    <option key={mode.id} value={mode.id}>
                      {mode.label}
                    </option>
                  ))}
                </select>
              </label>

              <label className="space-y-1.5 text-xs text-ink-soft">
                <span className="font-semibold">Idioma</span>
                <select
                  value={draft.thcrapLanguage === 'none' ? 'en_US' : draft.thcrapLanguage}
                  onChange={(e) =>
                    updateDraft({
                      thcrapLanguage: e.target.value as GameConfig['thcrapLanguage'],
                    })
                  }
                  disabled={!supported.language}
                  className="w-full rounded-lg border border-line-strong bg-page px-3 py-2 text-xs text-ink focus:border-rose-500 focus:outline-none disabled:opacity-40"
                >
                  <option value="en_US">Inglés (recomendado)</option>
                  <option value="es_ES">Español</option>
                  <option value="ja_JP">Japonés (original)</option>
                </select>
              </label>

              <label className={`space-y-1 text-xs text-ink-soft ${supported.bgmVolume ? '' : 'opacity-40'}`}>
                <span className="flex items-center justify-between font-semibold">
                  <span>Volumen BGM</span>
                  <span className="font-mono text-rose-400">{draft.bgmVolume}%</span>
                </span>
                <input
                  type="range"
                  min="0"
                  max="100"
                  value={draft.bgmVolume}
                  onChange={(e) => updateDraft({ bgmVolume: parseInt(e.target.value, 10) })}
                  disabled={!supported.bgmVolume}
                  className="w-full accent-rose-600 cursor-pointer"
                />
              </label>

              <label className={`space-y-1 text-xs text-ink-soft ${supported.seVolume ? '' : 'opacity-40'}`}>
                <span className="flex items-center justify-between font-semibold">
                  <span>Volumen SE</span>
                  <span className="font-mono text-rose-400">{draft.seVolume}%</span>
                </span>
                <input
                  type="range"
                  min="0"
                  max="100"
                  value={draft.seVolume}
                  onChange={(e) => updateDraft({ seVolume: parseInt(e.target.value, 10) })}
                  disabled={!supported.seVolume}
                  className="w-full accent-rose-600 cursor-pointer"
                />
              </label>

              <label className={`space-y-1 text-xs text-ink-soft sm:col-span-2 ${supported.padDeadzone ? '' : 'opacity-40'}`}>
                <span className="flex items-center justify-between font-semibold">
                  <span>Zona muerta del mando</span>
                  <span className="font-mono text-rose-400">
                    {draft.padDeadzone ?? 600}
                  </span>
                </span>
                <input
                  type="range"
                  min="100"
                  max="1000"
                  step="10"
                  value={draft.padDeadzone ?? 600}
                  onChange={(e) =>
                    updateDraft({ padDeadzone: parseInt(e.target.value, 10) })
                  }
                  disabled={!supported.padDeadzone}
                  className="w-full accent-rose-600 cursor-pointer"
                />
              </label>
            </div>

            <div className="flex flex-wrap gap-5 text-xs text-ink-soft">
              <label className={`flex items-center gap-2 ${supported.color32 ? '' : 'opacity-40'}`}>
                <input
                  type="checkbox"
                  checked={draft.color32 ?? true}
                  onChange={(e) => updateDraft({ color32: e.target.checked })}
                  disabled={!supported.color32}
                  className="h-4 w-4 accent-rose-600 cursor-pointer"
                />
                <span>Color de 32 bits</span>
              </label>
              <label className={`flex items-center gap-2 ${supported.fps60Lock ? '' : 'opacity-40'}`}>
                <input
                  type="checkbox"
                  checked={draft.fps60Lock}
                  onChange={(e) => updateDraft({ fps60Lock: e.target.checked })}
                  disabled={!supported.fps60Lock}
                  className="h-4 w-4 accent-rose-600 cursor-pointer"
                />
                <span>Bloqueo a 60 FPS</span>
              </label>
            </div>

            <div className="flex flex-wrap items-center gap-3 border-t border-line pt-4">
              <button
                onClick={handleSave}
                disabled={saving}
                className="rounded-lg bg-rose-600 hover:bg-rose-500 disabled:opacity-60 text-on-accent px-4 py-2 text-xs font-semibold shadow transition-colors cursor-pointer"
              >
                {saving ? 'Guardando…' : 'Guardar ajustes'}
              </button>
              {savedNotice === 'saved' && (
                <span className="flex items-center gap-1.5 text-xs text-emerald-400">
                  <CheckCircle2 className="h-4 w-4" />
                  Ajustes guardados
                </span>
              )}
              {savedNotice === 'error' && (
                <span className="flex items-center gap-1.5 text-xs text-red-400">
                  <AlertTriangle className="h-4 w-4" />
                  No se pudieron guardar los ajustes
                </span>
              )}
            </div>
          </div>
        </details>
      </div>
    </div>
  );
}
