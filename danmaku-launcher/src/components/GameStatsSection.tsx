import { useCallback, useEffect, useRef, useState } from 'react';
import { BarChart3, Info, Loader2, RefreshCw } from 'lucide-react';
import type { GameScoreData, GameStatsResponse, StatsLevel } from '../types/touhou.ts';
import {
  cardsByDifficulty,
  clearTiles,
  entryDate,
  formatDuration,
  hasMissBombs,
  hasSeason,
  formatScore,
  percent,
  rankingFor,
  rankingLevels,
  stageLabel,
  weeklyBars,
} from '../utils/gameStatsView.ts';

/** Horas por semana (sesiones del launcher): barras finas con tooltip. */
function WeeklyChart({ res }: { res: GameStatsResponse }) {
  const { bars, max } = weeklyBars(res);
  const [hover, setHover] = useState<number | null>(null);
  if (bars.length === 0) return null;
  const H = 96;
  return (
    <figure className="space-y-2">
      <figcaption className="flex items-baseline justify-between text-xs">
        <span className="font-semibold text-ink-2">Tiempo en el launcher por semana</span>
        <span className="text-subtle">
          {res.sessions_total ?? 0} sesiones registradas
        </span>
      </figcaption>
      {max === 0 ? (
        <p className="text-xs text-muted">Sin partidas en las últimas 8 semanas.</p>
      ) : (
        <div className="relative">
          <div className="flex h-24 items-end gap-[2px] border-b border-line-strong" aria-hidden="true">
            {bars.map((b, i) => (
              <div
                key={b.label}
                className="relative flex h-full flex-1 items-end"
                onMouseEnter={() => setHover(i)}
                onMouseLeave={() => setHover(null)}
              >
                <div
                  className={`w-full rounded-t-[4px] bg-chart transition-opacity ${hover !== null && hover !== i ? 'opacity-50' : ''}`}
                  style={{ height: b.seconds > 0 ? Math.max(3, Math.round(b.ratio * H)) : 0 }}
                />
              </div>
            ))}
          </div>
          {hover !== null && (
            <div
              role="tooltip"
              className={`pointer-events-none absolute -top-2 z-10 -translate-y-full whitespace-nowrap rounded-md border border-line bg-surface px-2 py-1 text-xs text-ink shadow-lg ${
                // En los extremos se alinea hacia dentro para no salirse del panel.
                hover < 2 ? '' : hover > bars.length - 3 ? '-translate-x-full' : '-translate-x-1/2'
              }`}
              style={{
                left: `${((hover < 2 ? hover : hover > bars.length - 3 ? hover + 1 : hover + 0.5) / bars.length) * 100}%`,
              }}
            >
              <div className="font-semibold">{bars[hover].label}</div>
              <div className="text-ink-soft">
                {formatDuration(bars[hover].seconds)} · {bars[hover].sessions}{' '}
                {bars[hover].sessions === 1 ? 'sesión' : 'sesiones'}
              </div>
            </div>
          )}
          <div className="mt-1 flex justify-between text-xs text-subtle" aria-hidden="true">
            <span>{bars[0].label}</span>
            <span>{bars[bars.length - 1].label}</span>
          </div>
          <table className="sr-only">
            <caption>Tiempo en el launcher por semana</caption>
            <tbody>
              {bars.map((b) => (
                <tr key={b.label}>
                  <th scope="row">{b.label}</th>
                  <td>{formatDuration(b.seconds)}</td>
                  <td>{b.sessions} sesiones</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </figure>
  );
}

function Tile({ label, value, hint }: { label: string; value: string; hint?: string }) {
  return (
    <div className="rounded-lg border border-line bg-page/50 px-3 py-2" title={hint}>
      <div className="text-xs text-muted">{label}</div>
      <div className="font-mono text-base font-semibold text-ink">{value}</div>
    </div>
  );
}

function Ranking({ data }: { data: GameScoreData }) {
  const levels = rankingLevels(data);
  const [level, setLevel] = useState<StatsLevel | null>(null);
  const current = level && levels.includes(level) ? level : levels[0];
  if (!current) return <p className="text-xs text-muted">Aún no hay puntuaciones guardadas en el ranking.</p>;
  const rows = rankingFor(data, current);
  const missBombs = hasMissBombs(rows);
  const season = hasSeason(rows);
  return (
    <div className="space-y-2">
      <div role="tablist" aria-label="Dificultad" className="flex flex-wrap gap-1">
        {levels.map((lv) => (
          <button
            key={lv}
            role="tab"
            aria-selected={lv === current}
            onClick={() => setLevel(lv)}
            className={`rounded-md px-2.5 py-1 text-xs font-medium transition-colors ${
              lv === current ? 'bg-rose-600 text-on-accent' : 'bg-raised/80 text-muted hover:bg-raised-2'
            }`}
          >
            {lv}
          </button>
        ))}
      </div>
      <table className="w-full text-xs">
        <thead>
          <tr className="border-b border-line text-left text-subtle">
            <th className="py-1 pr-2 font-medium">#</th>
            <th className="py-1 pr-2 text-right font-medium">Puntuación</th>
            <th className="py-1 pr-2 font-medium">Personaje</th>
            <th className="py-1 pr-2 font-medium">Llegó a</th>
            {season && <th className="py-1 pr-2 font-medium">Estación</th>}
            {missBombs && (
              <th className="py-1 pr-2 text-right font-medium" title="Fallos / bombas en esa partida">
                F / B
              </th>
            )}
            <th className="py-1 font-medium">Fecha</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r, i) => (
            <tr key={i} className="border-b border-line/50 text-ink-2">
              <td className="py-1 pr-2 text-subtle">{i + 1}</td>
              <td className="py-1 pr-2 text-right font-mono text-ink">{formatScore(r.score)}</td>
              <td className="py-1 pr-2">{r.character}</td>
              <td className="py-1 pr-2">{stageLabel(r.stage_progress)}</td>
              {season && <td className="py-1 pr-2">{r.season ?? '—'}</td>}
              {missBombs && (
                <td className="py-1 pr-2 text-right font-mono">
                  {r.misses ?? '—'} / {r.bombs ?? '—'}
                </td>
              )}
              <td className="py-1 text-muted">{entryDate(r)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function SpellCards({ data }: { data: GameScoreData }) {
  const cards = cardsByDifficulty(data);
  if (cards.length === 0) return <p className="text-xs text-muted">Aún no has llegado a ninguna carta de hechizo.</p>;
  return (
    <ul className="space-y-1.5" aria-label="Cartas de hechizo, de menor a mayor captura">
      {cards.map((c) => (
        <li key={c.id} className="grid grid-cols-[1fr_7rem] items-center gap-3 text-xs">
          <div className="min-w-0">
            <div className="truncate text-ink-2" title={c.name}>
              <span className="text-subtle">#{c.id}</span> {c.name}
            </div>
            {c.level && <div className="text-subtle">{c.level}</div>}
          </div>
          <div>
            <div className="h-1.5 rounded-full bg-raised" aria-hidden="true">
              <div className="h-1.5 rounded-full bg-chart" style={{ width: `${Math.round(c.rate * 100)}%` }} />
            </div>
            <div className="mt-0.5 text-right font-mono text-ink-soft">
              {c.attempts > 0 ? `${c.captures}/${c.attempts} · ${percent(c.rate)}` : 'sin intentos en partida'}
            </div>
            {c.practice_attempts > 0 && (
              <div className="text-right text-subtle" title="Modo práctica de cartas">
                práctica {c.practice_captures}/{c.practice_attempts}
              </div>
            )}
          </div>
        </li>
      ))}
    </ul>
  );
}

/**
 * Sección «Estadísticas» de la ficha: solo datos reales (score.dat verificado
 * y sesiones del launcher). Se carga al desplegarla, sin sondeos, y se
 * recarga al terminar una partida de este juego.
 */
export default function GameStatsSection({ gameId, isRunning }: { gameId: string; isRunning: boolean }) {
  const [open, setOpen] = useState(false);
  const [res, setRes] = useState<GameStatsResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const wasRunning = useRef(isRunning);

  const load = useCallback(async () => {
    if (!window.danmakuAPI?.getGameStats) return;
    setLoading(true);
    try {
      setRes(await window.danmakuAPI.getGameStats(gameId));
    } catch (e) {
      setRes({ success: false, error: String(e) });
    } finally {
      setLoading(false);
    }
  }, [gameId]);

  // Otro juego seleccionado: se descarta lo cargado.
  useEffect(() => {
    setRes(null);
    if (open) void load();
    // Solo al cambiar de juego (load/open se leen en ese momento).
  }, [gameId]);

  // Al terminar una partida de este juego, datos nuevos.
  useEffect(() => {
    if (wasRunning.current && !isRunning && open) void load();
    wasRunning.current = isRunning;
  }, [isRunning, open, load]);

  const onToggle = (e: React.SyntheticEvent<HTMLDetailsElement>) => {
    const nowOpen = e.currentTarget.open;
    setOpen(nowOpen);
    if (nowOpen && !res) void load();
  };

  const data = res?.supported ? res.data : undefined;

  return (
    <details className="group rounded-xl border border-line bg-surface/70" onToggle={onToggle}>
      <summary className="flex cursor-pointer list-none items-center justify-between gap-3 px-5 py-4 text-sm font-semibold text-ink">
        <span className="flex items-center gap-2">
          <BarChart3 className="h-4 w-4 text-rose-400" />
          Estadísticas
        </span>
        <span className="text-xs font-normal text-muted">Ranking, cartas y tiempo de juego</span>
      </summary>

      <div className="space-y-5 border-t border-line px-5 pb-5 pt-4">
        {!res ? (
          // Sin respuesta todavía = cargando (nunca un error momentáneo al desplegar).
          <p className="flex items-center gap-2 text-xs text-muted">
            <Loader2 className="h-3.5 w-3.5 animate-spin" /> Leyendo puntuaciones…
          </p>
        ) : !res.success ? (
          <p className="text-xs text-rose-400">
            {res?.error?.includes('Unknown CLI command')
              ? 'El backend (touhou-launcher) es más antiguo que la interfaz y no conoce las estadísticas. Recompílalo o actualiza el launcher.'
              : `No se pudieron cargar las estadísticas${res?.error ? `: ${res.error}` : '.'}`}
          </p>
        ) : (
          <>
            {!res.supported && res.reason && (
              <p className="flex items-start gap-2 rounded-lg border border-line bg-page/50 px-3 py-2 text-xs text-ink-soft">
                <Info className="mt-0.5 h-3.5 w-3.5 shrink-0 text-rose-400" />
                {res.reason}
              </p>
            )}

            {res.insights && res.insights.length > 0 && (
              <ul className="space-y-1 text-sm text-ink-2">
                {res.insights.map((i) => (
                  <li key={i.kind} className="flex gap-2">
                    <span className="text-rose-400">•</span>
                    {i.text}
                  </li>
                ))}
              </ul>
            )}

            {data && !data.has_play_counts && (
              <p className="text-xs text-muted">Este juego no guarda partidas ni tiempo de juego, solo ranking y cartas.</p>
            )}

            {data && data.has_play_counts && (
              <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                <Tile label="Partidas" value={String(data.total.plays)} />
                <Tile
                  label="En partida (juego)"
                  value={formatDuration(data.total.play_time_seconds)}
                  hint="Tiempo que el propio juego registra jugando (sin menús)"
                />
                {clearTiles(data).map((t) => (
                  <Tile key={t.level} label={`Clears ${t.level}`} value={String(t.clears)} />
                ))}
              </div>
            )}

            <WeeklyChart res={res} />

            {data && (
              <>
                <section className="space-y-2">
                  <h4 className="text-xs font-semibold text-ink-2">Ranking</h4>
                  <Ranking data={data} />
                </section>
                <section className="space-y-2">
                  <h4 className="text-xs font-semibold text-ink-2">
                    Cartas de hechizo <span className="font-normal text-subtle">· de menor a mayor captura</span>
                  </h4>
                  <SpellCards data={data} />
                </section>
                {data.practice.length > 0 && (
                  <section className="space-y-2">
                    <h4 className="text-xs font-semibold text-ink-2">
                      Práctica <span className="font-normal text-subtle">· mejor puntuación por fase</span>
                    </h4>
                    <table className="w-full text-xs">
                      <thead>
                        <tr className="border-b border-line text-left text-subtle">
                          <th className="py-1 pr-2 font-medium">Dificultad</th>
                          <th className="py-1 pr-2 font-medium">Fase</th>
                          <th className="py-1 pr-2 text-right font-medium">Puntuación</th>
                          <th className="py-1 font-medium">Personaje</th>
                        </tr>
                      </thead>
                      <tbody>
                        {data.practice.map((p) => (
                          <tr key={`${p.level}-${p.stage}`} className="border-b border-line/50 text-ink-2">
                            <td className="py-1 pr-2">{p.level}</td>
                            <td className="py-1 pr-2">{p.stage_label}</td>
                            <td className="py-1 pr-2 text-right font-mono text-ink">{formatScore(p.score)}</td>
                            <td className="py-1">{p.character}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </section>
                )}
              </>
            )}

            <button
              onClick={() => void load()}
              disabled={loading}
              className="flex items-center gap-1.5 text-xs text-muted hover:text-ink-2 disabled:opacity-50"
            >
              <RefreshCw className={`h-3 w-3 ${loading ? 'animate-spin' : ''}`} /> Actualizar
            </button>
          </>
        )}
      </div>
    </details>
  );
}
