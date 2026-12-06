#!/usr/bin/env bash
# Lanzador de Touhou Project para Linux (DanmakuLauncher)
set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export TOUHOU_PROJECT_DIR="${SCRIPT_DIR}"
export WINEPREFIX="${SCRIPT_DIR}/pfx"
export WINEDEBUG="-all"
export WINEFSYNC=1
export WINEESYNC=1
export MESA_VK_WSI_PRESENT_MODE="immediate"

mkdir -p "${SCRIPT_DIR}/pfx" "${SCRIPT_DIR}/games"

# If invoked in CLI mode, delegate directly to the native backend
if [ "$1" = "cli" ]; then
    exec "${SCRIPT_DIR}/touhou-launcher" "$@"
fi

ELECTRON_BIN="${SCRIPT_DIR}/danmaku-launcher/node_modules/.bin/electron"
ELECTRON_DIST="${SCRIPT_DIR}/danmaku-launcher/node_modules/electron/dist"

# Nombre del proceso de la GUI: Linux lo toma del nombre del ejecutable y
# Electron se relanza desde su ruta real, así que un symlink no basta. Se usa
# un enlace duro «touhou-gui» junto al binario (mismo archivo, sin copiarlo);
# se rehace si `npm install` actualizó Electron. Si no se puede, se usa tal cual.
gui_binary() {
    local real="${ELECTRON_DIST}/electron" named="${ELECTRON_DIST}/touhou-gui"
    [ -x "$real" ] || return 1
    if [ ! "$named" -ef "$real" ]; then
        ln -f "$real" "$named" 2>/dev/null || { echo "$real"; return 0; }
    fi
    echo "$named"
}

# Launch DanmakuLauncher GUI if built and electron exists
if [ -f "${SCRIPT_DIR}/danmaku-launcher/dist/index.html" ] && [ -x "$ELECTRON_BIN" ]; then
    # Binario directo (no el wrapper de node de .bin/), así tampoco queda un
    # proceso «node» extra colgando del launcher.
    GUI_BIN="$(gui_binary || echo "$ELECTRON_BIN")"
    exec "$GUI_BIN" --no-sandbox --no-zygote --class=touhou-launcher --name=touhou-launcher "${SCRIPT_DIR}/danmaku-launcher" "$@"
fi

# Native Slint GUI launcher (built from th12-launcher/ source)
# Ensure we use the freshly built binary from th12-launcher/ source,
# not the legacy th12-launcher-bin prebuilt.
if [ -x "${SCRIPT_DIR}/touhou-launcher" ]; then
    exec "${SCRIPT_DIR}/touhou-launcher" "$@"
fi

# Last resort: legacy prebuilt binary
exec "${SCRIPT_DIR}/th12-launcher-bin" "$@"
