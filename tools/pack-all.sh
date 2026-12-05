#!/usr/bin/env bash
# Empaquetado masivo de las 33 entregas de Touhou presentes en staging/.
# Genera packages/<id>-clean-v<version>.tar.zst, packages/manifest.json y el
# bundle único packages/touhou-all-games.tar.zst (+ sidecar .sha256).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
PACKAGES_DIR="$ROOT_DIR/packages"
PACK_GAME="$SCRIPT_DIR/pack-game.sh"

VERSION="1.0.0"
FORCE=0
INCLUDE_SAVES=0

usage() {
    cat <<'EOF'
Uso: pack-all.sh [opciones]

Empaqueta las 33 entregas de staging/ y construye el bundle único con
manifest.json. Por defecto excluye partidas y replays personales
(score*.dat, save*.dat, *.rep, *.rpy y directorios replay/). Los paquetes ya
existentes cuyo sha256 coincide con la entrada de packages/manifest.json se
saltean (idempotencia); los paquetes existentes sin entrada en el manifest se
registran y también se saltean.

Opciones:
  --force          Reempaqueta las 33 entregas aunque ya existan.
  --include-saves  Incluye partidas/replays personales (por defecto se excluyen).
  --version X      Versión de los paquetes (por defecto: 1.0.0).
  -h, --help       Muestra esta ayuda.

Salidas:
  packages/<id>-clean-v<version>.tar.zst
  packages/manifest.json
  packages/touhou-all-games.tar.zst
  packages/touhou-all-games.tar.zst.sha256
EOF
}

die() {
    echo "Error: $*" >&2
    exit 1
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --help|-h)
            usage
            exit 0
            ;;
        --force)
            FORCE=1
            shift
            ;;
        --include-saves)
            INCLUDE_SAVES=1
            shift
            ;;
        --version)
            [ "$#" -ge 2 ] || die "--version requiere un valor."
            VERSION="$2"
            shift 2
            ;;
        *)
            die "opción desconocida: $1 (usá --help)."
            ;;
    esac
done

case "$VERSION" in
    *[!A-Za-z0-9._-]*|"")
        die "versión inválida: '$VERSION'."
        ;;
esac

if [ "$INCLUDE_SAVES" -eq 1 ]; then
    EXCLUDE_SAVES=0
else
    EXCLUDE_SAVES=1
fi
export EXCLUDE_SAVES

for cmd in zstd sha256sum tar python3 df; do
    command -v "$cmd" >/dev/null 2>&1 || die "'$cmd' no está instalado en el sistema."
done

[ -f "$PACK_GAME" ] || die "no se encontró '$PACK_GAME'."
[ -d "$ROOT_DIR/staging" ] || die "no existe '$ROOT_DIR/staging'."

