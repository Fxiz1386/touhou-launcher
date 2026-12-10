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

FRONTEND_DIR="${ROOT_DIR}/danmaku-launcher"
DIST_DIR="${FRONTEND_DIR}/dist"
DIST_BACKUP="${FRONTEND_DIR}/.dist-backup"
BACKUP_READY=0

# Restaura el dist previo (o elimina el parcial si no había respaldo) sin
# borrar la copia válida si algo falla a mitad de camino.
restore_dist() {
    if [ "${BACKUP_READY}" -eq 1 ] && [ -d "${DIST_BACKUP}" ]; then
        local broken_dir="${FRONTEND_DIR}/dist.broken.$$"
        rm -rf "${broken_dir}"
        if [ -d "${DIST_DIR}" ] && ! mv "${DIST_DIR}" "${broken_dir}"; then
            echo "Aviso: no se pudo apartar el dist parcial; se conserva el respaldo en: ${DIST_BACKUP}" >&2
            return 0
        fi
        if mv "${DIST_BACKUP}" "${DIST_DIR}"; then
            rm -rf "${broken_dir}"
        else
            # La restauración falló: si el dist quedó ausente, recuperar el broken
            # para no dejar la interfaz sin carpeta. Nunca se borra el respaldo.
            if [ ! -d "${DIST_DIR}" ] && [ -d "${broken_dir}" ]; then
                if mv "${broken_dir}" "${DIST_DIR}"; then
                    echo "Aviso: se devolvió el dist previo a '${DIST_DIR}' para no dejar la interfaz ausente." >&2
                else
                    echo "Aviso: el dist previo quedó en '${broken_dir}'." >&2
                fi
            fi
            echo "Aviso: no se pudo restaurar ${DIST_BACKUP} en ${DIST_DIR}." >&2
            echo "La copia válida queda intacta en: ${DIST_BACKUP}" >&2
        fi
    else
        rm -rf "${DIST_DIR}"
    fi
}

echo "=== [1/6] Preparando entorno de construcción AppImage ==="
rm -rf "${APP_DIR}"
mkdir -p "${APP_DIR}/usr/bin" \
         "${APP_DIR}/usr/lib" \
         "${APP_DIR}/usr/share/danmaku-launcher" \
         "${APP_DIR}/usr/share/dxvk" \
         "${APP_DIR}/usr/share/icons/hicolor/512x512/apps" \
         "${OUTPUT_DIR}"

echo "=== [2/6] Compilando motor Rust (touhou-launcher) ==="
# El backend se enlaza contra la glibc del sistema donde se compila. Compilado
# en una distro muy nueva (Fedora 44: glibc 2.43) no arranca en Ubuntu 22.04/
# 24.04 ni en Debian 12 (QA 2026-12-06). Por eso se compila dentro de un
# contenedor Debian 12 (glibc 2.36; el binario pide 2.35). Sin podman/docker
# se compila en nativo con un aviso. TOUHOU_NATIVE_BACKEND=1 fuerza nativo.
BACKEND_IMAGE="${TOUHOU_BACKEND_IMAGE:-docker.io/library/rust:bookworm}"
BUILD_CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/touhou-build"
CONTAINER_CLI=""
if [ "${TOUHOU_NATIVE_BACKEND:-0}" != "1" ]; then
    if command -v podman >/dev/null 2>&1; then
        CONTAINER_CLI="podman"
    elif command -v docker >/dev/null 2>&1; then
        CONTAINER_CLI="docker"
    fi
