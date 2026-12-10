import { useEffect, useRef, type ReactNode } from 'react';

const FOCUSABLE =
  'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

interface ModalFrameProps {
  /** Nombre accesible del diálogo (lo anuncia el lector de pantalla). */
  label: string;
  children: ReactNode;
  /** Clic en el fondo oscuro (fuera del panel). */
  onBackdropClick?: () => void;
  blur?: 'sm' | 'md';
}

/**
 * Capa común de los modales: diálogo accesible, foco atrapado dentro (Tab /
 * Shift+Tab) y foco devuelto al elemento que lo abrió al cerrarse. Esc lo
 * gestiona App de forma global para no cerrar dos veces.
 */
export default function ModalFrame({ label, children, onBackdropClick, blur = 'sm' }: ModalFrameProps) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const previous = document.activeElement as HTMLElement | null;
    const root = ref.current;
    const focusables = () =>
      root ? [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => el.offsetParent !== null) : [];

    // Foco inicial: el primer control del panel (o el propio diálogo).
    (focusables()[0] ?? root)?.focus();

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== 'Tab' || !root) return;
      const items = focusables();
      if (items.length === 0) {
        e.preventDefault();
        return;
      }
      const first = items[0];
      const last = items[items.length - 1];
      const active = document.activeElement;
      if (e.shiftKey && (active === first || !root.contains(active))) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && (active === last || !root.contains(active))) {
        e.preventDefault();
        first.focus();
      }
    };
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('keydown', onKeyDown);
      if (previous && document.contains(previous)) previous.focus();
    };
  }, []);

  return (
    <div
      ref={ref}
      role="dialog"
      aria-modal="true"
      aria-label={label}
      tabIndex={-1}
      onClick={onBackdropClick ? (e) => e.target === e.currentTarget && onBackdropClick() : undefined}
      className={`fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4 outline-none ${
        blur === 'md' ? 'backdrop-blur-md' : 'backdrop-blur-sm'
      }`}
    >
      {children}
    </div>
  );
}
