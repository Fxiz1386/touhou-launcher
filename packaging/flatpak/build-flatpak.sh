#!/usr/bin/env bash
# ==============================================================================
# Script de construcción y prueba para Touhou Project Launcher (Flatpak)
# ==============================================================================
set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/../.." && pwd)"
BUILD_DIR="${ROOT_DIR}/build/flatpak"
REPO_DIR="${BUILD_DIR}/repo"
MANIFEST="${SCRIPT_DIR}/org.touhou.DanmakuLauncher.yml"

echo "=== [1/4] Verificando dependencias previas de compilación ==="
cd "${ROOT_DIR}/th12-launcher"
cargo build --release
cp "${ROOT_DIR}/th12-launcher/target/release/th12-launcher" "${ROOT_DIR}/touhou-launcher"

cd "${ROOT_DIR}/danmaku-launcher"
npm run build

echo "=== [2/4] Verificando flatpak-builder ==="
BUILDER_CMD=""
if which flatpak-builder >/dev/null 2>&1; then
    BUILDER_CMD="flatpak-builder"
elif flatpak info org.flatpak.Builder >/dev/null 2>&1; then
    BUILDER_CMD="flatpak run org.flatpak.Builder"
fi

if [ -z "${BUILDER_CMD}" ]; then
    echo "Instalando org.flatpak.Builder a nivel de usuario..."
    flatpak install --user -y flathub org.flatpak.Builder || true
    BUILDER_CMD="flatpak run org.flatpak.Builder"
fi

mkdir -p "${BUILD_DIR}" "${REPO_DIR}"

echo "=== [3/4] Ejecutando flatpak-builder ==="
echo "Comando: ${BUILDER_CMD} --user --install --force-clean ${BUILD_DIR}/build-dir ${MANIFEST}"
cd "${SCRIPT_DIR}"
${BUILDER_CMD} --user --install --force-clean "${BUILD_DIR}/build-dir" "${MANIFEST}"

echo "=== [4/4] Finalizado con éxito ==="
echo "Para ejecutar el paquete Flatpak dentro del sandbox:"
echo "  flatpak run org.touhou.DanmakuLauncher"