# Tabla id|ancla|era|category|runner|año|título.
# Ancla: executable de los 9 paquetes certificados (si sigue existiendo) o el
# primer main_exes/signature existente en staging/<id>. th175 no tiene ninguno
# de models.rs en staging: se usa game.exe, su ejecutable real.
readarray -t TABLE <<'EOF'
th01|th01e.hdi|pc98|mainline|pc98_np2kai|1996|Touhou 01: Highly Responsive to Prayers
th02|th02e.hdi|pc98|mainline|pc98_np2kai|1997|Touhou 02: Story of Eastern Wonderland
th03|th03e.hdi|pc98|mainline|pc98_np2kai|1997|Touhou 03: Phantasmagoria of Dim. Dream
th04|th04e.hdi|pc98|mainline|pc98_np2kai|1998|Touhou 04: Lotus Land Story
th05|th05e.hdi|pc98|mainline|pc98_np2kai|1998|Touhou 05: Mystic Square
th06|th06.exe|classic_dx8|mainline|wine_thcrap|2002|Touhou 06: Embodiment of Scarlet Devil
th07|th07.exe|classic_dx8|mainline|wine_thcrap|2003|Touhou 07: Perfect Cherry Blossom
th075|th075.exe|spinoff_fighter|spinoff_fighter|wine_tasofro|2004|Touhou 07.5: Immaterial and Missing Power
th08|th08.exe|classic_dx8|mainline|wine_thcrap|2004|Touhou 08: Imperishable Night
th09|th09e.exe|classic_dx8|mainline|wine_thcrap|2005|Touhou 09: Phantasmagoria of Flower View
th095|th095.exe|spinoff_danmaku|spinoff_danmaku|wine_thcrap|2005|Touhou 09.5: Shoot the Bullet
th10|th10.exe|modern_win|mainline|wine_thcrap|2007|Touhou 10: Mountain of Faith
th105|th105.exe|spinoff_fighter|spinoff_fighter|wine_tasofro|2007|Touhou 10.5: Scarlet Weather Rhapsody
th11|th11.exe|modern_win|mainline|wine_thcrap|2008|Touhou 11: Subterranean Animism
th12|th12.exe|modern_win|mainline|wine_thcrap|2009|Touhou 12: Undefined Fantastic Object
th123|th123.exe|spinoff_fighter|spinoff_fighter|wine_tasofro|2009|Touhou 12.3: Touhou Hisoutensoku
th125|th125.exe|spinoff_danmaku|spinoff_danmaku|wine_thcrap|2010|Touhou 12.5: Double Spoiler
th128|th128.exe|spinoff_danmaku|spinoff_danmaku|wine_thcrap|2010|Touhou 12.8: Fairy Wars
th13|th13.exe|modern_win|mainline|wine_thcrap|2011|Touhou 13: Ten Desires
th135|th135.exe|spinoff_fighter|spinoff_fighter|wine_tasofro|2013|Touhou 13.5: Hopeless Masquerade
th14|th14.exe|modern_win|mainline|wine_thcrap|2013|Touhou 14: Double Dealing Character
th143|th143.exe|spinoff_danmaku|spinoff_danmaku|wine_thcrap|2014|Touhou 14.3: Impossible Spell Card
th145|th145.exe|spinoff_fighter|spinoff_fighter|wine_tasofro|2015|Touhou 14.5: Urban Legend in Limbo
th15|th15.exe|modern_win|mainline|wine_thcrap|2015|Touhou 15: Legacy of Lunatic Kingdom
th155|th155.exe|spinoff_fighter|spinoff_fighter|wine_tasofro|2017|Touhou 15.5: Antinomy of Common Flowers
th16|th16.exe|modern_win|mainline|wine_thcrap|2017|Touhou 16: Hidden Star in Four Seasons
th165|th165.exe|spinoff_danmaku|spinoff_danmaku|wine_thcrap|2018|Touhou 16.5: Violet Detector
th17|th17.exe|modern_win|mainline|wine_thcrap|2019|Touhou 17: Wily Beast and Weakest Creature
th175|game.exe|spinoff_fighter|spinoff_fighter|wine_tasofro|2021|Touhou 17.5: Sunken Fossil World
th18|th18.exe|modern_win|mainline|wine_thcrap|2021|Touhou 18: Unconnected Marketeers
th185|th185.exe|spinoff_danmaku|spinoff_danmaku|wine_thcrap|2022|Touhou 18.5: 100th Black Market
th19|th19.exe|modern_win|mainline|wine_thcrap|2023|Touhou 19: Unfinished Dream of All Living Ghost
th20|th20.exe|modern_win|mainline|wine_thcrap|2025|Touhou 20: Fossilized Wonders
EOF

EXPECTED_TOTAL=33
TOTAL="${#TABLE[@]}"
[ "$TOTAL" -eq "$EXPECTED_TOTAL" ] || die "la tabla tiene $TOTAL filas; se esperaban $EXPECTED_TOTAL."

# Verificación de espacio ANTES de escribir: umbral mínimo de 25 GB libres.
AVAIL_KB="$(df -Pk "$ROOT_DIR" | awk 'NR==2 {print $4}')"
MIN_KB=$((25 * 1024 * 1024))
if [ -z "$AVAIL_KB" ] || [ "$AVAIL_KB" -lt "$MIN_KB" ]; then
    echo "Espacio libre insuficiente en $ROOT_DIR: ${AVAIL_KB:-0} KB libres (mínimo requerido: ${MIN_KB} KB ≈ 25 GB)." >&2
    df -h "$ROOT_DIR" >&2
    exit 1
fi

# Verificación en runtime de las 33 anclas.
MISSING=0
for row in "${TABLE[@]}"; do
    IFS='|' read -r id anchor _era _category _runner _year _title <<< "$row"
    if [ ! -f "$ROOT_DIR/staging/$id/$anchor" ]; then
        echo "Falta el ancla '$anchor' para $id en staging/$id/" >&2
        MISSING=1
    fi
