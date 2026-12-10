import { Play, Settings2, Download, Clock, Trophy, Heart } from 'lucide-react';
import type { TouhouGame } from '../types/touhou.ts';
import GameCoverArt from './GameCoverArt.tsx';
import { formatPlaytime, formatScore } from '../utils/launcherLogic.ts';

interface GameGridViewProps {
  games: TouhouGame[];
  selectedGameId: string;
  onSelectGame: (game: TouhouGame) => void;
  onLaunchGame: (game: TouhouGame) => void;
  onToggleFavorite: (gameId: string) => void;
  onInstallPrompt: (game: TouhouGame) => void;
  runningGameId: string | null;
}

export default function GameGridView({
  games,
  selectedGameId,
  onSelectGame,
  onLaunchGame,
  onToggleFavorite,
  onInstallPrompt,
  runningGameId,
}: GameGridViewProps) {
  if (games.length === 0) {
    return (
      <div className="flex flex-col items-center justify-center p-16 text-center text-muted">
        <p className="text-base font-semibold text-ink-soft">No se encontraron juegos de Touhou</p>
        <p className="mt-1 text-xs text-subtle">Prueba ajustando el término de búsqueda o la era seleccionada.</p>
      </div>
    );
  }

  return (
    <div className="grid grid-cols-[repeat(auto-fill,minmax(165px,1fr))] gap-4 p-5">
      {games.map((game) => {
        const isSelected = selectedGameId === game.id;
        const isRunning = runningGameId === game.id;

        return (
          <div
            key={game.id}
            onClick={() => onSelectGame(game)}
            tabIndex={0}
            aria-label={`${game.code} ${game.titleEnglish}`}
            aria-current={isSelected ? 'true' : undefined}
            onKeyDown={(e) => {
              if (e.target === e.currentTarget && (e.key === 'Enter' || e.key === ' ')) {
                e.preventDefault();
                onSelectGame(game);
              }
            }}
            className={`group relative flex flex-col rounded-xl p-2 transition-all duration-200 cursor-pointer ${
              isSelected
                ? 'bg-raised/90 ring-2 ring-rose-500 shadow-lg shadow-rose-950/30'
                : 'bg-surface/60 hover:bg-raised/70 border border-line/60'
            }`}
          >
            {/* Box Cover */}
            <div className="relative">
              <GameCoverArt game={game} size="large" />

              {/* Running indicator overlay */}
              {isRunning && (
                <div className="absolute inset-0 z-20 flex flex-col items-center justify-center rounded-xl bg-black/70 backdrop-blur-sm">
                  <div className="flex items-center gap-2 rounded-full bg-emerald-500/20 px-3 py-1 text-xs font-bold text-emerald-400 border border-emerald-500/40 animate-pulse">
                    <span className="h-2 w-2 rounded-full bg-emerald-400" />
                    <span>EN EJECUCIÓN</span>
                  </div>
                </div>
              )}

              {/* Quick action button on hover */}
              {!isRunning && (
                <div className="absolute inset-0 z-20 hidden items-center justify-center rounded-xl bg-black/60 opacity-0 group-hover:flex group-hover:opacity-100 transition-opacity backdrop-blur-[2px]">
                  {game.installed ? (
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        onLaunchGame(game);
                      }}
                      className="flex items-center gap-2 rounded-lg bg-rose-600 hover:bg-rose-500 text-on-accent px-4 py-2 text-xs font-bold shadow-lg transform active:scale-95 transition-all"
                    >
                      <Play className="h-4 w-4 fill-current" />
                      <span>JUGAR</span>
                    </button>
                  ) : (
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        onInstallPrompt(game);
                      }}
                      className="flex items-center gap-2 rounded-lg bg-raised hover:bg-raised-2 text-ink-2 px-3 py-2 text-xs font-semibold shadow-lg border border-line-strong"
                    >
                      <Download className="h-3.5 w-3.5" />
                      <span>Instalar</span>
                    </button>
                  )}
                </div>
              )}

              {/* Favorito: hermano del overlay de hover y con z mayor, para que
                  siga visible y clicable cuando aparece el botón JUGAR. */}
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  onToggleFavorite(game.id);
                }}
                aria-pressed={game.isFavorite}
                aria-label={game.isFavorite ? 'Quitar de favoritos' : 'Añadir a favoritos'}
                title={game.isFavorite ? 'Quitar de favoritos' : 'Añadir a favoritos'}
                className="absolute right-3 top-3 z-30 rounded-full bg-black/60 p-1.5 backdrop-blur-md shadow transition-all hover:bg-black/85 hover:scale-110 active:scale-95 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-rose-400"
              >
                <Heart
                  className={`h-3.5 w-3.5 transition-colors ${
                    game.isFavorite ? 'fill-rose-500 text-rose-500' : 'text-ink-soft hover:text-rose-400'
                  }`}
                />
              </button>
            </div>

            {/* Bottom info summary */}
            <div className="mt-2.5 flex flex-col px-1">
              <div className="flex items-center justify-between text-xs">
                <span className="font-mono font-semibold text-rose-400">{game.code}</span>
                {game.installed ? (
                  <span className="flex items-center gap-1 text-muted">
                    <Clock className="h-3 w-3" />
                    <span>{formatPlaytime(game.playTimeMinutes)}</span>
                  </span>
                ) : (
                  <span className="text-subtle text-xs">No instalado</span>
                )}
              </div>
              <p className="mt-0.5 text-xs font-medium text-ink-2 line-clamp-1">
                {game.titleEnglish}
              </p>
              {game.highScore > 0 && (
                <div className="mt-1 flex items-center gap-1 text-xs text-amber-400/90 font-mono">
                  <Trophy className="h-2.5 w-2.5" />
                  <span>{formatScore(game.highScore)}</span>
                </div>
              )}
            </div>
          </div>
        );
      })}
    </div>
  );
}