fi
cd "${ROOT_DIR}/th12-launcher"
if [ -n "${CONTAINER_CLI}" ]; then
    echo "Compilando dentro de ${BACKEND_IMAGE} (${CONTAINER_CLI}) para compatibilidad con distros más antiguas..."
    mkdir -p "${BUILD_CACHE}/cargo-registry" "${BUILD_CACHE}/target-bookworm"
    USERNS=()
    [ "${CONTAINER_CLI}" = "podman" ] && USERNS=(--userns=keep-id)
    "${CONTAINER_CLI}" run --rm "${USERNS[@]}" \
        -v "${ROOT_DIR}/th12-launcher":/src:Z \
        -v "${BUILD_CACHE}/cargo-registry":/usr/local/cargo/registry:Z \
        -v "${BUILD_CACHE}/target-bookworm":/target:Z \
        -e CARGO_TARGET_DIR=/target -w /src \
        "${BACKEND_IMAGE}" cargo build --release
    BACKEND_BIN="${BUILD_CACHE}/target-bookworm/release/th12-launcher"
else
    echo "AVISO: sin podman/docker; el backend se compila en nativo y solo"
    echo "       funcionará en distros con una glibc igual o más nueva que esta."
    cargo build --release
    BACKEND_BIN="${ROOT_DIR}/th12-launcher/target/release/th12-launcher"
