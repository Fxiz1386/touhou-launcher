#!/usr/bin/env bash
#
# Construye el proxy dinput8.dll (32 bits) y la prueba de carga.
#
#   ./build-dll.sh
#
# Salidas:
#   th12-launcher/assets/dinput8.dll          (asset final)
#   th12-launcher/input-shim/build/dinput8.dll (copia para probar bajo Wine)
#   th12-launcher/input-shim/build/test_load.exe
#   th12-launcher/input-shim/build/test_com.exe   (ruta COM: th105/th123)
#
set -euo pipefail

CC="${CC:-i686-w64-mingw32-gcc}"

if ! command -v "$CC" >/dev/null 2>&1; then
    echo "ERROR: no se encontro '$CC'." >&2
    echo "Instala mingw-w64 para 32 bits (i686) y vuelve a intentar." >&2
    echo "En Fedora: sudo dnf install mingw32-gcc" >&2
    echo "En Debian/Ubuntu: sudo apt install gcc-mingw-w64-i686" >&2
    exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ASSETS_DIR="$(cd "$SCRIPT_DIR/.." && pwd)/assets"
BUILD_DIR="$SCRIPT_DIR/build"
FINAL_DLL="$ASSETS_DIR/dinput8.dll"
TEST_DLL="$BUILD_DIR/dinput8.dll"
TEST_EXE="$BUILD_DIR/test_load.exe"
TEST_COM_EXE="$BUILD_DIR/test_com.exe"

mkdir -p "$ASSETS_DIR" "$BUILD_DIR"

CFLAGS=(-O2 -Wall -Wextra -Werror)

echo "== Compilando $FINAL_DLL"
"$CC" -shared "${CFLAGS[@]}" \
    "$SCRIPT_DIR/dinput8_proxy.c" \
    "$SCRIPT_DIR/translate.c" \
    "$SCRIPT_DIR/dinput8.def" \
    -o "$FINAL_DLL" \
    -Wl,--enable-stdcall-fixup \
    -Wl,--no-insert-timestamp \
    -Wl,--image-base=0x676c0000 \
    -lole32 -luuid -ldxguid

cp "$FINAL_DLL" "$TEST_DLL"

echo "== Compilando $TEST_EXE"
"$CC" "${CFLAGS[@]}" \
    "$SCRIPT_DIR/test_load.c" \
    -o "$TEST_EXE" \
    -ldinput8 -ldxguid -luuid -lole32

echo "== Compilando $TEST_COM_EXE"
"$CC" "${CFLAGS[@]}" \
    "$SCRIPT_DIR/test_com.c" \
    -o "$TEST_COM_EXE" \
    -ldinput8 -ldxguid -luuid -lole32

echo "== DLL final"
sha256sum "$FINAL_DLL"
stat -c '%s bytes' "$FINAL_DLL"
echo "== Copia de prueba"
sha256sum "$TEST_DLL"
echo "== Prueba de carga"
stat -c '%s bytes' "$TEST_EXE"
