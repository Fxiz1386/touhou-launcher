#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -lt 4 ] || [ "$#" -gt 5 ]; then
    echo "Uso: $0 <game_id> <version> <exe_name> <source_dir> [defaults_dir]" >&2
    exit 1
fi

GAME_ID="$1"
VERSION="$2"
EXE_NAME="$3"
SOURCE_DIR="$4"
DEFAULTS_DIR="${5:-}"

for cmd in zstd sha256sum tar; do
    if ! command -v "$cmd" >/dev/null 2>&1; then
        echo "Error: '$cmd' no está instalado en el sistema." >&2
        exit 1
    fi
done

if [ ! -d "$SOURCE_DIR" ]; then
    echo "Error: el directorio fuente '$SOURCE_DIR' no existe." >&2
    exit 1
fi

if [ ! -f "$SOURCE_DIR/$EXE_NAME" ]; then
    echo "Error: no se encontró '$SOURCE_DIR/$EXE_NAME'." >&2
    exit 1
fi

if [ -n "$DEFAULTS_DIR" ] && [ ! -d "$DEFAULTS_DIR" ]; then
    echo "Error: el directorio defaults '$DEFAULTS_DIR' no existe." >&2
    exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
PACKAGES_DIR="$ROOT_DIR/packages"
mkdir -p "$PACKAGES_DIR"

# Congela THCrap en la copia de empaquetado: desactiva updates/popups y fuerza
# "console": false en cada perfil .js, preservando los parches ya descargados.
freeze_thcrap_config() {
    local game_root="$1"
    local config_dir="$game_root/thcrap/config"
    [ -d "$config_dir" ] || return 0

    cat > "$config_dir/config.js" <<'JS'
{
  "background_updates": false,
  "skip_check_mbox": true,
  "time_between_updates": 0,
  "update_at_exit": false,
  "update_others": false
}
JS

    local profile name
    shopt -s nullglob
    for profile in "$config_dir"/*.js; do
        name="$(basename "$profile")"
        case "$name" in
            config.js|games.js) continue ;;
        esac
        if grep -q '"console"[[:space:]]*:' "$profile"; then
            sed -i -E 's/("console"[[:space:]]*:[[:space:]]*)true/\1false/g' "$profile"
        else
            sed -i '0,/^{/{s/^{/{\n  "console": false,/}' "$profile"
        fi
    done
    shopt -u nullglob
}

WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT

PKG_ROOT="$WORK_DIR/pkg"
mkdir -p "$PKG_ROOT/files"

cp -a "$SOURCE_DIR"/. "$PKG_ROOT/files/"

find "$PKG_ROOT/files" -type f \( \
    -iname "Thumbs.db" -o \
    -iname ".DS_Store" -o \
    -iname "desktop.ini" -o \
    -iname "*.log" -o \
    -iname "log.txt" \
\) -delete

# Datos personales: con EXCLUDE_SAVES=1 se eliminan partidas/replays de la
# copia de empaquetado. Se conservan configs (*.cfg, *.ini, system.dat,
# profile/, THCrap, touhou_input_shim.ini, TouhouKeymap.ini, etc.).
if [ "${EXCLUDE_SAVES:-0}" = "1" ]; then
    mapfile -d '' SAVE_FILES < <(find "$PKG_ROOT/files" -type f \( \
        -iname "score*.dat" -o \
        -iname "save*.dat" -o \
        -iname "*.rep" -o \
        -iname "*.rpy" \
    \) -print0)
    SAVE_FILE_COUNT="${#SAVE_FILES[@]}"
    if [ "$SAVE_FILE_COUNT" -gt 0 ]; then
        rm -f -- "${SAVE_FILES[@]}"
    fi

    # -depth borra primero los replay anidados y después el directorio padre.
    mapfile -d '' REPLAY_DIRS < <(find "$PKG_ROOT/files" -depth -type d -iname "replay" -print0)
    REPLAY_DIR_COUNT="${#REPLAY_DIRS[@]}"
    if [ "$REPLAY_DIR_COUNT" -gt 0 ]; then
        rm -rf -- "${REPLAY_DIRS[@]}"
    fi

    echo "Datos personales excluidos: $SAVE_FILE_COUNT archivo(s) (score*.dat/save*.dat/*.rep/*.rpy) y $REPLAY_DIR_COUNT directorio(s) 'replay'."
fi

if [ -d "$PKG_ROOT/files/thcrap/config" ]; then
    freeze_thcrap_config "$PKG_ROOT/files"
    echo "THCrap congelado en la copia de empaquetado (sin updates ni consola)."
fi

if [ -n "$DEFAULTS_DIR" ]; then
    mkdir -p "$PKG_ROOT/defaults"
    cp -a "$DEFAULTS_DIR"/. "$PKG_ROOT/defaults/"
fi

FILES_COUNT="$(find "$PKG_ROOT/files" -type f | wc -l | tr -d ' ')"
BUILT_AT="$(date -u +"%Y-%m-%dT%H:%M:%SZ")"

cat > "$PKG_ROOT/package.json" <<EOF
{
  "id": "$GAME_ID",
  "version": "$VERSION",
  "executable": "$EXE_NAME",
  "built_at": "$BUILT_AT",
  "files_count": $FILES_COUNT
}
EOF

FILENAME="${GAME_ID}-clean-v${VERSION}.tar.zst"
OUT_PATH="$PACKAGES_DIR/$FILENAME"

tar -C "$PKG_ROOT" -cf - . | zstd -T0 -15 -q -f -o "$OUT_PATH"

SIZE_BYTES="$(wc -c < "$OUT_PATH" | tr -d ' ')"
SHA256="$(sha256sum "$OUT_PATH" | awk '{print $1}')"

echo "Paquete generado: $OUT_PATH"
echo "size_bytes: $SIZE_BYTES"
echo "sha256: $SHA256"
echo ""
echo "Bloque JSON para manifest.json:"
cat <<EOF
"package": {
  "version": "$VERSION",
  "filename": "$FILENAME",
  "url": "https://example.com/touhou/packages/$FILENAME",
  "size_bytes": $SIZE_BYTES,
  "sha256": "$SHA256"
}
EOF
