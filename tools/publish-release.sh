#!/usr/bin/env bash
# Publica (o actualiza) una release de GitHub con el AppImage y latest.json.
# El token nunca se pasa como argumento: se escribe en un archivo temporal de
# configuración de curl con permisos 600 y se elimina con trap.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
DANMAKU_DIR="$ROOT_DIR/danmaku-launcher"
PACKAGE_JSON="$DANMAKU_DIR/package.json"
DIST_DIR="$ROOT_DIR/dist"
APPIMAGE_NAME="TouhouLauncher-x86_64.AppImage"
APPIMAGE="$DIST_DIR/$APPIMAGE_NAME"
LATEST_JSON="$DIST_DIR/latest.json"

DRY_RUN=0
TAG=""
REPO="${GITHUB_REPO:-Fxiz1386/touhou-launcher}"
API_ROOT=""
UPLOAD_ROOT=""

usage() {
    cat <<'EOF'
Uso: tools/publish-release.sh [--dry-run] [--tag TAG]

Publica la release de GitHub con TouhouLauncher-x86_64.AppImage y latest.json.
Si la release o los assets ya existen, los reemplaza.

Opciones:
  --dry-run     Muestra las acciones y termina sin red ni cambios.
  --tag TAG     Tag de la release (por defecto: v<versión de package.json>).
  -h, --help    Muestra esta ayuda.

Entorno:
  GITHUB_TOKEN (o GH_TOKEN)   Token con permiso de escritura sobre el repo.
  GITHUB_REPO                 Repo destino (por defecto: Fxiz1386/touhou-launcher).

Requisitos: jq, curl, git. No sube juegos ni paquetes: solo el AppImage y
latest.json.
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
        --dry-run)
            DRY_RUN=1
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

for cmd in jq curl git sha256sum stat; do
    command -v "$cmd" >/dev/null 2>&1 || die "'$cmd' no está instalado."
done

[[ "$REPO" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] \
    || die "GITHUB_REPO inválido: '$REPO' (se espera owner/repo)."
API_ROOT="https://api.github.com/repos/$REPO"
UPLOAD_ROOT="https://uploads.github.com/repos/$REPO"

[ -f "$PACKAGE_JSON" ] || die "no existe '$PACKAGE_JSON'."
VERSION="$(jq -r '.version // empty' "$PACKAGE_JSON")"
[ -n "$VERSION" ] && [ "$VERSION" != "null" ] || die "no se pudo leer .version de '$PACKAGE_JSON'."

if [ -z "$TAG" ]; then
    TAG="v$VERSION"
fi
case "$TAG" in
    *[!0-9A-Za-z.+-]*)
        die "tag inválido: '$TAG' (solo letras, números, punto, guion, más y guion bajo)."
        ;;
esac

[ -f "$APPIMAGE" ] || die "no existe '$APPIMAGE'. Ejecuta tools/build-release.sh primero."
[ -f "$LATEST_JSON" ] || die "no existe '$LATEST_JSON'. Ejecuta tools/build-release.sh primero."

jq -e --arg app "$APPIMAGE_NAME" '
    (.version | type == "string") and
    (.appimage | type == "object") and
    (.appimage.url | type == "string" and startswith("https://")) and
    (.appimage.filename == $app) and
    (.appimage.size_bytes | type == "number" and . > 0 and floor == .) and
    (.appimage.sha256 | type == "string" and test("^[0-9a-f]{64}$"))
' "$LATEST_JSON" >/dev/null || die "'$LATEST_JSON' no tiene el esquema esperado."

MANIFEST_VERSION="$(jq -r '.version // empty' "$LATEST_JSON")"
[ "$MANIFEST_VERSION" = "$VERSION" ] \
    || die "la versión de latest.json ('$MANIFEST_VERSION') no coincide con package.json ('$VERSION')."

LOCAL_SIZE="$(stat -c%s "$APPIMAGE" 2>/dev/null || true)"
[[ "$LOCAL_SIZE" =~ ^[0-9]+$ ]] && [ "$LOCAL_SIZE" -gt 0 ] \
    || die "no se pudo obtener el tamaño de '$APPIMAGE'."
