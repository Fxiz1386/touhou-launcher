import { Gamepad2, Sparkles, Terminal, FolderArchive, Archive, Play, Flame, Sun, Moon, Wrench } from 'lucide-react';
import { DANMAKU_MODE_LABELS, type DanmakuMode } from './DanmakuCanvas.tsx';
import type { ThemeMode, EffectiveTheme } from '../utils/themeLogic.ts';

interface NavbarProps {
  onOpenRustBridge: () => void;
  onOpenZipInstaller: () => void;
  onOpenBundleImport: () => void;
  onOpenGamepadHelp: () => void;
  gamepadConnected: boolean;
  danmakuMode: DanmakuMode;
  onToggleDanmaku: () => void;
  onQuickLaunch: () => void;
  /** Code of the selected game, or null when there is no valid selection. */
  quickLaunchGameName: string | null;
  /** False when the selected game is not installed (button rendered disabled). */
  quickLaunchEnabled: boolean;
  themeMode: ThemeMode;
  effectiveTheme: EffectiveTheme;
  onOpenThemeSelector: () => void;
  onOpenSystemDoctor: () => void;
}

export default function Navbar({
  onOpenRustBridge,
  onOpenZipInstaller,
  onOpenBundleImport,
  onOpenGamepadHelp,
  gamepadConnected,
  danmakuMode,
  onToggleDanmaku,
  onQuickLaunch,
  quickLaunchGameName,
  quickLaunchEnabled,
  themeMode,
  effectiveTheme,
  onOpenThemeSelector,
  onOpenSystemDoctor,
}: NavbarProps) {
  return (
    <header className="sticky top-0 z-30 flex h-16 w-full items-center justify-between gap-8 border-b border-neutral-800 bg-neutral-950/85 px-6 backdrop-blur-md">
      {/* Zone 1: Single text wordmark */}
      <div className="flex items-center gap-3 shrink-0">
        <div
          tabIndex={0}
          aria-describedby="launcher-disclaimer"
          className="group relative flex items-center gap-2.5 text-left rounded-lg outline-none focus-visible:ring-2 focus-visible:ring-rose-400 cursor-help"
        >
          <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-gradient-to-br from-rose-600 to-red-800 text-white shadow-md shadow-rose-900/30 ring-1 ring-rose-400/30 group-hover:scale-105 transition-transform">
            <Flame className="h-5 w-5" />
          </div>
          <div className="flex flex-col">
            <span className="font-sans text-base font-bold tracking-tight text-neutral-100 whitespace-nowrap">
              TOUHOU LAUNCHER
            </span>
            <span className="text-[10px] font-mono text-neutral-400 -mt-1 tracking-wider uppercase">
              東方PROJECT · PARA LINUX · FAN-MADE
            </span>
          </div>

          {/* Aviso legal / créditos a ZUN: aparece al pasar el ratón o al enfocar con teclado. */}
          <div
            id="launcher-disclaimer"
            role="tooltip"
            className="pointer-events-none invisible absolute left-0 top-full z-50 mt-3 w-80 rounded-xl border border-neutral-700 bg-neutral-900/95 p-4 text-xs leading-relaxed text-neutral-300 opacity-0 shadow-2xl shadow-black/60 backdrop-blur-md transition-opacity duration-150 group-hover:visible group-hover:opacity-100 group-focus-visible:visible group-focus-visible:opacity-100"
          >
            <p className="mb-2 font-semibold text-neutral-100">Launcher no oficial, hecho por fans</p>
            <p>
              Este proyecto <strong className="text-neutral-100">no está afiliado ni respaldado</strong> por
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
          className="flex items-center gap-1.5 text-neutral-300 hover:text-white transition-colors whitespace-nowrap py-1"
        >
          <FolderArchive className="h-4 w-4" />
          <span>Instalar ZIP</span>
        </button>

        <button
          onClick={onOpenBundleImport}
          className="flex items-center gap-1.5 text-neutral-300 hover:text-white transition-colors whitespace-nowrap py-1"
        >
          <Archive className="h-4 w-4" />
          <span>Importar juegos</span>
        </button>

        <button
          onClick={onOpenRustBridge}
          className="flex items-center gap-1.5 text-neutral-300 hover:text-white transition-colors whitespace-nowrap py-1"
        >
          <Terminal className="h-4 w-4" />
          <span>Consola de Registros</span>
        </button>
      </nav>

      {/* Zone 3: 1 Primary Action + Utility Controls */}
      <div className="flex items-center gap-2.5 shrink-0">
        {/* System diagnostic button */}
        <button
          onClick={onOpenSystemDoctor}
          title="Diagnóstico y reparación del sistema"
          aria-label="Abrir diagnóstico y reparación del sistema"
          className="flex items-center gap-1.5 rounded-lg border border-neutral-800 bg-neutral-900/60 hover:text-neutral-200 px-2.5 py-1.5 text-xs text-neutral-400 transition-colors"
        >
          <Wrench className="h-3.5 w-3.5 text-amber-400" />
          <span className="hidden lg:inline text-[11px] font-medium">Sistema</span>
        </button>

        {/* Theme mode button */}
        <button
          onClick={onOpenThemeSelector}
          title={`Tema: ${effectiveTheme === 'light' ? 'Claro' : 'Oscuro'}`}
          aria-label="Cambiar tema de la interfaz"
          className="flex items-center gap-1.5 rounded-lg border border-neutral-800 bg-neutral-900/60 hover:text-neutral-200 px-2.5 py-1.5 text-xs text-neutral-400 transition-colors"
        >
          {effectiveTheme === 'light' ? (
            <Sun className="h-3.5 w-3.5 text-amber-400" />
          ) : (
            <Moon className="h-3.5 w-3.5 text-rose-400" />
          )}
          <span className="hidden lg:inline text-[11px] font-medium">
            {effectiveTheme === 'light' ? 'Claro' : 'Oscuro'}
          </span>
        </button>

        {/* Gamepad status indicator */}
        <button
          onClick={onOpenGamepadHelp}
          title={gamepadConnected ? 'Mando conectado (Haz clic para ver mapa de botones)' : 'Conecta un mando o pulsa para ver teclas'}
          aria-label="Estado del mando y controles"
          className={`flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs transition-colors ${
            gamepadConnected
              ? 'border-emerald-500/40 bg-emerald-950/40 text-emerald-300'
              : 'border-neutral-800 bg-neutral-900/60 text-neutral-400 hover:text-neutral-200'
          }`}
        >
          <Gamepad2 className="h-3.5 w-3.5" />
          <span className="hidden sm:inline font-mono">Mando</span>
        </button>

        {/* Danmaku particle toggle */}
        <button
          onClick={onToggleDanmaku}
          title={`Fondo animado: ${DANMAKU_MODE_LABELS[danmakuMode]} (clic para cambiar)`}
          aria-label={`Cambiar fondo animado, actual: ${DANMAKU_MODE_LABELS[danmakuMode]}`}
          className={`rounded-lg border p-1.5 text-xs transition-colors ${
            danmakuMode !== 'off'
              ? 'border-rose-500/40 bg-rose-950/30 text-rose-300'
              : 'border-neutral-800 bg-neutral-900/60 text-neutral-500 hover:text-neutral-300'
          }`}
        >
          <Sparkles className="h-4 w-4" />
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
                ? 'bg-rose-600 hover:bg-rose-500 active:scale-95 text-white'
                : 'cursor-not-allowed bg-neutral-800/70 text-neutral-500 ring-1 ring-neutral-700/60 opacity-70'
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
