#!/usr/bin/env bash
# ==============================================================================
# Flatpak Runtime Wrapper para Touhou Project Launcher
# ==============================================================================
set -e

# Directorio persistente de datos del usuario dentro del sandbox Flatpak
# /var/data mapea automáticamente a ~/.var/app/org.touhou.DanmakuLauncher/data
export DATA_DIR="${XDG_DATA_HOME:-$HOME/.var/app/org.touhou.DanmakuLauncher/data}/touhou-launcher"
if [ ! -d "${DATA_DIR}" ]; then
    DATA_DIR="/var/data/touhou-launcher"
fi

mkdir -p "${DATA_DIR}/games" \
         "${DATA_DIR}/pfx" \
         "${DATA_DIR}/saves_backup" \
         "${DATA_DIR}/music"

export TOUHOU_PROJECT_DIR="${DATA_DIR}"
export TOUHOU_DATA_DIR="${DATA_DIR}"
export TOUHOU_TELEMETRY_DB="${DATA_DIR}/telemetry.db"
export WINEPREFIX="${WINEPREFIX:-${DATA_DIR}/pfx}"

# Rutas internas relativas al sandbox Flatpak (/app)
export PATH="/app/bin:/app/lib/wine/bin:${PATH}"
export LD_LIBRARY_PATH="/app/lib:/app/lib64:/app/lib/wine:/app/lib32:${LD_LIBRARY_PATH}"

export TOUHOU_LAUNCHER_BIN="/app/bin/touhou-launcher"
export WINE_BIN="/app/bin/wine"
export WINESERVER_BIN="/app/bin/wineserver"
export GAMESCOPE_BIN="/app/bin/gamescope"
export DXVK_PATH="/app/share/dxvk"

# Optimizaciones de latencia y sincronización de drivers gráficos
export WINEDEBUG="-all"
export WINEFSYNC=1
export WINEESYNC=1
export MESA_VK_WSI_PRESENT_MODE="immediate"
export PULSE_LATENCY_MSEC=30

# Manejo de llamadas CLI
if [ "$1" = "cli" ]; then
    shift
    exec "${TOUHOU_LAUNCHER_BIN}" cli "$@"
fi

if [ "$1" = "wine" ]; then
    shift
    exec "${WINE_BIN}" "$@"
fi

if [ "$1" = "gamescope" ]; then
    shift
    exec "${GAMESCOPE_BIN}" "$@"
fi

# Lanzar Electron con el frontend empaquetado
ELECTRON_BIN="/app/bin/electron"
if [ ! -x "${ELECTRON_BIN}" ]; then
    ELECTRON_BIN="/app/danmaku-launcher/electron"
fi

if [ -x "${ELECTRON_BIN}" ]; then
    exec "${ELECTRON_BIN}" \
        --no-sandbox \
        --no-zygote \
        --class=touhou-launcher \
        --name=touhou-launcher \
        /app/share/danmaku-launcher "$@"
fi

# La antigua GUI Slint se retiró: sin Electron no hay interfaz que abrir.
echo "Error: no se encontró la interfaz (Electron) dentro del Flatpak." >&2
exit 1
