import test from 'node:test';
import assert from 'node:assert/strict';
import { isNoteRow, labelForCode, parseKeys, rowIsActive } from './controlKeys.ts';

test('alternativas simples', () => {
  assert.deepEqual(parseKeys('Z o J'), { groups: [['Z'], ['J']] });
  assert.deepEqual(parseKeys('Shift'), { groups: [['Shift']] });
});

test('grupos con barras', () => {
  assert.deepEqual(parseKeys('Z / X / C o J / K / L'), {
    groups: [
      ['Z', 'X', 'C'],
      ['J', 'K', 'L'],
    ],
  });
  assert.deepEqual(parseKeys('U / I / O'), { groups: [['U', 'I', 'O']] });
});

test('flechas y aclaración entre paréntesis', () => {
  assert.deepEqual(parseKeys('Flechas o W/A/S/D'), {
    groups: [
      ['↑', '←', '↓', '→'],
      ['W', 'A', 'S', 'D'],
    ],
  });
  assert.deepEqual(parseKeys('W/A/S/D (las flechas físicas también llegan vía parche dual)'), {
    groups: [['W', 'A', 'S', 'D']],
    hint: 'las flechas físicas también llegan vía parche dual',
  });
});

test('notas y códigos de teclado', () => {
  assert.equal(isNoteRow('Nota'), true);
  assert.equal(isNoteRow('Disparo'), false);
  assert.equal(labelForCode('KeyW'), 'W');
  assert.equal(labelForCode('ArrowLeft'), '←');
  assert.equal(labelForCode('ShiftRight'), 'Shift');
  assert.equal(labelForCode('Escape'), 'Esc');
  assert.equal(labelForCode('F12'), 'F12');
  assert.equal(labelForCode('ControlLeft'), null);
});

test('fila activa si alguna de sus teclas está pulsada', () => {
  const p = parseKeys('Z o J');
  assert.equal(rowIsActive(p, new Set(['J'])), true);
  assert.equal(rowIsActive(p, new Set(['K'])), false);
});