fi
MAX_GLIBC="$(objdump -T "${BACKEND_BIN}" 2>/dev/null | grep -oE 'GLIBC_[0-9.]+' | sort -Vu | tail -1)"
echo "Backend: requiere ${MAX_GLIBC:-glibc desconocida}"
if [ -n "${CONTAINER_CLI}" ] && [ -n "${MAX_GLIBC}" ] && \
   [ "$(printf '%s\n%s\n' "${MAX_GLIBC#GLIBC_}" "2.36" | sort -V | tail -1)" != "2.36" ]; then
    echo "ERROR: el backend pide ${MAX_GLIBC} (> 2.36); no arrancaría en Debian 12/Ubuntu 22.04." >&2
    exit 1
fi
cp "${BACKEND_BIN}" "${APP_DIR}/usr/bin/touhou-launcher"
chmod +x "${APP_DIR}/usr/bin/touhou-launcher"

echo "=== [3/6] Compilando frontend Electron (Danmaku Launcher) ==="
cd "${ROOT_DIR}/danmaku-launcher"

# Respaldo hermano en el mismo filesystem ANTES de npm install/build.
# Solo se respalda un dist con interfaz válida (index.html). Si el dist
# actual está parcial, nunca se pisa un respaldo válido ya existente.
if [ -d "${DIST_DIR}" ]; then
    if [ -f "${DIST_DIR}/index.html" ]; then
        rm -rf "${DIST_BACKUP}"
        if cp -a "${DIST_DIR}" "${DIST_BACKUP}"; then
            BACKUP_READY=1
        else
            echo "Error: no se pudo respaldar danmaku-launcher/dist; se aborta sin tocar el AppImage anterior." >&2
            rm -rf "${DIST_BACKUP}"
            exit 1
        fi
    elif [ -d "${DIST_BACKUP}" ]; then
        BACKUP_READY=1
        echo "Aviso: el dist actual está incompleto (sin index.html); se conserva el respaldo válido existente en: ${DIST_BACKUP}" >&2
    else
        BACKUP_READY=0
        echo "Aviso: el dist actual está incompleto (sin index.html) y no hay respaldo; si el build falla se eliminará el dist parcial." >&2
    fi
fi

if [ ! -d node_modules ]; then
    echo "Instalando dependencias de la interfaz (npm install)..."
    if ! npm install; then
        if ! npm install --legacy-peer-deps; then
            restore_dist
            echo "Error: 'npm install' falló; se aborta sin generar un AppImage." >&2
            exit 1
        fi
    fi
fi

if ! npm run build; then
    restore_dist
    echo "Error: 'npm run build' falló; se aborta sin generar un AppImage." >&2
    exit 1
fi

if [ ! -f "${DIST_DIR}/index.html" ]; then
    restore_dist
    echo "Error: no se encontró danmaku-launcher/dist/index.html; se aborta sin empaquetar." >&2
    exit 1
fi

# Build válido: descartar respaldo y restos de intentos fallidos.
rm -rf "${DIST_BACKUP}"
rm -rf "${FRONTEND_DIR}"/dist.broken.*

echo "Instalando archivos de Electron en el bundle..."
# Copiar el runtime completo de Electron
ELECTRON_DIST="${ROOT_DIR}/danmaku-launcher/node_modules/electron/dist"
if [ -d "${ELECTRON_DIST}" ]; then
    cp -r "${ELECTRON_DIST}"/* "${APP_DIR}/usr/bin/"
    # Asegurar permisos ejecutables en los binarios de Electron
    # El proceso toma el nombre del ejecutable: «touhou-gui» en vez de «electron»
    # en los monitores del sistema (el backend nativo ya es «touhou-launcher»).
    mv "${APP_DIR}/usr/bin/electron" "${APP_DIR}/usr/bin/touhou-gui"
    chmod +x "${APP_DIR}/usr/bin/touhou-gui" 2>/dev/null || true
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

echo "=== Empaquetando RetroArch y núcleo np2kai (PC-98) ==="
# RetroArch: NO se empaqueta por defecto. El binario solo depende de Qt6,
# mbedtls, libass, ffmpeg… que un escritorio limpio no trae (exit 127). Se usa
# el del sistema (`cli repair` lo instala). BUNDLE_RETROARCH=1 lo copia igual
# (útil solo para pruebas locales); el núcleo np2kai sí se empaqueta siempre.
if [ "${BUNDLE_RETROARCH:-0}" = "1" ]; then
    RETROARCH_SRC="$(command -v retroarch 2>/dev/null || true)"
    if [ -n "${RETROARCH_SRC}" ] && [ -x "${RETROARCH_SRC}" ]; then
        cp "$(readlink -f "${RETROARCH_SRC}")" "${APP_DIR}/usr/bin/retroarch"
        chmod +x "${APP_DIR}/usr/bin/retroarch"
    fi
else
    echo "RetroArch no empaquetado por defecto; se usará el del sistema. BUNDLE_RETROARCH=1 para incluirlo."
fi

# Núcleo np2kai: PC98_CORE_SRC > compilado en contenedor (glibc antigua, con el
# parche de entrada dual) > runtime del usuario > rutas del sistema. Los dos
# últimos solo sirven en distros tan nuevas como esta (QA 2026-12-06).
NP2KAI_CORE_SRC=""
if [ -z "${PC98_CORE_SRC:-}" ] && [ -n "${CONTAINER_CLI}" ]; then
    echo "Compilando el núcleo np2kai compatible (contenedor)..."
    PC98_CORE_SRC="$("${ROOT_DIR}/tools/build-np2kai-core.sh" | tail -1)"
fi
if [ -n "${PC98_CORE_SRC:-}" ]; then
    if [ ! -f "${PC98_CORE_SRC}" ]; then
        echo "Error: PC98_CORE_SRC='${PC98_CORE_SRC}' no existe o no es un archivo." >&2
        exit 1
    fi
    NP2KAI_CORE_SRC="${PC98_CORE_SRC}"
elif [ -f "${HOME}/.local/share/touhou-launcher/runtime/pc98/cores/np2kai_libretro.so" ]; then
    NP2KAI_CORE_SRC="${HOME}/.local/share/touhou-launcher/runtime/pc98/cores/np2kai_libretro.so"
else
    for core_dir in /usr/lib/libretro /usr/lib64/libretro; do
        if [ -f "${core_dir}/np2kai_libretro.so" ]; then
            NP2KAI_CORE_SRC="${core_dir}/np2kai_libretro.so"
            break
        fi
    done
fi

if [ -z "${NP2KAI_CORE_SRC}" ]; then
    echo "Error: no se encontró np2kai_libretro.so. Define PC98_CORE_SRC o instálalo en el runtime/~/.local o /usr/lib/libretro." >&2
    exit 1
fi

NP2KAI_CORE_DEST="${APP_DIR}/usr/share/libretro/cores/np2kai_libretro.so"
mkdir -p "$(dirname "${NP2KAI_CORE_DEST}")"
cp "${NP2KAI_CORE_SRC}" "${NP2KAI_CORE_DEST}"

# Metadatos del core (opcional). No se copian assets ni database.
if [ -f "/usr/share/libretro/info/np2kai_libretro.info" ]; then
    mkdir -p "${APP_DIR}/usr/share/libretro/info"
    cp "/usr/share/libretro/info/np2kai_libretro.info" "${APP_DIR}/usr/share/libretro/info/"
fi

echo "=== [4/6] Agrupando Wine, Gamescope y capas DXVK/D8VK ==="
# Bundling DXVK & D8VK
if [ -f "${ROOT_DIR}/th12-launcher/assets/d3d8.dll" ]; then
    cp "${ROOT_DIR}/th12-launcher/assets/d3d8.dll" "${APP_DIR}/usr/share/dxvk/d3d8.dll"
fi

# Extraer DLLs de DXVK desde el prefijo local de referencia si están presentes
if [ -d "${ROOT_DIR}/pfx/drive_c/windows/syswow64" ]; then
    # El backend busca DXVK_PATH/x32 (estructura de DXVK): sin la subcarpeta
    # las DLL se empaquetaban pero nunca se instalaban en el prefijo.
    mkdir -p "${APP_DIR}/usr/share/dxvk/x32"
    for dll in d3d9.dll d3d10core.dll dxgi.dll d3d11.dll; do
        src="${ROOT_DIR}/pfx/drive_c/windows/syswow64/${dll}"
        if [ -f "${src}" ] && grep -qa dxvk "${src}"; then
            cp "${src}" "${APP_DIR}/usr/share/dxvk/x32/${dll}"
        fi
    done
    if [ ! -f "${APP_DIR}/usr/share/dxvk/x32/d3d9.dll" ]; then
        echo "AVISO: el prefijo de referencia no tiene DXVK de 32 bits; el AppImage irá sin DXVK." >&2
    fi
fi

# Gamescope: NO se empaqueta por defecto. Copiar solo el binario deja sin
# libwlroots/libliftoff/libluajit y falla en equipos sin gamescope instalado.
# Se usa el del sistema (el launcher ofrece instalarlo). BUNDLE_GAMESCOPE=1 lo
# empaqueta junto con las bibliotecas que no resuelve el sistema base.
if [ "${BUNDLE_GAMESCOPE:-0}" = "1" ]; then
    SYS_BIN="$(which gamescope 2>/dev/null || true)"
    if [ -n "${SYS_BIN}" ] && [ -x "${SYS_BIN}" ]; then
        REAL_BIN="$(readlink -f "${SYS_BIN}")"
        cp "${REAL_BIN}" "${APP_DIR}/usr/bin/gamescope"
        chmod +x "${APP_DIR}/usr/bin/gamescope"
        mkdir -p "${APP_DIR}/usr/lib"
        ldd "${REAL_BIN}" | awk '/(wlroots|liftoff|luajit)/ && $3 ~ /^\// {print $3}' | while read -r lib; do
            cp -L "${lib}" "${APP_DIR}/usr/lib/"
        done
    fi
else
    echo "Gamescope no empaquetado por defecto; se usará el del sistema. BUNDLE_GAMESCOPE=1 para incluirlo."
fi

# Wine: empaquetarlo es OPCIONAL (BUNDLE_WINE=1). Por defecto se usa el Wine
# del sistema, que está completo y no infla el AppImage (~1,6 GB extra).
if [ "${BUNDLE_WINE:-0}" = "1" ]; then
    for bin_name in wine wineserver wine64; do
        SYS_BIN="$(which "${bin_name}" 2>/dev/null || true)"
        if [ -n "${SYS_BIN}" ] && [ -x "${SYS_BIN}" ]; then
            REAL_BIN="$(readlink -f "${SYS_BIN}")"
            cp "${REAL_BIN}" "${APP_DIR}/usr/bin/${bin_name}"
            chmod +x "${APP_DIR}/usr/bin/${bin_name}"
        fi
    done

    # Copiar la jerarquía real de librerías preservando rutas (Fedora usa
    # /usr/lib64/wine-wow64; Debian/Arch usan /usr/lib64/wine o /usr/lib/wine).
    # No se usa break: pueden coexistir varias rutas.
    for lib_dir in /usr/lib64/wine-wow64 /usr/lib64/wine /usr/lib/wine; do
        if [ -d "${lib_dir}" ]; then
            LIB_DEST="${APP_DIR}${lib_dir}"
            mkdir -p "$(dirname "${LIB_DEST}")"
            cp -a "${lib_dir}" "${LIB_DEST}"
        fi
    done

    # Verificar que el Wine empaquetado realmente puede arrancar: debe existir
    # al menos un ntdll.so bajo las rutas copiadas.
    NTDLL_FOUND=0
    for ntdll_dir in "${APP_DIR}/usr/lib64/wine-wow64" "${APP_DIR}/usr/lib64/wine" "${APP_DIR}/usr/lib/wine"; do
        if [ -d "${ntdll_dir}" ] && find "${ntdll_dir}" -name ntdll.so -print -quit | grep -q .; then
            NTDLL_FOUND=1
            break
        fi
    done
    if [ "${NTDLL_FOUND}" -ne 1 ]; then
        echo "Error: BUNDLE_WINE=1 pero no se encontró ningún ntdll.so bajo usr/lib64/wine-wow64, usr/lib64/wine ni usr/lib/wine; el Wine empaquetado no arrancaría." >&2
        exit 1
    fi
else
    echo "Wine no empaquetado por defecto; se usará el Wine del sistema (wine). Usa BUNDLE_WINE=1 para incluirlo (aumenta mucho el tamaño)."
fi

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
TMP_APPIMAGE="${OUTPUT_DIR}/.TouhouLauncher-x86_64.AppImage.tmp.$$"

cleanup_tmp_appimage() {
    rm -f "${TMP_APPIMAGE}"
}
trap cleanup_tmp_appimage EXIT
rm -f "${TMP_APPIMAGE}"

PACKAGE_OK=0
if [ -x "${APPIMAGETOOL}" ]; then
    echo "Generando paquete AppImage..."
    if ARCH=x86_64 "${APPIMAGETOOL}" --appimage-extract-and-run --no-appstream "${APP_DIR}" "${TMP_APPIMAGE}" 2>/dev/null; then
        PACKAGE_OK=1
    elif ARCH=x86_64 "${APPIMAGETOOL}" --no-appstream "${APP_DIR}" "${TMP_APPIMAGE}" 2>/dev/null; then
        PACKAGE_OK=1
    fi
fi

if [ "${PACKAGE_OK}" -eq 1 ] && [ -f "${TMP_APPIMAGE}" ]; then
    chmod +x "${TMP_APPIMAGE}"
    mv -f "${TMP_APPIMAGE}" "${TARGET_APPIMAGE}"
    trap - EXIT
    echo "✓ AppImage generado con éxito en: ${TARGET_APPIMAGE}"
elif [ -x "${APPIMAGETOOL}" ]; then
    rm -f "${TMP_APPIMAGE}"
    trap - EXIT
    echo "Error: falló el empaquetado del AppImage; se elimina el archivo temporal y se conserva cualquier AppImage anterior." >&2
    exit 1
else
    rm -f "${TMP_APPIMAGE}"
    trap - EXIT
    echo "Nota: appimagetool no está disponible o FUSE no estaba disponible en este entorno."
    echo "El árbol AppDir autocontenido y funcional está listo en: ${APP_DIR}"
    echo "Puedes ejecutarlo directamente con: ${APP_DIR}/AppRun"
fi
