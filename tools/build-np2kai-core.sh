#!/usr/bin/env bash
# Compila el núcleo np2kai (PC-98, TH01–TH05) con el parche de entrada dual
# (tools/np2kai-dual-input.patch: las flechas físicas también llegan junto a
# WASD) dentro de un contenedor Debian 12, para que el .so funcione en distros
# con glibc antigua (Ubuntu 22.04/24.04, Debian 12). El núcleo del sistema de
# una distro nueva (Fedora 44: glibc 2.43) no carga fuera de ella.
#
# Salida: ${XDG_CACHE_HOME:-~/.cache}/touhou-build/np2kai/np2kai_libretro.so
# (imprime la ruta en la última línea).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PATCH="${SCRIPT_DIR}/np2kai-dual-input.patch"
CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/touhou-build"
SRC="${CACHE}/np2kai-src"
OUT_DIR="${CACHE}/np2kai"
IMAGE="${TOUHOU_BACKEND_IMAGE:-docker.io/library/rust:bookworm}"
REPO="https://github.com/AZO234/NP2kai.git"

if command -v podman >/dev/null 2>&1; then
    CLI=podman
    USERNS=(--userns=keep-id)
elif command -v docker >/dev/null 2>&1; then
    CLI=docker
    USERNS=()
else
    echo "Hace falta podman o docker para compilar el núcleo compatible." >&2
    exit 1
fi

mkdir -p "${OUT_DIR}"
if [ ! -d "${SRC}/.git" ]; then
    git clone -q --depth 200 "${REPO}" "${SRC}"
fi
# Árbol limpio + parche (idempotente).
git -C "${SRC}" checkout -q -- .
git -C "${SRC}" clean -qfdx
git -C "${SRC}" apply "${PATCH}"

"${CLI}" run --rm "${USERNS[@]}" -v "${SRC}":/np2:Z -w /np2/sdl "${IMAGE}" \
    bash -c 'make -f Makefile.libretro -j"$(nproc)" >/tmp/np2kai-build.log 2>&1 || { tail -20 /tmp/np2kai-build.log; exit 1; }'

cp "${SRC}/sdl/np2kai_libretro.so" "${OUT_DIR}/np2kai_libretro.so"
MAX_GLIBC="$(objdump -T "${OUT_DIR}/np2kai_libretro.so" | grep -oE 'GLIBC_[0-9.]+' | sort -Vu | tail -1)"
echo "np2kai compilado (requiere ${MAX_GLIBC})" >&2
echo "${OUT_DIR}/np2kai_libretro.so"
