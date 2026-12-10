// Interpretación pura de las respuestas de `cli doctor` / `cli repair`.
import type { DoctorReport, RepairPlan, RepairResult } from '../types/touhou.ts';

export const NO_BACKEND = 'El backend nativo no está disponible en este entorno.';

export type Outcome<T> = { ok: true; value: T } | { ok: false; error: string };

/** Respuesta de `getDoctor`: informe válido o mensaje de error para la vista. */
export function doctorOutcome(res: DoctorReport | null | undefined): Outcome<DoctorReport> {
  if (!res || res.success === false) {
    return { ok: false, error: res?.error || 'El diagnóstico no devolvió resultados.' };
  }
  return { ok: true, value: res };
}

/** Respuesta de `getRepairPlan`. */
export function planOutcome(res: RepairPlan | null | undefined): Outcome<RepairPlan> {
  if (!res || res.success === false) {
    return { ok: false, error: res?.error || 'El plan de reparación no devolvió resultados.' };
  }
  return { ok: true, value: res };
}

/**
 * Respuesta de `runRepair`. Un fallo con resultados por acción se muestra
 * acción a acción; solo un fallo sin detalle se convierte en error general.
 */
export function repairOutcome(res: RepairResult | null | undefined): {
  result: RepairResult | null;
  error: string | null;
} {
  if (!res) return { result: null, error: 'La reparación no devolvió resultados.' };
  if (!res.success && (!res.results || res.results.length === 0)) {
    return { result: res, error: res.error || 'La reparación falló sin detalle del backend.' };
  }
  return { result: res, error: null };
}