LOCAL_SHA="$(sha256sum "$APPIMAGE" | awk '{print $1}')"
[[ "$LOCAL_SHA" =~ ^[0-9a-f]{64}$ ]] || die "sha256 inválido para '$APPIMAGE'."

MANIFEST_SIZE="$(jq -r '.appimage.size_bytes // empty' "$LATEST_JSON")"
MANIFEST_SHA="$(jq -r '.appimage.sha256 // empty' "$LATEST_JSON")"
[ "$MANIFEST_SIZE" = "$LOCAL_SIZE" ] \
    || die "latest.json declara size_bytes=$MANIFEST_SIZE pero el AppImage tiene $LOCAL_SIZE. Regenera el manifiesto."
[ "$MANIFEST_SHA" = "$LOCAL_SHA" ] \
    || die "latest.json declara un sha256 distinto al AppImage. Regenera el manifiesto."

EXPECTED_URL="https://github.com/$REPO/releases/download/$TAG/$APPIMAGE_NAME"
MANIFEST_URL="$(jq -r '.appimage.url // empty' "$LATEST_JSON")"
[ "$MANIFEST_URL" = "$EXPECTED_URL" ] \
    || die "la URL de latest.json no corresponde al tag '$TAG' (esperada: $EXPECTED_URL). Regenera con tools/build-release.sh --tag $TAG."

if [ "$DRY_RUN" -eq 1 ]; then
    info "Dry run: no se hará ninguna petición de red ni cambio."
    echo "    Repo: $REPO"
    echo "    Tag: $TAG"
    echo "    Versión: $VERSION"
    echo "    AppImage: $APPIMAGE ($LOCAL_SIZE bytes, sha256 ${LOCAL_SHA:0:12}…)"
    echo "    Manifiesto: $LATEST_JSON"
    echo "    1) Buscar release por tag '$TAG' en $API_ROOT/releases/tags/$TAG."
    echo "       Si no existe, crearla (tag_name=$TAG, name=$TAG, body desde latest.json)."
    echo "       Si existe, reutilizarla."
    echo "    2) Subir/reemplazar assets en la release:"
    echo "       - $APPIMAGE_NAME"
    echo "       - latest.json"
    echo "       (si un asset con ese nombre existe, se borra primero)."
    echo "    3) Verificar que ambos assets existan y que latest.json publicado"
    echo "       declare el mismo SHA-256 y tamaño que el AppImage."
    exit 0
fi

TOKEN="${GITHUB_TOKEN:-${GH_TOKEN:-}}"
[ -n "$TOKEN" ] \
    || die "falta GITHUB_TOKEN (o GH_TOKEN). Sin token usa --dry-run."
[[ "$TOKEN" =~ ^[A-Za-z0-9_]+$ ]] \
    || die "el token contiene caracteres no válidos."

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/touhou-release.XXXXXX")"
# Instalar la limpieza antes de escribir el token: si falla chmod o la
# escritura del archivo de configuración, no debe quedar rastro del token.
trap 'rm -rf "$TMP_DIR"' EXIT
chmod 700 "$TMP_DIR"
CURL_CONFIG="$TMP_DIR/curl.conf"
(umask 077; printf 'header = "Authorization: Bearer %s"\n' "$TOKEN" > "$CURL_CONFIG")
chmod 600 "$CURL_CONFIG"

api_error() {
    local file="$1"
    local message
    message="$(jq -r '.message? // empty' "$file" 2>/dev/null || true)"
    if [ -n "$message" ]; then
        echo "    GitHub: $message" >&2
    else
        echo "    Respuesta: $(cat "$file" 2>/dev/null || true)" >&2
    fi
}

http_get() {
    local url="$1" out="$2"
    curl --config "$CURL_CONFIG" -sS -o "$out" -w '%{http_code}' \
        -H 'Accept: application/vnd.github+json' \
        -H 'X-GitHub-Api-Version: 2022-11-28' \
        "$url"
}

http_delete() {
    local url="$1" out="$2"
    curl --config "$CURL_CONFIG" -sS -o "$out" -w '%{http_code}' \
        -X DELETE \
        -H 'Accept: application/vnd.github+json' \
        -H 'X-GitHub-Api-Version: 2022-11-28' \
        "$url"
}

