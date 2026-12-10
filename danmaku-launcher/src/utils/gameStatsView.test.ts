import test from 'node:test';
import assert from 'node:assert/strict';
import { cardsByDifficulty, clearTiles, entryDate, hasMissBombs, hasSeason, formatDuration, rankingFor, rankingLevels, stageLabel, weeklyBars } from './gameStatsView.ts';
import type { GameScoreData } from '../types/touhou.ts';

const e = (score: number, date = 1) => ({ score, name: 'A', stage_progress: 3, continues: 0, date, slow_rate: 0 });

const DATA: GameScoreData = {
  game_id: 'th12',
  characters: [],
  levels: ['Easy', 'Normal', 'Hard', 'Lunatic', 'Extra', 'Overdrive'],
  has_play_counts: true,
  rankings: [
    { character: 'Reimu A', level: 'Hard', entries: [e(500)] },
    { character: 'Sanae A', level: 'Normal', entries: [e(300), e(100)] },
    { character: 'Reimu A', level: 'Normal', entries: [e(200)] },
  ],
  per_character: [],
  total: { character: 'Total', plays: 0, clears: [0, 2, 0, 0, 0, 1], play_time_seconds: 0 },
  spellcards: [
    { id: 1, name: 'A', level: 'Normal', attempts: 4, captures: 4, practice_attempts: 0, practice_captures: 0 },
    { id: 2, name: 'B', level: 'Normal', attempts: 2, captures: 0, practice_attempts: 0, practice_captures: 0 },
    { id: 3, name: 'C', level: 'Hard', attempts: 6, captures: 0, practice_attempts: 0, practice_captures: 0 },
  ],
  practice: [],
};

test('ranking por dificultad mezcla personajes y ordena', () => {
  assert.deepEqual(rankingLevels(DATA), ['Normal', 'Hard']);
  assert.deepEqual(
    rankingFor(DATA, 'Normal').map((x) => [x.score, x.character]),
    [
      [300, 'Sanae A'],
      [200, 'Reimu A'],
      [100, 'Sanae A'],
    ]
  );
});

test('cartas: menor captura primero, a igualdad las más intentadas', () => {
  assert.deepEqual(cardsByDifficulty(DATA).map((c) => c.id), [3, 2, 1]);
});

test('semanas de la más antigua a la actual con proporción', () => {
  const w = weeklyBars({
    success: true,
    sessions_weekly: [
      { weeks_ago: 0, seconds: 600, sessions: 2 },
      { weeks_ago: 1, seconds: 300, sessions: 1 },
      { weeks_ago: 2, seconds: 0, sessions: 0 },
    ],
  });
  assert.deepEqual(w.bars.map((b) => [b.label, b.ratio]), [
    ['Hace 2 sem.', 0],
    ['Semana pasada', 0.5],
    ['Esta semana', 1],
  ]);
  assert.equal(weeklyBars({ success: true }).bars.length, 0);
});

test('etiquetas', () => {
  assert.equal(stageLabel(8), 'Completado');
  assert.equal(stageLabel(7), 'Extra');
  assert.equal(stageLabel(2), 'Fase 2');
  assert.equal(stageLabel(9), 'Extra completado');
  assert.equal(formatDuration(3660), '1 h 1 min');
});

test('clears por nivel incluyen Overdrive y omiten ceros', () => {
  assert.deepEqual(clearTiles(DATA), [
    { level: 'Normal', clears: 2 },
    { level: 'Overdrive', clears: 1 },
  ]);
});

test('fechas: completa, solo mes/día (TH07–08) o ninguna', () => {
  assert.equal(entryDate({ date: 0, date_label: '12/05' }), '05/12');
  assert.equal(entryDate({ date: 0 }), '—');
  assert.equal(entryDate({ date: 0, date_label: 'xx' }), '—');
  assert.match(entryDate({ date: 1_796_563_590 }), /^\d\d\/12\/2026$/);
});

test('columnas de fallos/bombas solo si el juego las guarda', () => {
  assert.equal(hasMissBombs([{}, {}]), false);
  assert.equal(hasMissBombs([{ misses: 2, bombs: 1 }]), true);
});

test('columna de estación solo en TH16', () => {
  assert.equal(hasSeason([{}, { season: '' }]), false);
  assert.equal(hasSeason([{ season: 'Invierno' }]), true);
});
