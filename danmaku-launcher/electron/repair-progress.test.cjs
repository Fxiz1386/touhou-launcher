'use strict';

const test = require('node:test');
const assert = require('node:assert');
const { createRepairProgressParser } = require('./repair-progress.cjs');

test('emite pasos aunque la línea llegue partida y con ruido alrededor', () => {
  const steps = [];
  const feed = createRepairProgressParser((s) => steps.push(s));
  feed('ruido de dnf\nTOUHOU_REPAIR_STEP {"index":1,"total":3,"id":"install_packages",');
  assert.strictEqual(steps.length, 0);
  feed('"label":"Instalar"}\nmás ruido\nTOUHOU_REPAIR_STEP {"index":2,"total":3,"id":"wine_prefix","label":"Preparar Wine"}\n');
  assert.deepStrictEqual(steps, [
    { index: 1, total: 3, id: 'install_packages', label: 'Instalar' },
    { index: 2, total: 3, id: 'wine_prefix', label: 'Preparar Wine' },
  ]);
});

test('ignora líneas malformadas', () => {
  const steps = [];
  const feed = createRepairProgressParser((s) => steps.push(s));
  feed('TOUHOU_REPAIR_STEP {roto\nTOUHOU_REPAIR_STEP {"index":"x","total":1}\n');
  assert.strictEqual(steps.length, 0);
});
