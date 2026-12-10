import test from 'node:test';
import assert from 'node:assert/strict';
import { activeActions, BTN, buttonLabel, padDisplayName, padFamily, stateKey, stick, type PadState } from './gamepadView.ts';

const idle = (): PadState => ({ buttons: Array(17).fill(0), axes: [0, 0, 0, 0] });

test('familia por el identificador del navegador', () => {
  assert.equal(padFamily('Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)'), 'xbox');
  assert.equal(padFamily('DualSense Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 0ce6)'), 'playstation');
  assert.equal(padFamily('Pro Controller (Vendor: 057e)'), 'nintendo');
  assert.equal(padFamily('8BitDo Lite'), 'generic');
});

test('etiquetas por fabricante', () => {
  assert.equal(buttonLabel('xbox', BTN.south), 'A');
  assert.equal(buttonLabel('playstation', BTN.south), '✕');
  assert.equal(buttonLabel('nintendo', BTN.south), 'B');
  assert.equal(buttonLabel('xbox', 99), 'B99');
});

test('nombre sin los ids USB', () => {
  assert.equal(padDisplayName('Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)'), 'Xbox Wireless Controller');
  assert.equal(padDisplayName('Mando raro'), 'Mando raro');
});

test('stick con zona muerta', () => {
  const s = idle();
  s.axes = [0.1, -0.1, 0.9, 0];
  assert.deepEqual(stick(s, 'left'), { x: 0, y: 0 });
  assert.deepEqual(stick(s, 'right'), { x: 0.9, y: 0 });
});

test('acciones del launcher: cruceta o stick navegan, A juega, B cierra', () => {
  const s = idle();
  assert.deepEqual(activeActions(s), { navigate: false, play: false, close: false });
  s.buttons[BTN.down] = 1;
  s.buttons[BTN.south] = 1;
  assert.deepEqual(activeActions(s), { navigate: true, play: true, close: false });
  const t = idle();
  t.axes = [0, 0.8, 0, 0];
  assert.equal(activeActions(t).navigate, true);
});

test('la clave ignora el ruido mínimo de los ejes', () => {
  const a = idle();
  const b = idle();
  b.axes = [0.01, -0.02, 0, 0];
  assert.equal(stateKey(a), stateKey(b));
  b.buttons[BTN.rt] = 0.6;
  assert.notEqual(stateKey(a), stateKey(b));
});
