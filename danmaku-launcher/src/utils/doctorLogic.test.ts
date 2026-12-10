import test from 'node:test';
import assert from 'node:assert/strict';
import { doctorOutcome, planOutcome, repairOutcome } from './doctorLogic.ts';
import type { DoctorReport, RepairPlan, RepairResult } from '../types/touhou.ts';

test('diagnóstico: vacío o con success=false es error', () => {
  assert.deepEqual(doctorOutcome(null), { ok: false, error: 'El diagnóstico no devolvió resultados.' });
  assert.deepEqual(doctorOutcome({ success: false, error: 'sin wine' } as DoctorReport), { ok: false, error: 'sin wine' });
  const ok = { success: true } as DoctorReport;
  assert.deepEqual(doctorOutcome(ok), { ok: true, value: ok });
});

test('plan: mismo contrato', () => {
  assert.equal(planOutcome(undefined).ok, false);
  const plan = { success: true, actions: [] } as unknown as RepairPlan;
  assert.deepEqual(planOutcome(plan), { ok: true, value: plan });
});

test('reparación: fallo con detalle por acción no es error general', () => {
  assert.deepEqual(repairOutcome(null), { result: null, error: 'La reparación no devolvió resultados.' });
  const sinDetalle = { success: false, results: [], error: 'pkexec cancelado' } as unknown as RepairResult;
  assert.equal(repairOutcome(sinDetalle).error, 'pkexec cancelado');
  const conDetalle = { success: false, results: [{ id: 'dxvk' }] } as unknown as RepairResult;
  assert.deepEqual(repairOutcome(conDetalle), { result: conDetalle, error: null });
});
