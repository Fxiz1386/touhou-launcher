#!/usr/bin/env bash
# Genera el AppImage de release (opcional) y el manifiesto de actualización
# dist/latest.json + sidecar .sha256. No publica nada en GitHub.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
DANMAKU_DIR="$ROOT_DIR/danmaku-launcher"
PACKAGE_JSON="$DANMAKU_DIR/package.json"
DIST_DIR="$ROOT_DIR/dist"
APPIMAGE_NAME="TouhouLauncher-x86_64.AppImage"
APPIMAGE="$DIST_DIR/$APPIMAGE_NAME"
APPIMAGE_REL="${APPIMAGE#"$ROOT_DIR"/}"
LATEST_JSON="$DIST_DIR/latest.json"
SHA_FILE="$APPIMAGE.sha256"
REPO="${GITHUB_REPO:-Fxiz1386/touhou-launcher}"

NO_BUILD=0
TAG=""

usage() {
    cat <<'EOF'
Uso: tools/build-release.sh [--no-build] [--tag TAG]

Construye el AppImage con packaging/appimage/build-appimage.sh (salvo
--no-build) y genera dist/latest.json y dist/TouhouLauncher-x86_64.AppImage.sha256.

Opciones:
  --no-build     Usa el AppImage ya existente en dist/ y solo regenera el manifiesto.
  --tag TAG      Tag de GitHub para la URL de descarga (por defecto: v<versión>).
  -h, --help     Muestra esta ayuda.

Entorno:
  GITHUB_REPO         Repo para la URL de descarga (por defecto:
                      Fxiz1386/touhou-launcher).
  RELEASE_NOTES_FILE  Ruta a un archivo de notas (por defecto RELEASE_NOTES.md /
                      docs/RELEASE_NOTES.md si existen).

Salidas:
  dist/TouhouLauncher-x86_64.AppImage       (solo si se construye)
  dist/latest.json
  dist/TouhouLauncher-x86_64.AppImage.sha256
      (ruta relativa a la raíz; verifica con
       `sha256sum -c dist/TouhouLauncher-x86_64.AppImage.sha256`)
EOF
}

die() {
    echo "Error: $*" >&2
    exit 1
}

info() {
    echo "==> $*"
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --no-build)
            NO_BUILD=1
            shift
            ;;
        --tag)
            [ "$#" -ge 2 ] || die "--tag requiere un valor."
            TAG="$2"
            shift 2
            ;;
        --tag=*)
            TAG="${1#--tag=}"
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            die "opción desconocida: $1 (usa --help)."
            ;;
    esac
done

for cmd in jq sha256sum stat date; do
    command -v "$cmd" >/dev/null 2>&1 || die "'$cmd' no está instalado."
done

[[ "$REPO" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] \
    || die "GITHUB_REPO inválido: '$REPO' (se espera owner/repo)."

[ -f "$PACKAGE_JSON" ] || die "no existe '$PACKAGE_JSON'."
VERSION="$(jq -r '.version // empty' "$PACKAGE_JSON")"
[ -n "$VERSION" ] && [ "$VERSION" != "null" ] || die "no se pudo leer .version de '$PACKAGE_JSON'."
case "$VERSION" in
    *[!0-9A-Za-z.+-]*|.*|*.)
        die "versión inválida en package.json: '$VERSION'."
        ;;
esac

if [ -z "$TAG" ]; then
    TAG="v$VERSION"
fi
case "$TAG" in
    *[!0-9A-Za-z.+-]*)
        die "tag inválido: '$TAG' (solo letras, números, punto, guion, más y guion bajo)."
        ;;
esac

if [ "$NO_BUILD" -eq 0 ]; then
    BUILD_SCRIPT="$ROOT_DIR/packaging/appimage/build-appimage.sh"
    [ -f "$BUILD_SCRIPT" ] || die "no existe '$BUILD_SCRIPT'."
    info "Construyendo AppImage con $BUILD_SCRIPT ..."
    bash "$BUILD_SCRIPT"
else
    info "Modo --no-build: se reutiliza el AppImage existente."
fi

