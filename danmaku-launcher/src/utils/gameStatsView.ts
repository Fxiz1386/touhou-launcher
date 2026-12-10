// Presentación pura de `cli game-stats` para la sección «Estadísticas».
import type { GameScoreData, GameStatsResponse, StatsLevel } from '../types/touhou.ts';

export function stageLabel(progress: number): string {
  if (progress >= 1 && progress <= 6) return `Fase ${progress}`;
  if (progress === 7) return 'Extra';
  if (progress === 8) return 'Completado';
  if (progress === 9) return 'Extra completado';
  return '—';
}

export function formatScore(n: number): string {
  return Math.round(n).toLocaleString('es-ES');
}

/** Fecha corta (dd/mm/aaaa) de un instante UNIX. */
export function formatDate(unix: number): string {
  if (!unix) return '—';
  const d = new Date(unix * 1000);
  const p = (x: number) => String(x).padStart(2, '0');
  return `${p(d.getDate())}/${p(d.getMonth() + 1)}/${d.getFullYear()}`;
}

export function formatDuration(seconds: number): string {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  if (h === 0) return `${m} min`;
  return m === 0 ? `${h} h` : `${h} h ${m} min`;
}

export function weekLabel(weeksAgo: number): string {
  if (weeksAgo === 0) return 'Esta semana';
  if (weeksAgo === 1) return 'Semana pasada';
  return `Hace ${weeksAgo} sem.`;
}

/** Semanas de la más antigua a la actual (orden de lectura de la gráfica). */
export function weeklyBars(res: GameStatsResponse) {
  const weeks = [...(res.sessions_weekly ?? [])].sort((a, b) => b.weeks_ago - a.weeks_ago);
  const max = Math.max(0, ...weeks.map((w) => w.seconds));
  return {
    max,
    bars: weeks.map((w) => ({
      label: weekLabel(w.weeks_ago),
      seconds: w.seconds,
      sessions: w.sessions,
      ratio: max > 0 ? w.seconds / max : 0,
    })),
  };
}

/** Dificultades con alguna puntuación, en el orden del juego. */
export function rankingLevels(data: GameScoreData): StatsLevel[] {
  return data.levels.filter((lv) => data.rankings.some((r) => r.level === lv));
}

/** Clears del total por nivel, solo los niveles con alguno. */
export function clearTiles(data: GameScoreData): { level: StatsLevel; clears: number }[] {
  return data.levels.map((level, i) => ({ level, clears: data.total.clears[i] ?? 0 })).filter((t) => t.clears > 0);
}

/** Top 10 de una dificultad mezclando personajes (cada entrada con su personaje). */
export function rankingFor(data: GameScoreData, level: StatsLevel) {
  return data.rankings
    .filter((r) => r.level === level)
    .flatMap((r) => r.entries.map((e) => ({ ...e, character: r.character })))
    .sort((a, b) => b.score - a.score)
    .slice(0, 10);
}

/** Cartas de menor a mayor tasa de captura; a igualdad, las más intentadas primero. */
export function cardsByDifficulty(data: GameScoreData) {
  return data.spellcards
    .map((c) => ({ ...c, rate: c.attempts > 0 ? c.captures / c.attempts : 0 }))
    .sort((a, b) => a.rate - b.rate || b.attempts - a.attempts || a.id - b.id);
}

export function percent(rate: number): string {
  return `${Math.round(rate * 100)} %`;
}