http_post_json() {
    local url="$1" data_file="$2" out="$3"
    curl --config "$CURL_CONFIG" -sS -o "$out" -w '%{http_code}' \
        -X POST \
        -H 'Accept: application/vnd.github+json' \
        -H 'X-GitHub-Api-Version: 2022-11-28' \
        -H 'Content-Type: application/json' \
        --data-binary "@$data_file" \
        "$url"
}

http_upload() {
    local url="$1" file="$2" content_type="$3" out="$4"
    curl --config "$CURL_CONFIG" -sS -o "$out" -w '%{http_code}' \
        -X POST \
        -H 'Accept: application/vnd.github+json' \
        -H 'X-GitHub-Api-Version: 2022-11-28' \
        -H "Content-Type: $content_type" \
        --data-binary "@$file" \
        "$url"
}

# Descarga todos los assets del release combinando páginas de 100 hasta que
# una página llegue vacía. Escribe el array combinado en "$out".
fetch_all_assets() {
    local out="$1"
    local page=1 status page_file count merged
    printf '[]\n' > "$out"
    while :; do
        page_file="$TMP_DIR/assets-page-$page.json"
        status="$(http_get "$API_ROOT/releases/$RELEASE_ID/assets?per_page=100&page=$page" "$page_file")"
        if [ "$status" != "200" ]; then
            echo "Error: no se pudieron listar los assets (HTTP $status)." >&2
            api_error "$page_file"
            return 1
        fi
        count="$(jq 'length' "$page_file" 2>/dev/null || echo 0)"
        if [ "$count" -eq 0 ]; then
            break
        fi
        merged="$TMP_DIR/assets-merged.json"
        jq -s '.[0] + .[1]' "$out" "$page_file" > "$merged"
        mv "$merged" "$out"
        page=$((page + 1))
    done
}

RELEASE_FILE="$TMP_DIR/release.json"
info "Buscando release '$TAG' en $REPO ..."
STATUS="$(http_get "$API_ROOT/releases/tags/$TAG" "$RELEASE_FILE")"

RELEASE_ID=""
case "$STATUS" in
    200)
        RELEASE_ID="$(jq -r '.id // empty' "$RELEASE_FILE")"
        info "Release existente (id $RELEASE_ID); se reutiliza."
        ;;
    404)
        info "La release no existe; creándola ..."
        NOTES="$(jq -r '.notes // ""' "$LATEST_JSON")"
        jq -n \
            --arg tag "$TAG" \
            --arg name "$TAG" \
            --arg body "$NOTES" \
            '{tag_name: $tag, name: $name, body: $body, draft: false, prerelease: false}' \
            > "$TMP_DIR/create.json"
        STATUS="$(http_post_json "$API_ROOT/releases" "$TMP_DIR/create.json" "$RELEASE_FILE")"
        if [[ "$STATUS" != 2* ]]; then
            echo "Error: no se pudo crear la release (HTTP $STATUS)." >&2
            api_error "$RELEASE_FILE"
            exit 1
        fi
        RELEASE_ID="$(jq -r '.id // empty' "$RELEASE_FILE")"
        info "Release creada (id $RELEASE_ID)."
        ;;
    *)
        echo "Error: no se pudo consultar la release (HTTP $STATUS)." >&2
        api_error "$RELEASE_FILE"
        exit 1
        ;;
esac

[[ "$RELEASE_ID" =~ ^[0-9]+$ ]] || die "GitHub no devolvió un id de release válido."

ASSETS_FILE="$TMP_DIR/assets.json"
fetch_all_assets "$ASSETS_FILE" || exit 1

delete_asset_if_present() {
    local name="$1" id
    while IFS= read -r id; do
        [ -n "$id" ] || continue
        info "Borrando asset existente '$name' (id $id) ..."
        local delete_out="$TMP_DIR/delete-$id.json"
        local status
        status="$(http_delete "$API_ROOT/releases/assets/$id" "$delete_out")"
        if [ "$status" != "204" ] && [ "$status" != "200" ]; then
            echo "Error: no se pudo borrar el asset '$name' (HTTP $status)." >&2
            api_error "$delete_out"
            exit 1
        fi
    done < <(jq -r --arg n "$name" '.[]? | select(.name == $n) | .id' "$ASSETS_FILE")
}

