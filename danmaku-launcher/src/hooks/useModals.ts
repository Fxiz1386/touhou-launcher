import { useCallback, useEffect, useRef, useState } from 'react';
import { canCloseModal, type ModalId } from '../utils/modalLogic.ts';

/**
 * Un solo modal abierto a la vez. En la primera ejecución el Diagnóstico se
 * abre solo y, al cerrarlo, se registra el fin de la primera ejecución.
 */
export function useModals() {
  const [isFirstRun, setIsFirstRun] = useState(() => window.danmakuAPI?.isFirstRun ?? false);
  const firstRunHandledRef = useRef(false);
  const [openModal, setOpenModal] = useState<ModalId | null>(() =>
    window.danmakuAPI?.isFirstRun ? 'doctor' : null
  );
  const [bundleBusy, setBundleBusy] = useState(false);

  // El arranque detectó componentes obligatorios ausentes: abrir el Diagnóstico.
  useEffect(() => {
    const unsubscribe = window.danmakuAPI?.onOpenSystemDoctor?.(() => setOpenModal('doctor'));
    return () => unsubscribe?.();
  }, []);

  const completeFirstRun = useCallback(() => {
    if (!isFirstRun || firstRunHandledRef.current) return;
    firstRunHandledRef.current = true;
    window.danmakuAPI?.completeFirstRun?.().catch((err) => {
      console.warn('No se pudo registrar el fin de la primera ejecución:', err);
    });
    setIsFirstRun(false);
  }, [isFirstRun]);

  const open = useCallback((id: ModalId) => setOpenModal(id), []);

  const close = useCallback(() => {
    if (!canCloseModal(openModal, { bundleBusy })) return;
    if (openModal === 'doctor') completeFirstRun();
    setOpenModal(null);
  }, [openModal, bundleBusy, completeFirstRun]);

  return {
    openModal,
    isOpen: (id: ModalId) => openModal === id,
    open,
    close,
    isFirstRun,
    setBundleBusy,
  };
}
