import { useCallback, useEffect, useRef, useState } from 'react';
import {
  Wrench,
  X,
  RefreshCw,
  CheckCircle2,
  AlertCircle,
  ShieldAlert,
  Network,
  Play,
  KeyRound,
  Loader2,
  MinusCircle,
  Sparkles,
} from 'lucide-react';
import type {
  DoctorReport,
  RepairPlan,
  RepairResult,
  RepairStep,
  RepairActionResultStatus,
} from '../types/touhou.ts';

interface SystemDoctorModalProps {
  isOpen: boolean;
  onClose: () => void;
  /** Aviso de bienvenida cuando el modal se abre solo en la primera ejecución. */
  firstRun?: boolean;
}

const resultStatusLabel: Record<RepairActionResultStatus, string> = {
  ok: 'OK',
  skipped: 'OMITIDO',
  failed: 'FALLÓ',
};

const resultStatusClass: Record<RepairActionResultStatus, string> = {
  ok: 'border-emerald-500/40 bg-emerald-950/40 text-emerald-300',
  skipped: 'border-neutral-700 bg-neutral-800/60 text-neutral-300',
  failed: 'border-rose-500/40 bg-rose-950/40 text-rose-300',
};

export default function SystemDoctorModal({
  isOpen,
  onClose,
  firstRun = false,
}: SystemDoctorModalProps) {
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
        setDoctorError('El backend nativo no está disponible en este entorno.');
        setReport(null);
        return;
      }
      const next = await window.danmakuAPI.getDoctor();
      if (!next || next.success === false) {
        setDoctorError(next?.error || 'El diagnóstico no devolvió resultados.');
        setReport(null);
        return;
      }
      setReport(next);
    } catch (err) {
      setDoctorError(String(err));
      setReport(null);
    } finally {
      setLoading(false);
    }
  }, []);

  // Solo consulta `cli repair` y muestra las acciones previstas: no instala
  // nada por sí mismo. Se reutiliza al pulsar el botón y en primera ejecución.
  const prepareRepair = useCallback(async () => {
    setPlanLoading(true);
    setPlanError(null);
    setRepairResult(null);
    setRepairError(null);
    setConfirming(false);
    try {
      if (!window.danmakuAPI?.getRepairPlan) {
        setPlanError('El backend nativo no está disponible en este entorno.');
        return;
      }
      const plan = await window.danmakuAPI.getRepairPlan();
      if (!plan || plan.success === false) {
        setPlanError(plan?.error || 'El plan de reparación no devolvió resultados.');
        setRepairPlan(null);
        return;
      }
      setRepairPlan(plan);
    } catch (err) {
      setPlanError(String(err));
      setRepairPlan(null);
    } finally {
      setPlanLoading(false);
    }
  }, []);

  // Al abrir, pedimos un diagnóstico fresco y limpiamos el estado de reparación.
  // En la primera ejecución preparamos el plan automáticamente una sola vez por
  // apertura, para que el usuario vea el botón de instalación sin pasos extra.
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

  // Cierre accesible con Escape.
  useEffect(() => {
    if (!isOpen) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [isOpen, onClose]);

  const executeRepair = async () => {
    // Guard síncrono: `setRepairing` no aplica hasta el siguiente render, así
    // que dos clics/teclas en el mismo tick podrían duplicar la reparación.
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
        setRepairError('El backend nativo no está disponible en este entorno.');
        return;
      }
      const result = await window.danmakuAPI.runRepair();
      if (!result) {
        setRepairError('La reparación no devolvió resultados.');
        return;
      }
      setRepairResult(result);
      if (!result.success && (!result.results || result.results.length === 0)) {
        setRepairError(result.error || 'La reparación falló sin detalle del backend.');
      }
    } catch (err) {
      setRepairError(String(err));
    } finally {
      unsubscribe?.();
      setRepairStep(null);
      repairingRef.current = false;
      setRepairing(false);
      // Refrescamos el diagnóstico para reflejar el nuevo estado del sistema.
      await loadDoctor();
    }
  };

  if (!isOpen) return null;

  const availableActions = repairPlan?.actions.filter((action) => action.available) ?? [];
  const hasActions = (repairPlan?.actions.length ?? 0) > 0;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4 backdrop-blur-sm"
      onClick={onClose}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="system-doctor-title"
        onClick={(event) => event.stopPropagation()}
        className="relative flex max-h-[90vh] w-full max-w-2xl flex-col overflow-hidden rounded-2xl border border-neutral-800 bg-neutral-900 shadow-2xl"
      >
        {/* Header */}
        <div className="flex items-center justify-between border-b border-neutral-800 bg-neutral-950/70 px-6 py-4">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-amber-600/20 text-amber-400">
              <Wrench className="h-4 w-4" />
            </div>
            <div>
              <h3
                id="system-doctor-title"
                className="text-sm font-bold text-neutral-100"
              >
                Diagnóstico y Reparación del Sistema
              </h3>
              <p className="text-[11px] text-neutral-400">
                Comprueba dependencias, Wine y D3DX11 · No instala nada hasta que lo confirmes
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            aria-label="Cerrar diagnóstico del sistema"
            className="rounded-lg p-1.5 text-neutral-400 hover:bg-neutral-800 hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Content */}
        <div className="flex-1 overflow-y-auto p-6 space-y-5 text-xs">
          {firstRun && (
            <div className="flex items-start gap-3 rounded-xl border border-rose-500/40 bg-gradient-to-r from-rose-950/50 via-neutral-900 to-neutral-900 p-4 text-neutral-200">
              <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-rose-600/20 text-rose-400">
                <Sparkles className="h-4 w-4" />
              </div>
              <div>
                <p className="font-bold text-neutral-100">
                  Primera ejecución: revisemos lo necesario para jugar
                </p>
                <p className="mt-1 text-[11px] leading-relaxed text-neutral-300">
                  Este diagnóstico solo comprueba dependencias, Wine y D3DX11; no instala
                  nada automáticamente. Se pedirá permiso de administrador únicamente si
                  pulsás «Instalar todo lo necesario» y luego confirmás «Sí, reparar ahora».
                </p>
              </div>
            </div>
          )}

          {loading && (
            <div className="flex items-center gap-3 rounded-xl border border-neutral-800 bg-neutral-950/70 p-4 text-neutral-300">
              <Loader2 className="h-4 w-4 animate-spin text-amber-400" />
              <span>Consultando <code className="font-mono text-amber-300">cli doctor</code>…</span>
            </div>
          )}

          {doctorError && !loading && (
            <div className="rounded-xl border border-rose-500/40 bg-rose-950/30 p-4 text-rose-200">
              <div className="flex items-center gap-2 font-semibold text-rose-300">
                <AlertCircle className="h-4 w-4" />
                <span>No se pudo completar el diagnóstico</span>
              </div>
              <p className="mt-1 break-all font-mono text-[11px] text-rose-200/90">
                {doctorError}
              </p>
            </div>
          )}

          {/* Independiente del diagnóstico: si `cli doctor` y `cli repair` fallan
              a la vez, el error del plan también debe quedar visible. */}
          {planError && (
            <div className="rounded-xl border border-rose-500/40 bg-rose-950/30 p-4 text-rose-200">
              <div className="flex items-center gap-2 font-semibold text-rose-300">
                <AlertCircle className="h-4 w-4" />
                <span>No se pudo preparar el plan</span>
              </div>
              <p className="mt-1 break-all font-mono text-[11px]">{planError}</p>
            </div>
          )}

          {report && !loading && (
            <>
              {/* Distro + package manager */}
              <div className="flex items-center justify-between gap-3 rounded-xl border border-neutral-800 bg-neutral-950/70 p-4">
                <div className="min-w-0">
                  <p className="text-[10px] uppercase tracking-wider text-neutral-500">
                    Sistema detectado
                  </p>
                  <p className="truncate font-semibold text-neutral-100">
                    {report.distro.name}
                  </p>
                  <p className="text-[11px] text-neutral-400">
                    Gestor de paquetes:{' '}
                    <span className="font-mono text-rose-300">
                      {report.distro.package_manager}
                    </span>
                  </p>
                </div>
                <span
                  className={`shrink-0 rounded-md border px-2 py-1 text-[10px] font-semibold ${
                    report.all_required_ok
                      ? 'border-emerald-500/40 bg-emerald-950/40 text-emerald-300'
                      : 'border-rose-500/40 bg-rose-950/40 text-rose-300'
                  }`}
                >
                  {report.all_required_ok ? 'Dependencias OK' : 'Faltan dependencias'}
                </span>
              </div>

              {/* Checks */}
              <div className="space-y-2">
                {report.checks.map((check) => (
                  <div
                    key={check.id}
                    className="flex items-start gap-3 rounded-xl border border-neutral-800 bg-neutral-950/60 p-3.5"
                  >
                    <span
                      className={`mt-0.5 shrink-0 rounded-md border px-2 py-0.5 text-[10px] font-bold ${
                        check.status === 'ok'
                          ? 'border-emerald-500/40 bg-emerald-950/40 text-emerald-300'
                          : 'border-rose-500/40 bg-rose-950/40 text-rose-300'
                      }`}
                    >
                      {check.status === 'ok' ? 'OK' : 'FALTA'}
                    </span>
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="font-semibold text-neutral-100">
                          {check.label}
                        </span>
                        {!check.required && (
                          <span className="rounded border border-neutral-700 bg-neutral-800/60 px-1.5 py-0.5 text-[10px] text-neutral-400">
                            Opcional
                          </span>
                        )}
                      </div>
                      <p className="mt-0.5 break-all font-mono text-[11px] text-neutral-400">
                        {check.detail}
                      </p>
                      {check.status !== 'ok' && check.fix && (
                        <p className="mt-1 text-[11px] text-amber-300/90">
                          Sugerencia: <code className="font-mono">{check.fix}</code>
                        </p>
                      )}
                    </div>
                  </div>
                ))}
              </div>

              {/* D3DX11 / th175 */}
              <div
                className={`rounded-xl border p-4 space-y-2 ${
                  report.th175_ready
                    ? 'border-emerald-500/40 bg-emerald-950/20'
                    : 'border-amber-500/40 bg-amber-950/20'
                }`}
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2 font-semibold text-neutral-100">
                    <CheckCircle2
                      className={`h-4 w-4 ${
                        report.th175_ready ? 'text-emerald-400' : 'text-amber-400'
                      }`}
                    />
                    <span>D3DX11 (th175)</span>
                  </div>
                  <span
                    className={`rounded-md border px-2 py-0.5 text-[10px] font-bold ${
                      report.th175_ready
                        ? 'border-emerald-500/40 bg-emerald-950/40 text-emerald-300'
                        : 'border-amber-500/40 bg-amber-950/40 text-amber-300'
                    }`}
                  >
                    {report.th175_ready ? 'th175 listo' : 'th175 necesita D3DX11'}
                  </span>
                </div>
                <p className="text-[11px] leading-relaxed text-neutral-300">
                  {report.th175_ready
                    ? 'La DLL d3dx11_43 está presente en el prefijo Wine; th175 puede iniciarse.'
                    : 'Falta d3dx11_43.dll en el prefijo Wine. th175 no arrancará hasta instalarla.'}
                </p>
                <p className="break-all font-mono text-[11px] text-neutral-400">
                  Prefijo: {report.d3dx11.prefix}
                </p>
                <p className="break-all font-mono text-[11px] text-neutral-400">
                  DLL: {report.d3dx11.path || 'no encontrada'}
                </p>
              </div>

              {/* DXVK: renderizador de los juegos */}
              {report.dxvk && (
                <div
                  className={`rounded-xl border p-4 space-y-1.5 ${
                    report.dxvk.status === 'ok'
                      ? 'border-emerald-500/40 bg-emerald-950/20'
                      : 'border-amber-500/40 bg-amber-950/20'
                  }`}
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-2 font-semibold text-neutral-100">
                      <CheckCircle2
                        className={`h-4 w-4 ${
                          report.dxvk.status === 'ok' ? 'text-emerald-400' : 'text-amber-400'
                        }`}
                      />
                      <span>DXVK (rendimiento gráfico)</span>
                    </div>
                    <span
                      className={`rounded-md border px-2 py-0.5 text-[10px] font-bold ${
                        report.dxvk.status === 'ok'
                          ? 'border-emerald-500/40 bg-emerald-950/40 text-emerald-300'
                          : 'border-amber-500/40 bg-amber-950/40 text-amber-300'
                      }`}
                    >
                      {report.dxvk.status === 'ok' ? 'Activo' : 'No instalado'}
                    </span>
                  </div>
                  <p className="text-[11px] leading-relaxed text-neutral-300">{report.dxvk.detail}</p>
                </div>
              )}

              {/* Repair plan */}
              <div className="space-y-3 border-t border-neutral-800 pt-4">
                <div className="flex items-center justify-between gap-3">
                  <h4 className="text-xs font-bold text-neutral-100">
                    Plan de reparación
                  </h4>
                  {!repairPlan && (
                    <button
                      onClick={prepareRepair}
                      disabled={planLoading || repairing}
                      aria-label="Preparar plan de reparación sin ejecutarlo"
                      className="flex items-center gap-1.5 rounded-lg border border-neutral-700 bg-neutral-800 px-3 py-1.5 text-xs font-semibold text-neutral-200 transition-colors hover:bg-neutral-700 hover:text-white disabled:cursor-not-allowed disabled:opacity-50"
                    >
                      {planLoading ? (
                        <Loader2 className="h-3.5 w-3.5 animate-spin" />
                      ) : (
                        <ShieldAlert className="h-3.5 w-3.5 text-amber-400" />
                      )}
                      <span>{planLoading ? 'Preparando…' : 'Preparar reparación'}</span>
                    </button>
                  )}
                </div>

                <p className="text-[11px] leading-relaxed text-neutral-400">
                  «Preparar reparación» solo consulta <code className="font-mono text-rose-300">cli repair</code> y
                  muestra las acciones previstas. No modifica el sistema.
                </p>

                {repairPlan && !hasActions && (
                  <div className="flex items-start gap-2 rounded-xl border border-emerald-500/40 bg-emerald-950/20 p-3.5 text-emerald-200">
                    <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-emerald-400" />
                    <div>
                      <p className="font-semibold">Todo listo para jugar</p>
                      <p className="text-[11px] text-emerald-200/80">
                        No hay acciones de reparación pendientes.
                      </p>
                    </div>
                  </div>
                )}

                {repairPlan && hasActions && (
                  <div className="space-y-2">
                    {repairPlan.actions.map((action) => (
                      <div
                        key={action.id}
                        className="rounded-xl border border-neutral-800 bg-neutral-950/60 p-3.5 space-y-1.5"
                      >
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="font-semibold text-neutral-100">
                            {action.label}
                          </span>
                          <span
                            className={`rounded border px-1.5 py-0.5 text-[10px] font-semibold ${
                              action.available
                                ? 'border-sky-500/40 bg-sky-950/40 text-sky-300'
                                : 'border-neutral-700 bg-neutral-800/60 text-neutral-400'
                            }`}
                          >
                            {action.available ? 'Disponible' : 'No disponible automáticamente'}
                          </span>
                        </div>
                        <div className="flex flex-wrap items-center gap-2 text-[10px]">
                          {action.requires_root && (
                            <span className="flex items-center gap-1 rounded border border-amber-500/30 bg-amber-950/30 px-1.5 py-0.5 text-amber-300">
                              <KeyRound className="h-3 w-3" />
                              Requiere administrador
                            </span>
                          )}
                          {action.needs_network && (
                            <span className="flex items-center gap-1 rounded border border-sky-500/30 bg-sky-950/30 px-1.5 py-0.5 text-sky-300">
                              <Network className="h-3 w-3" />
                              Requiere internet
                            </span>
                          )}
                        </div>
                        {action.packages && action.packages.length > 0 && (
                          <p className="text-[11px] text-neutral-400">
                            Paquetes:{' '}
                            <span className="font-mono text-neutral-300">
                              {action.packages.join(', ')}
                            </span>
                          </p>
                        )}
                        {action.command.length > 0 && (
                          <p className="break-all font-mono text-[10px] text-neutral-500">
                            {action.command.join(' ')}
                          </p>
                        )}
                        {action.note && (
                          <p className="rounded-lg border border-amber-500/20 bg-amber-950/20 px-2 py-1 text-[11px] leading-relaxed text-amber-200/90">
                            {action.note}
                          </p>
                        )}
                      </div>
                    ))}
                  </div>
                )}

                {confirming && (
                  <div className="rounded-xl border border-amber-500/40 bg-amber-950/30 p-4 space-y-3">
                    <div className="flex items-center gap-2 font-semibold text-amber-200">
                      <KeyRound className="h-4 w-4 text-amber-400" />
                      <span>Se pedirá la contraseña de administrador</span>
                    </div>
                    <p className="text-[11px] leading-relaxed text-amber-100/90">
                      Se ejecutarán las {availableActions.length} acción(es) disponibles. Algunas
                      pueden descargar paquetes o la DLL D3DX11 desde internet.
                    </p>
                    <div className="flex items-center justify-end gap-2">
                      <button
                        onClick={() => setConfirming(false)}
                        className="rounded-lg border border-neutral-700 px-3 py-1.5 text-xs font-medium text-neutral-300 transition-colors hover:bg-neutral-800"
                      >
                        Cancelar
                      </button>
                      <button
                        onClick={executeRepair}
                        aria-label="Confirmar y ejecutar la reparación ahora"
                        className="flex items-center gap-1.5 rounded-lg bg-rose-600 px-4 py-1.5 text-xs font-semibold text-white shadow transition-all hover:bg-rose-500"
                      >
                        <Play className="h-3.5 w-3.5 fill-current" />
                        Sí, reparar ahora
                      </button>
                    </div>
                  </div>
                )}

                {repairing && (
                  <div className="flex items-center gap-3 rounded-xl border border-sky-500/40 bg-sky-950/30 p-4 text-sky-200">
                    <Loader2 className="h-4 w-4 shrink-0 animate-spin text-sky-400" />
                    <div className="min-w-0 flex-1">
                      <p className="font-semibold text-sky-300">
                        {repairStep
                          ? `Paso ${repairStep.index} de ${repairStep.total}: ${repairStep.label}`
                          : 'Reparación en curso…'}
                      </p>
                      {repairStep && (
                        <div
                          className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-neutral-800"
                          role="progressbar"
                          aria-valuemin={0}
                          aria-valuemax={repairStep.total}
                          aria-valuenow={repairStep.index - 1}
                        >
                          <div
                            className="h-full rounded-full bg-sky-500 transition-all duration-500"
                            style={{ width: `${((repairStep.index - 1) / repairStep.total) * 100}%` }}
                          />
                        </div>
                      )}
                      <p className="mt-1.5 text-[11px] text-sky-200/80">
                        Esto puede tardar varios minutos si el gestor de paquetes descarga
                        actualizaciones. La aplicación sigue respondiendo.
                      </p>
                    </div>
                  </div>
                )}

                {repairError && (
                  <div className="rounded-xl border border-rose-500/40 bg-rose-950/30 p-3.5 text-rose-200">
                    <div className="flex items-center gap-2 font-semibold text-rose-300">
                      <AlertCircle className="h-4 w-4" />
                      <span>La reparación falló</span>
                    </div>
                    <p className="mt-1 whitespace-pre-wrap break-all font-mono text-[11px]">
                      {repairError}
                    </p>
                  </div>
                )}

                {repairResult && (
                  <div className="space-y-2">
                    <div
                      className={`flex items-center gap-2 rounded-xl border p-3.5 font-semibold ${
                        repairResult.success
                          ? 'border-emerald-500/40 bg-emerald-950/20 text-emerald-200'
                          : 'border-amber-500/40 bg-amber-950/20 text-amber-200'
                      }`}
                    >
                      {repairResult.success ? (
                        <CheckCircle2 className="h-4 w-4 text-emerald-400" />
                      ) : (
                        <AlertCircle className="h-4 w-4 text-amber-400" />
                      )}
                      <span className="flex-1">
                        {repairResult.success
                          ? 'Reparación completada sin errores.'
                          : 'La reparación terminó con incidencias.'}
                      </span>
                      {!repairResult.success && (
                        <button
                          onClick={executeRepair}
                          disabled={repairing}
                          className="flex items-center gap-1.5 rounded-lg bg-amber-600 px-3 py-1.5 text-xs font-semibold text-white transition-colors hover:bg-amber-500 disabled:opacity-50"
                        >
                          <RefreshCw className="h-3.5 w-3.5" />
                          Reintentar
                        </button>
                      )}
                    </div>

                    {(repairResult.results || []).map((result) => (
                      <div
                        key={result.id}
                        className="rounded-xl border border-neutral-800 bg-neutral-950/60 p-3.5 space-y-1.5"
                      >
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="font-semibold text-neutral-100">
                            {repairResult.plan?.actions.find((a) => a.id === result.id)?.label ?? result.id}
                          </span>
                          <span
                            className={`rounded border px-1.5 py-0.5 text-[10px] font-bold ${resultStatusClass[result.status]}`}
                          >
                            {resultStatusLabel[result.status]}
                          </span>
                        </div>
                        {result.hint && (
                          <p className="text-xs text-amber-200">{result.hint}</p>
                        )}
                        {result.status === 'skipped' && (result.error || result.output) && (
                          <p className="text-[11px] text-neutral-400">{result.error || result.output}</p>
                        )}
                        {result.status !== 'skipped' && (result.error || result.output) && (
                          <details className="text-[10px] text-neutral-500">
                            <summary className="cursor-pointer select-none hover:text-neutral-300">
                              Detalle técnico
                            </summary>
                            <p className="mt-1 max-h-32 overflow-y-auto whitespace-pre-wrap break-all font-mono text-neutral-400">
                              {[result.error, result.output].filter(Boolean).join('\n')}
                            </p>
                          </details>
                        )}
                      </div>
                    ))}
                  </div>
                )}
              </div>
            </>
          )}

          {!report && !loading && !doctorError && (
            <div className="flex items-center gap-2 rounded-xl border border-neutral-800 bg-neutral-950/70 p-4 text-neutral-400">
              <MinusCircle className="h-4 w-4" />
              <span>Sin datos de diagnóstico todavía.</span>
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-neutral-800 bg-neutral-950/70 px-6 py-4">
          <button
            onClick={loadDoctor}
            disabled={loading || repairing}
            aria-label="Volver a comprobar el diagnóstico del sistema"
            className="flex items-center gap-1.5 rounded-lg border border-neutral-700 px-3.5 py-2 text-xs font-medium text-neutral-300 transition-colors hover:bg-neutral-800 disabled:cursor-not-allowed disabled:opacity-50"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? 'animate-spin' : ''}`} />
            <span>Volver a comprobar</span>
          </button>

          <div className="flex items-center gap-2.5">
            {repairPlan && hasActions && availableActions.length > 0 && !confirming && !repairing && (
              <button
                onClick={() => setConfirming(true)}
                aria-label={firstRun ? 'Instalar todo lo necesario' : 'Reparar ahora'}
                className={`flex items-center gap-1.5 rounded-lg bg-rose-600 font-semibold text-white shadow transition-all hover:bg-rose-500 ${
                  firstRun ? 'px-5 py-3 text-sm' : 'px-4 py-2 text-xs'
                }`}
              >
                <Play className={firstRun ? 'h-4 w-4 fill-current' : 'h-3.5 w-3.5 fill-current'} />
                <span>{firstRun ? 'Instalar todo lo necesario' : 'Reparar ahora'}</span>
              </button>
            )}
            {repairPlan && hasActions && availableActions.length === 0 && (
              <span className="text-[11px] text-amber-300">
                No hay acciones ejecutables automáticamente. Revisa las notas.
              </span>
            )}
            <button
              onClick={onClose}
              className="rounded-lg bg-neutral-800 px-4 py-2 text-xs font-medium text-neutral-200 transition-colors hover:bg-neutral-700"
            >
              Cerrar
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
