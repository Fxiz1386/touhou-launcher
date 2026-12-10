import { Gamepad2, Terminal, FolderArchive, Archive, Play, Flame, Settings2, Wrench } from 'lucide-react';

interface NavbarProps {
  onOpenLogConsole: () => void;
  onOpenZipInstaller: () => void;
  onOpenBundleImport: () => void;
  /** Preferencias del launcher (tema, fondo, al jugar, mando…). */
  onOpenPreferences: () => void;
  gamepadConnected: boolean;
  /** Avisos importantes del sistema (punto en «Sistema»). */
  systemWarnings: number;
  onQuickLaunch: () => void;
  /** Code of the selected game, or null when there is no valid selection. */
  quickLaunchGameName: string | null;
  /** False when the selected game is not installed (button rendered disabled). */
  quickLaunchEnabled: boolean;
  onOpenSystemDoctor: () => void;
}

export default function Navbar({
  onOpenLogConsole,
  onOpenZipInstaller,
  onOpenBundleImport,
  onOpenPreferences,
  gamepadConnected,
  systemWarnings,
  onQuickLaunch,
  quickLaunchGameName,
  quickLaunchEnabled,
  onOpenSystemDoctor,
}: NavbarProps) {
  return (
    <header className="sticky top-0 z-30 flex h-16 w-full items-center justify-between gap-8 border-b border-line bg-page/85 px-6 backdrop-blur-md">
      {/* Zone 1: Single text wordmark */}
      <div className="flex items-center gap-3 shrink-0">
        <div
          tabIndex={0}
          aria-describedby="launcher-disclaimer"
          className="group relative flex items-center gap-2.5 text-left rounded-lg outline-none focus-visible:ring-2 focus-visible:ring-rose-400 cursor-help"
        >
          <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-gradient-to-br from-rose-600 to-red-800 text-on-accent shadow-md shadow-rose-900/30 ring-1 ring-rose-400/30 group-hover:scale-105 transition-transform">
            <Flame className="h-5 w-5" />
          </div>
          <div className="flex flex-col">
            <span className="font-sans text-base font-bold tracking-tight text-ink whitespace-nowrap">
              TOUHOU LAUNCHER
            </span>
            <span className="text-xs font-mono text-muted -mt-1 tracking-wider uppercase">
              東方PROJECT · PARA LINUX · FAN-MADE
            </span>
          </div>

          {/* Aviso legal / créditos a ZUN: aparece al pasar el ratón o al enfocar con teclado. */}
          <div
            id="launcher-disclaimer"
            role="tooltip"
            className="pointer-events-none invisible absolute left-0 top-full z-50 mt-3 w-80 rounded-xl border border-line-strong bg-surface/95 p-4 text-xs leading-relaxed text-ink-soft opacity-0 shadow-2xl shadow-black/60 backdrop-blur-md transition-opacity duration-150 group-hover:visible group-hover:opacity-100 group-focus-visible:visible group-focus-visible:opacity-100"
          >
            <p className="mb-2 font-semibold text-ink">Launcher no oficial, hecho por fans</p>
            <p>
              Este proyecto <strong className="text-ink">no está afiliado ni respaldado</strong> por
              ZUN ni por Team Shanghai Alice.
            </p>
            <p className="mt-2">
              Touhou Project, sus juegos, personajes, música e ilustraciones son obra de{' '}
              <strong className="text-rose-300">ZUN (上海アリス幻樂団)</strong>, que conserva todos sus derechos.
            </p>
            <p className="mt-2">
              El launcher no incluye ni distribuye ningún juego: usa tus propias copias. Si te gusta Touhou, apoya a
              ZUN comprando sus juegos originales.
            </p>
          </div>
        </div>
      </div>

      {/* Zone 2: Navigation links */}
      <nav aria-label="Navegación principal" className="hidden md:flex items-center gap-6 text-sm font-medium">
        {/* La biblioteca es la única vista: indicador fijo, no una pestaña. */}
        <span
          aria-current="page"
          className="flex items-center gap-1.5 whitespace-nowrap py-1 text-rose-400 border-b-2 border-rose-500 font-semibold"
        >
          Biblioteca
        </span>

        <button
          onClick={onOpenZipInstaller}
          className="flex items-center gap-1.5 text-ink-soft hover:text-ink transition-colors whitespace-nowrap py-1"
        >
          <FolderArchive className="h-4 w-4" />
          <span>Instalar ZIP</span>
        </button>

        <button
          onClick={onOpenBundleImport}
          className="flex items-center gap-1.5 text-ink-soft hover:text-ink transition-colors whitespace-nowrap py-1"
        >
          <Archive className="h-4 w-4" />
          <span>Importar juegos</span>
        </button>

        <button
          onClick={onOpenLogConsole}
          className="flex items-center gap-1.5 text-ink-soft hover:text-ink transition-colors whitespace-nowrap py-1"
        >
          <Terminal className="h-4 w-4" />
          <span>Consola de Registros</span>
        </button>
      </nav>

      {/* Zone 3: 1 Primary Action + Utility Controls */}
      <div className="flex items-center gap-2.5 shrink-0">
        {/* Diagnóstico: con punto si el sistema tiene avisos */}
        <button
          onClick={onOpenSystemDoctor}
          title={systemWarnings > 0 ? `Diagnóstico: ${systemWarnings} aviso(s) del sistema` : 'Diagnóstico y reparación del sistema'}
          aria-label={
            systemWarnings > 0
              ? `Abrir diagnóstico y reparación del sistema (${systemWarnings} avisos)`
              : 'Abrir diagnóstico y reparación del sistema'
          }
          className="relative flex items-center gap-1.5 rounded-lg border border-line bg-surface/60 hover:text-ink-2 px-2.5 py-1.5 text-xs text-muted transition-colors"
        >
          <Wrench className="h-3.5 w-3.5 text-amber-400" />
          <span className="hidden lg:inline text-xs font-medium">Sistema</span>
          {systemWarnings > 0 && (
            <span className="absolute -right-1 -top-1 h-2.5 w-2.5 rounded-full bg-amber-400 ring-2 ring-page" aria-hidden="true" />
          )}
        </button>

        {/* Mando: solo como indicador cuando hay uno conectado */}
        {gamepadConnected && (
          <span
            title="Mando conectado"
            className="flex items-center gap-1.5 rounded-lg border border-emerald-500/40 bg-emerald-950/40 px-2.5 py-1.5 text-xs text-emerald-300"
          >
            <Gamepad2 className="h-3.5 w-3.5" />
            <span className="sr-only">Mando conectado</span>
          </span>
        )}

        {/* Preferencias del launcher */}
        <button
          onClick={onOpenPreferences}
          title="Preferencias"
          aria-label="Abrir preferencias"
          className="rounded-lg border border-line bg-surface/60 p-1.5 text-muted transition-colors hover:text-ink-2"
        >
          <Settings2 className="h-4 w-4" />
        </button>

        {/* Primary Action Button (hidden when there is no valid selection) */}
        {quickLaunchGameName && (
          <button
            onClick={quickLaunchEnabled ? onQuickLaunch : undefined}
            disabled={!quickLaunchEnabled}
            title={
              quickLaunchEnabled
                ? `Jugar ${quickLaunchGameName}`
                : `${quickLaunchGameName} no está instalado`
            }
            aria-label={
              quickLaunchEnabled
                ? `Jugar ${quickLaunchGameName}`
                : `${quickLaunchGameName} no está instalado`
            }
            className={`flex items-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold shadow-md shadow-rose-950/40 transition-all whitespace-nowrap ${
              quickLaunchEnabled
                ? 'bg-rose-600 hover:bg-rose-500 active:scale-95 text-on-accent'
                : 'cursor-not-allowed bg-raised/70 text-subtle ring-1 ring-line-strong/60 opacity-70'
            }`}
          >
            <Play className="h-3.5 w-3.5 fill-current" />
            <span>
              {quickLaunchEnabled
                ? `Jugar ${quickLaunchGameName}`
                : `${quickLaunchGameName} no está instalado`}
            </span>
          </button>
        )}
      </div>
    </header>
  );
}