done
[ "$MISSING" -eq 0 ] || die "faltan anclas; no se empaquetó nada."

mkdir -p "$PACKAGES_DIR"
MANIFEST="$PACKAGES_DIR/manifest.json"
BUNDLE="$PACKAGES_DIR/touhou-all-games.tar.zst"
BUNDLE_SIDECAR="$BUNDLE.sha256"

STAGE_DIR=""
cleanup() {
    [ -n "$STAGE_DIR" ] && rm -rf "$STAGE_DIR"
    rm -f "$PACKAGES_DIR/.manifest.json.tmp.$$" "$PACKAGES_DIR/.bundle.tmp.$$" "$PACKAGES_DIR/.bundle.sha256.tmp.$$"
}
trap cleanup EXIT

manifest_sha_for() {
    local game_id="$1"
    [ -f "$MANIFEST" ] || { echo ""; return 0; }
    python3 - "$MANIFEST" "$game_id" <<'PY'
import json
import sys

path, game_id = sys.argv[1], sys.argv[2]
try:
    with open(path, encoding="utf-8") as fh:
        data = json.load(fh)
except Exception:
    print("")
    raise SystemExit(0)
for game in data.get("games", []):
    if game.get("id") == game_id:
        print(game.get("package", {}).get("sha256", ""))
        break
else:
    print("")
PY
}

BUILT=0
SKIPPED=0
MANIFEST_DIRTY=0

for row in "${TABLE[@]}"; do
    IFS='|' read -r id anchor _era _category _runner _year _title <<< "$row"
    FILENAME="${id}-clean-v${VERSION}.tar.zst"
    PKG_PATH="$PACKAGES_DIR/$FILENAME"
    NEED_BUILD=0

    if [ "$FORCE" -eq 1 ]; then
        NEED_BUILD=1
    elif [ ! -f "$PKG_PATH" ]; then
        NEED_BUILD=1
    else
        ACTUAL_SHA="$(sha256sum "$PKG_PATH" | awk '{print $1}')"
        KNOWN_SHA="$(manifest_sha_for "$id")"
        if [ "$KNOWN_SHA" != "$ACTUAL_SHA" ]; then
            if [ -n "$KNOWN_SHA" ]; then
                echo "AVISO: hash de $id no coincide con manifest.json; se re-registra SIN reempaquetar (usá --force para reconstruir desde staging/)." >&2
            fi
            # Paquete certificado sin entrada (bootstrap) o hash desactualizado:
            # se registra en el manifest y NO se reemplaza el paquete.
            MANIFEST_DIRTY=1
        fi
    fi

    if [ "$NEED_BUILD" -eq 1 ]; then
        echo "==> Empaquetando $id ($anchor)…"
        bash "$PACK_GAME" "$id" "$VERSION" "$anchor" "$ROOT_DIR/staging/$id" >/dev/null
        [ -f "$PKG_PATH" ] || die "pack-game.sh no generó $PKG_PATH."
        BUILT=$((BUILT + 1))
        MANIFEST_DIRTY=1
    else
        echo "==> $id ya está empaquetado y verificado; se saltea."
        SKIPPED=$((SKIPPED + 1))
    fi
done

# Manifest: se reescribe si falta, si hubo bootstrap/cambios o si se empaquetó.
MANIFEST_REWRITTEN=0
if [ "$MANIFEST_DIRTY" -eq 1 ] || [ ! -f "$MANIFEST" ]; then
    MANIFEST_TMP="$PACKAGES_DIR/.manifest.json.tmp.$$"
    PACK_TABLE="$(printf '%s\n' "${TABLE[@]}")" \
    PACKAGES_DIR="$PACKAGES_DIR" \
    PACK_VERSION="$VERSION" \
    python3 - "$MANIFEST_TMP" <<'PY'
import datetime
import hashlib
import json
import os
import sys

out_path = sys.argv[1]
packages_dir = os.environ["PACKAGES_DIR"]
version = os.environ["PACK_VERSION"]
rows = [line for line in os.environ["PACK_TABLE"].splitlines() if line.strip()]

