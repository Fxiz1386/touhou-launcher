import { useCallback, useEffect, useRef, useState } from 'react';
import type { DoctorReport, RepairPlan, RepairResult, RepairStep } from '../types/touhou.ts';
import { doctorOutcome, NO_BACKEND, planOutcome, repairOutcome } from '../utils/doctorLogic.ts';

/**
 * Estado del Diagnóstico: informe de `cli doctor`, plan de `cli repair` (solo
 * lectura) y ejecución confirmada de la reparación con su progreso.
 */
export function useSystemDoctor(isOpen: boolean, firstRun: boolean) {
  const [report, setReport] = useState<DoctorReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [doctorError, setDoctorError] = useState<string | null>(null);

  const [repairPlan, setRepairPlan] = useState<RepairPlan | null>(null);
  const [planLoading, setPlanLoading] = useState(false);
  const [planError, setPlanError] = useState<string | null>(null);

  const [confirming, setConfirming] = useState(false);
  const [repairing, setRepairing] = useState(false);
  const [repairStep, setRepairStep] = useState<RepairStep | null>(null);
  const repairingRef = useRef(false);
  // Evita preparar el plan más de una vez por apertura en primera ejecución.
  const autoPreparedRef = useRef(false);
  const [repairResult, setRepairResult] = useState<RepairResult | null>(null);
  const [repairError, setRepairError] = useState<string | null>(null);

  const loadDoctor = useCallback(async () => {
    setLoading(true);
    setDoctorError(null);
    try {
      if (!window.danmakuAPI?.getDoctor) {
        setDoctorError(NO_BACKEND);
        setReport(null);
        return;
      }
      const out = doctorOutcome(await window.danmakuAPI.getDoctor());
      setReport(out.ok ? out.value : null);
      if (!out.ok) setDoctorError(out.error);
    } catch (err) {
      setDoctorError(String(err));
      setReport(null);
    } finally {
      setLoading(false);
    }
  }, []);

  // Solo consulta `cli repair` y muestra las acciones previstas: no instala nada.
  const prepareRepair = useCallback(async () => {
    setPlanLoading(true);
    setPlanError(null);
    setRepairResult(null);
    setRepairError(null);
    setConfirming(false);
    try {
      if (!window.danmakuAPI?.getRepairPlan) {
        setPlanError(NO_BACKEND);
        return;
      }
      const out = planOutcome(await window.danmakuAPI.getRepairPlan());
      setRepairPlan(out.ok ? out.value : null);
      if (!out.ok) setPlanError(out.error);
    } catch (err) {
      setPlanError(String(err));
      setRepairPlan(null);
    } finally {
      setPlanLoading(false);
    }
  }, []);

  // Al abrir: diagnóstico fresco y estado de reparación limpio. En la primera
  // ejecución el plan se prepara solo (una vez por apertura).
  useEffect(() => {
    if (!isOpen) {
      autoPreparedRef.current = false;
      return;
    }
    setRepairPlan(null);
    setPlanError(null);
    setRepairResult(null);
    setRepairError(null);
    setConfirming(false);
    loadDoctor();
    if (firstRun && !autoPreparedRef.current) {
      autoPreparedRef.current = true;
      void prepareRepair();
    }
  }, [isOpen, firstRun, loadDoctor, prepareRepair]);

  const executeRepair = async () => {
    // Guard síncrono: dos clics en el mismo tick no duplican la reparación.
    if (repairingRef.current || repairing) return;
    repairingRef.current = true;
    setConfirming(false);
    setRepairing(true);
    setRepairError(null);
    setRepairResult(null);
    setRepairStep(null);
    const unsubscribe = window.danmakuAPI?.onRepairProgress?.((step) => setRepairStep(step));
    try {
      if (!window.danmakuAPI?.runRepair) {
        setRepairError(NO_BACKEND);
        return;
      }
      const out = repairOutcome(await window.danmakuAPI.runRepair());
      setRepairResult(out.result);
      setRepairError(out.error);
    } catch (err) {
      setRepairError(String(err));
    } finally {
      unsubscribe?.();
      setRepairStep(null);
      repairingRef.current = false;
      setRepairing(false);
      // Refresca el diagnóstico para reflejar el nuevo estado del sistema.
      await loadDoctor();
    }
  };

  const availableActions = repairPlan?.actions.filter((action) => action.available) ?? [];
  const hasActions = (repairPlan?.actions.length ?? 0) > 0;

  return {
    report,
    loading,
    doctorError,
    repairPlan,
    planLoading,
    planError,
    confirming,
    setConfirming,
    repairing,
    repairStep,
    repairResult,
    repairError,
    loadDoctor,
    prepareRepair,
    executeRepair,
    availableActions,
    hasActions,
  };
}