mkdir -p "$DIST_DIR"
[ -f "$APPIMAGE" ] || die "no existe '$APPIMAGE'. Compila sin --no-build o coloca un AppImage ahí."

SIZE_BYTES="$(stat -c%s "$APPIMAGE" 2>/dev/null || true)"
[[ "$SIZE_BYTES" =~ ^[0-9]+$ ]] && [ "$SIZE_BYTES" -gt 0 ] \
    || die "no se pudo obtener un tamaño válido de '$APPIMAGE'."

SHA256="$(sha256sum "$APPIMAGE" | awk '{print $1}')"
[[ "$SHA256" =~ ^[0-9a-f]{64}$ ]] || die "sha256 inválido para '$APPIMAGE'."

URL="https://github.com/$REPO/releases/download/$TAG/$APPIMAGE_NAME"
PUBLISHED_AT="$(date -u +'%Y-%m-%dT%H:%M:%SZ')"

NOTES_FILE=""
if [ -n "${RELEASE_NOTES_FILE:-}" ]; then
    NOTES_FILE="$RELEASE_NOTES_FILE"
elif [ -f "$ROOT_DIR/RELEASE_NOTES.md" ]; then
    NOTES_FILE="$ROOT_DIR/RELEASE_NOTES.md"
elif [ -f "$ROOT_DIR/docs/RELEASE_NOTES.md" ]; then
    NOTES_FILE="$ROOT_DIR/docs/RELEASE_NOTES.md"
fi

if [ -n "$NOTES_FILE" ]; then
    [ -f "$NOTES_FILE" ] || die "no existe el archivo de notas '$NOTES_FILE'."
    NOTES="$(cat "$NOTES_FILE")"
else
    NOTES="Touhou Launcher $VERSION"
fi

TMP_JSON="$DIST_DIR/.latest.json.$$"
TMP_SHA="$DIST_DIR/.latest.sha256.$$"
trap 'rm -f "$TMP_JSON" "$TMP_SHA"' EXIT

info "Escribiendo $LATEST_JSON (tag $TAG, $SIZE_BYTES bytes, sha256 ${SHA256:0:12}…) ..."
jq -n \
    --arg version "$VERSION" \
    --arg published_at "$PUBLISHED_AT" \
    --arg notes "$NOTES" \
    --arg url "$URL" \
    --arg filename "$APPIMAGE_NAME" \
    --argjson size_bytes "$SIZE_BYTES" \
    --arg sha256 "$SHA256" \
    '{
        version: $version,
        published_at: $published_at,
        notes: $notes,
        appimage: {
            url: $url,
            filename: $filename,
            size_bytes: $size_bytes,
            sha256: $sha256
        }
    }' > "$TMP_JSON"

# Validación estricta del manifiesto antes de dejarlo en su ruta final.
jq -e \
    --arg version "$VERSION" \
    --arg url "$URL" \
    --arg sha "$SHA256" \
    --argjson size "$SIZE_BYTES" '
        (.version == $version) and
        (.published_at | type == "string" and
            test("^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$")) and
        (.notes | type == "string") and
        (.appimage | type == "object") and
        (.appimage.url == $url) and
        (.appimage.filename == "TouhouLauncher-x86_64.AppImage") and
        (.appimage.size_bytes == $size) and
        (.appimage.size_bytes | type == "number" and . > 0 and floor == .) and
        (.appimage.sha256 == $sha) and
        (.appimage.sha256 | test("^[0-9a-f]{64}$"))
    ' "$TMP_JSON" >/dev/null || die "el latest.json generado no pasó la validación."

printf '%s  %s\n' "$SHA256" "$APPIMAGE_REL" > "$TMP_SHA"
mv "$TMP_JSON" "$LATEST_JSON"
mv "$TMP_SHA" "$SHA_FILE"

info "Listo:"
echo "    AppImage: $APPIMAGE"
echo "    Manifiesto: $LATEST_JSON"
echo "    Sidecar: $SHA_FILE"
echo "    Versión: $VERSION"
echo "    Tag: $TAG"
echo "    URL: $URL"