games = []
for row in rows:
    game_id, anchor, era, category, runner, year, title = row.split("|", 6)
    filename = f"{game_id}-clean-v{version}.tar.zst"
    path = os.path.join(packages_dir, filename)
    if not os.path.isfile(path):
        raise SystemExit(f"Falta el paquete {path} al generar el manifest.")
    digest = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            digest.update(chunk)
    games.append({
        "id": game_id,
        "era": era,
        "category": category,
        "title_en": title,
        "release_year": int(year),
        "package": {
            "version": version,
            "filename": filename,
            "url": f"https://example.com/touhou/packages/{filename}",
            "size_bytes": os.path.getsize(path),
            "sha256": digest.hexdigest(),
        },
        "launch": {
            "runner": runner,
            "executable": anchor,
        },
    })

now = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
document = {
    "schema_version": 1,
    "updated_at": now,
    "games": games,
}
with open(out_path, "w", encoding="utf-8") as fh:
    json.dump(document, fh, ensure_ascii=False, indent=2)
    fh.write("\n")
PY
    mv "$MANIFEST_TMP" "$MANIFEST"
    MANIFEST_REWRITTEN=1
fi

# Bundle: solo se reconstruye si cambió algo o si falta / está inconsistente.
NEED_BUNDLE=0
if [ "$BUILT" -gt 0 ] || [ "$MANIFEST_REWRITTEN" -eq 1 ]; then
    NEED_BUNDLE=1
elif [ ! -f "$BUNDLE" ] || [ ! -f "$BUNDLE_SIDECAR" ]; then
    NEED_BUNDLE=1
else
    CURRENT_BUNDLE_SHA="$(sha256sum "$BUNDLE" | awk '{print $1}')"
    SIDECAR_SHA="$(awk 'NR==1 {print $1}' "$BUNDLE_SIDECAR")"
    [ "$CURRENT_BUNDLE_SHA" = "$SIDECAR_SHA" ] || NEED_BUNDLE=1
fi

if [ "$NEED_BUNDLE" -eq 1 ]; then
    echo "==> Construyendo bundle único…"
    STAGE_DIR="$(mktemp -d "$PACKAGES_DIR/.bundle-stage.XXXXXX")"
    cp "$MANIFEST" "$STAGE_DIR/manifest.json"
    for row in "${TABLE[@]}"; do
        IFS='|' read -r id _anchor _era _category _runner _year _title <<< "$row"
        FILENAME="${id}-clean-v${VERSION}.tar.zst"
        ln "$PACKAGES_DIR/$FILENAME" "$STAGE_DIR/$FILENAME"
    done

    mapfile -t PKG_NAMES < <(find "$STAGE_DIR" -maxdepth 1 -type f -name '*-clean-v*.tar.zst' -printf '%f\n' | LC_ALL=C sort)
    [ "${#PKG_NAMES[@]}" -eq "$EXPECTED_TOTAL" ] || die "el bundle tendría ${#PKG_NAMES[@]} paquetes; se esperaban $EXPECTED_TOTAL."

    BUNDLE_TMP="$PACKAGES_DIR/.bundle.tmp.$$"
    tar -C "$STAGE_DIR" -cf - manifest.json "${PKG_NAMES[@]}" | zstd -T0 -3 -q -f -o "$BUNDLE_TMP"
    mv "$BUNDLE_TMP" "$BUNDLE"

    SIDECAR_TMP="$PACKAGES_DIR/.bundle.sha256.tmp.$$"
    # Ruta relativa a la raíz para que `sha256sum -c packages/...sha256`
    # funcione desde el directorio del proyecto (igual que build-release.sh).
    BUNDLE_REL="${BUNDLE#"$ROOT_DIR"/}"
    (cd "$ROOT_DIR" && sha256sum "$BUNDLE_REL" > "$SIDECAR_TMP")
    mv "$SIDECAR_TMP" "$BUNDLE_SIDECAR"
else
    echo "==> Bundle y sidecar ya son consistentes; no se reescriben."
fi

echo ""
echo "Empaquetados: $BUILT / Salteados: $SKIPPED / Total: $TOTAL"
echo "Tamaño de packages/: $(du -sh "$PACKAGES_DIR" | awk '{print $1}')"
echo "Tamaño del bundle: $(du -sh "$BUNDLE" | awk '{print $1}')"
echo "Manifest: $MANIFEST"
echo "Bundle: $BUNDLE"
