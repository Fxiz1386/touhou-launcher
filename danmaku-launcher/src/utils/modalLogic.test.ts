import test from 'node:test';
import assert from 'node:assert/strict';
import { canCloseModal, formatTimer } from './modalLogic.ts';

test('sin modal abierto no hay nada que cerrar', () => {
  assert.equal(canCloseModal(null, { bundleBusy: false }), false);
});

test('«Añadir juegos» no se cierra mientras importa un paquete', () => {
  assert.equal(canCloseModal('add', { bundleBusy: true }), false);
  assert.equal(canCloseModal('add', { bundleBusy: false }), true);
  assert.equal(canCloseModal('doctor', { bundleBusy: true }), true);
});

test('temporizador mm:ss', () => {
  assert.equal(formatTimer(0), '00:00');
  assert.equal(formatTimer(75), '01:15');
  assert.equal(formatTimer(3600), '60:00');
  assert.equal(formatTimer(-3), '00:00');
});
