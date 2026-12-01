#!/usr/bin/env bash
# ==============================================================================
# Script de construcción para Touhou Project Launcher (AppImage)
# ==============================================================================
set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
BUILD_DIR="${ROOT_DIR}/build/appimage"
APP_DIR="${BUILD_DIR}/TouhouLauncher.AppDir"
OUTPUT_DIR="${ROOT_DIR}/dist"

echo "=== [1/6] Preparando entorno de construcción AppImage ==="
rm -rf "${APP_DIR}"
mkdir -p "${APP_DIR}/usr/bin" \
         "${APP_DIR}/usr/lib" \
         "${APP_DIR}/usr/share/danmaku-launcher" \
         "${APP_DIR}/usr/share/dxvk" \
         "${APP_DIR}/usr/share/icons/hicolor/512x512/apps" \
         "${OUTPUT_DIR}"

echo "=== [2/6] Compilando motor Rust (touhou-launcher) ==="
cd "${ROOT_DIR}/th12-launcher"
cargo build --release
cp "${ROOT_DIR}/th12-launcher/target/release/th12-launcher" "${APP_DIR}/usr/bin/touhou-launcher"
chmod +x "${APP_DIR}/usr/bin/touhou-launcher"

echo "=== [3/6] Compilando frontend Electron (Danmaku Launcher) ==="
cd "${ROOT_DIR}/danmaku-launcher"
npm run build

echo "Instalando archivos de Electron en el bundle..."
# Copiar el runtime completo de Electron
ELECTRON_DIST="${ROOT_DIR}/danmaku-launcher/node_modules/electron/dist"
if [ -d "${ELECTRON_DIST}" ]; then
    cp -r "${ELECTRON_DIST}"/* "${APP_DIR}/usr/bin/"
    # Asegurar permisos ejecutables en los binarios de Electron
    chmod +x "${APP_DIR}/usr/bin/electron" 2>/dev/null || true
    chmod +x "${APP_DIR}/usr/bin/chrome-sandbox" 2>/dev/null || true
    chmod +x "${APP_DIR}/usr/bin/chrome_crashpad_handler" 2>/dev/null || true
fi

# Copiar aplicación frontend y scripts de Electron
cp -r "${ROOT_DIR}/danmaku-launcher/dist" "${APP_DIR}/usr/share/danmaku-launcher/"
cp -r "${ROOT_DIR}/danmaku-launcher/electron" "${APP_DIR}/usr/share/danmaku-launcher/"
cp "${ROOT_DIR}/danmaku-launcher/package.json" "${APP_DIR}/usr/share/danmaku-launcher/"

# Copiar dependencias de producción de Node si existen
if [ -d "${ROOT_DIR}/danmaku-launcher/node_modules" ]; then
    mkdir -p "${APP_DIR}/usr/share/danmaku-launcher/node_modules"
    # Copiar solo módulos necesarios si se requieren en runtime
fi

echo "=== [4/6] Agrupando Wine, Gamescope y capas DXVK/D8VK ==="
# Bundling DXVK & D8VK
if [ -f "${ROOT_DIR}/th12-launcher/assets/d3d8.dll" ]; then
    cp "${ROOT_DIR}/th12-launcher/assets/d3d8.dll" "${APP_DIR}/usr/share/dxvk/d3d8.dll"
fi

# Extraer DLLs de DXVK desde el prefijo local de referencia si están presentes
if [ -d "${ROOT_DIR}/pfx/drive_c/windows/syswow64" ]; then
    for dll in d3d9.dll dxgi.dll d3d11.dll; do
        if [ -f "${ROOT_DIR}/pfx/drive_c/windows/syswow64/${dll}" ]; then
            cp "${ROOT_DIR}/pfx/drive_c/windows/syswow64/${dll}" "${APP_DIR}/usr/share/dxvk/${dll}"
        fi
    done
fi

# Copiar ejecutables de Wine y Gamescope del sistema o bundle
for bin_name in wine wineserver wine64 gamescope; do
    SYS_BIN="$(which "${bin_name}" 2>/dev/null || true)"
    if [ -n "${SYS_BIN}" ] && [ -x "${SYS_BIN}" ]; then
        REAL_BIN="$(readlink -f "${SYS_BIN}")"
        cp "${REAL_BIN}" "${APP_DIR}/usr/bin/${bin_name}"
        chmod +x "${APP_DIR}/usr/bin/${bin_name}"
    fi
done

# Copiar bibliotecas compartidas de Wine si están en rutas estándar
for lib_dir in /usr/lib64/wine /usr/lib/wine; do
    if [ -d "${lib_dir}" ]; then
        mkdir -p "${APP_DIR}/usr/lib/wine"
        cp -r "${lib_dir}"/* "${APP_DIR}/usr/lib/wine/" 2>/dev/null || true
        break
    fi
done

echo "=== [5/6] Instalando metadata XDG y AppRun ==="
cp "${SCRIPT_DIR}/AppRun" "${APP_DIR}/AppRun"
chmod +x "${APP_DIR}/AppRun"

cp "${SCRIPT_DIR}/touhou-launcher.desktop" "${APP_DIR}/touhou-launcher.desktop"
cp "${SCRIPT_DIR}/touhou-launcher.png" "${APP_DIR}/touhou-launcher.png"
cp "${SCRIPT_DIR}/touhou-launcher.png" "${APP_DIR}/usr/share/icons/hicolor/512x512/apps/touhou-launcher.png"
ln -sf "touhou-launcher.png" "${APP_DIR}/.DirIcon"

echo "=== [6/6] Empaquetando AppImage con appimagetool ==="
cd "${BUILD_DIR}"

APPIMAGETOOL="${BUILD_DIR}/appimagetool"
if [ ! -f "${APPIMAGETOOL}" ]; then
    echo "Descargando appimagetool independiente..."
    curl -fsSL -o "${APPIMAGETOOL}" "https://github.com/AppImage/AppImageKit/releases/download/continuous/appimagetool-x86_64.AppImage" || true
    if [ -f "${APPIMAGETOOL}" ]; then
        chmod +x "${APPIMAGETOOL}"
    fi
fi

TARGET_APPIMAGE="${OUTPUT_DIR}/TouhouLauncher-x86_64.AppImage"

if [ -x "${APPIMAGETOOL}" ]; then
    echo "Generando paquete AppImage..."
    ARCH=x86_64 "${APPIMAGETOOL}" --appimage-extract-and-run --no-appstream "${APP_DIR}" "${TARGET_APPIMAGE}" 2>/dev/null || \
    ARCH=x86_64 "${APPIMAGETOOL}" --no-appstream "${APP_DIR}" "${TARGET_APPIMAGE}" 2>/dev/null || true
fi

if [ -f "${TARGET_APPIMAGE}" ]; then
    chmod +x "${TARGET_APPIMAGE}"
    echo "✓ AppImage generado con éxito en: ${TARGET_APPIMAGE}"
else
    echo "Nota: appimagetool requirió extracción o FUSE no estaba disponible en este entorno."
    echo "El árbol AppDir autocontenido y funcional está listo en: ${APP_DIR}"
    echo "Puedes ejecutarlo directamente con: ${APP_DIR}/AppRun"
fi