upload_asset() {
    local file="$1" name="$2" content_type="$3"
    local out="$TMP_DIR/upload-$name.json"
    info "Subiendo '$name' ($(stat -c%s "$file") bytes) ..."
    local status
    status="$(http_upload "$UPLOAD_ROOT/releases/$RELEASE_ID/assets?name=$name" "$file" "$content_type" "$out")"
    if [[ "$status" != 2* ]]; then
        echo "Error: falló la subida de '$name' (HTTP $status)." >&2
        api_error "$out"
        exit 1
    fi
    info "Asset '$name' subido."
}

delete_asset_if_present "$APPIMAGE_NAME"
delete_asset_if_present "latest.json"

upload_asset "$APPIMAGE" "$APPIMAGE_NAME" "application/octet-stream"
upload_asset "$LATEST_JSON" "latest.json" "application/json"

info "Verificando assets publicados ..."
fetch_all_assets "$ASSETS_FILE" || exit 1

jq -e --arg app "$APPIMAGE_NAME" --arg manifest "latest.json" '
    (map(select(.name == $app)) | length == 1) and
    (map(select(.name == $manifest)) | length == 1)
' "$ASSETS_FILE" >/dev/null \
    || die "faltan assets o hay duplicados después de publicar."

REMOTE_APPIMAGE_SIZE="$(jq -r --arg n "$APPIMAGE_NAME" '.[] | select(.name == $n) | .size' "$ASSETS_FILE")"
REMOTE_JSON_SIZE="$(jq -r --arg n "latest.json" '.[] | select(.name == $n) | .size' "$ASSETS_FILE")"
LOCAL_JSON_SIZE="$(stat -c%s "$LATEST_JSON")"
[ "$REMOTE_APPIMAGE_SIZE" = "$LOCAL_SIZE" ] \
    || die "el AppImage remoto mide $REMOTE_APPIMAGE_SIZE bytes y el local $LOCAL_SIZE."
[ "$REMOTE_JSON_SIZE" = "$LOCAL_JSON_SIZE" ] \
    || die "latest.json remoto mide $REMOTE_JSON_SIZE bytes y el local $LOCAL_JSON_SIZE."

DOWNLOAD_URL="$(jq -r --arg n "latest.json" '.[] | select(.name == $n) | .browser_download_url' "$ASSETS_FILE")"
[[ "$DOWNLOAD_URL" == https://* ]] || die "GitHub no devolvió una URL de descarga válida para latest.json."

DOWNLOADED_JSON="$TMP_DIR/latest.downloaded.json"
# Descarga pública sin token: no hace falta auth y evita enviar la cabecera al
# host de objetos al que redirige GitHub.
curl -sS -L --fail -o "$DOWNLOADED_JSON" "$DOWNLOAD_URL" \
    || die "no se pudo descargar latest.json publicado."

REMOTE_VERSION="$(jq -r '.version // empty' "$DOWNLOADED_JSON")"
REMOTE_SHA="$(jq -r '.appimage.sha256 // empty' "$DOWNLOADED_JSON")"
REMOTE_SIZE="$(jq -r '.appimage.size_bytes // empty' "$DOWNLOADED_JSON")"
DOWNLOADED_SHA="$(sha256sum "$DOWNLOADED_JSON" | awk '{print $1}')"
LOCAL_JSON_SHA="$(sha256sum "$LATEST_JSON" | awk '{print $1}')"

[ "$REMOTE_VERSION" = "$VERSION" ] || die "latest.json publicado tiene versión '$REMOTE_VERSION' (esperada '$VERSION')."
[ "$REMOTE_SHA" = "$LOCAL_SHA" ] || die "latest.json publicado no coincide con el SHA-256 del AppImage."
[ "$REMOTE_SIZE" = "$LOCAL_SIZE" ] || die "latest.json publicado no coincide con el tamaño del AppImage."
[ "$DOWNLOADED_SHA" = "$LOCAL_JSON_SHA" ] || die "latest.json descargado difiere del local."

info "Release publicada correctamente."
echo "    Repo: $REPO"
echo "    Tag: $TAG"
echo "    Versión: $VERSION"
echo "    AppImage: $APPIMAGE_NAME ($LOCAL_SIZE bytes)"
echo "    SHA-256: $LOCAL_SHA"
echo "    latest.json: $DOWNLOAD_URL"
