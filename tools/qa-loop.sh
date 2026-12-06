#!/usr/bin/env bash
# Bucle de certificación QA: lanza cada juego con el backend real, espera a que
# lo cierres, resume su log (render, saltos de pantalla, errores) y te pide el
# veredicto. Los resultados se guardan en logs/qa-<fecha>.md para pasarlos a
# docs/QA_MATRIX.md. No modifica archivos de los juegos por su cuenta: solo
# hace lo mismo que el botón «Jugar».
set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
cd "$ROOT"

BLOCK3=(th10 th11 th12 th13 th14 th15 th16 th17 th18 th19 th20)
BLOCK4=(th095 th125 th128 th143 th165 th185)
BLOCK5=(th075 th105 th123 th135 th145 th155 th175)

MODE="fullscreen_fsr"
LANG_CODE="en"
FROM=""
IDS=()

usage() {
    cat <<'EOF'
Uso: ./tools/qa-loop.sh [opciones] [id ...]

Sin ids recorre los bloques pendientes 3, 4 y 5 (27 juegos).

Opciones:
  --block N        Solo el bloque N (3 = era moderna, 4 = spin-offs, 5 = lucha).
  --from ID        Empieza en ese juego (para retomar una sesión).
  --mode MODO      fullscreen_fsr (por defecto), fullscreen_int, window_1280,
                   window_960 o window_640.
  --lang IDIOMA    en (por defecto), es o ja.
  -h, --help       Esta ayuda.

En cada juego:
  1. Muestra qué comprobar y las teclas que deben funcionar.
  2. Enter lo lanza; juega un poco y ciérralo.
  3. Resume el log y pide: [o]k · [f]allo (con nota) · [r]epetir · [s]altar · [q]salir.

TOUHOU_SHIM_LOG=1 activa los logs de diagnóstico de los traductores de teclas.
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        --block)
            case "${2:-}" in
                3) IDS+=("${BLOCK3[@]}") ;;
                4) IDS+=("${BLOCK4[@]}") ;;
                5) IDS+=("${BLOCK5[@]}") ;;
                *) echo "Bloque no válido: ${2:-} (usa 3, 4 o 5)" >&2; exit 2 ;;
            esac
            shift 2 ;;
        --from) FROM="${2:-}"; shift 2 ;;
        --mode) MODE="${2:-}"; shift 2 ;;
        --lang) LANG_CODE="${2:-}"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        -*) echo "Opción desconocida: $1" >&2; usage; exit 2 ;;
        *) IDS+=("$1"); shift ;;
    esac
done
[ ${#IDS[@]} -eq 0 ] && IDS=("${BLOCK3[@]}" "${BLOCK4[@]}" "${BLOCK5[@]}")

if [ -n "$FROM" ]; then
    trimmed=()
    found=0
    for id in "${IDS[@]}"; do
        [ "$id" = "$FROM" ] && found=1
        [ "$found" -eq 1 ] && trimmed+=("$id")
    done
    if [ "$found" -eq 0 ]; then
        echo "--from $FROM no está en la lista de juegos." >&2
        exit 2
    fi
    IDS=("${trimmed[@]}")
fi

BIN="./touhou-launcher"
if [ ! -x "$BIN" ]; then
    echo "No existe ./touhou-launcher: ejecuta ./install.sh primero." >&2
    exit 1
fi
command -v python3 >/dev/null 2>&1 || { echo "Hace falta python3." >&2; exit 1; }

STATUS_JSON="$(mktemp)"
trap 'rm -f "$STATUS_JSON"' EXIT
"$BIN" cli status >"$STATUS_JSON" 2>/dev/null || { echo "cli status falló." >&2; exit 1; }

mkdir -p logs
REPORT="logs/qa-$(date +%Y%m%d-%H%M).md"
{
    echo "# Sesión QA $(date '+%Y-%m-%d %H:%M')"
    echo
    # Ojo: el backend sin `cli` abre la GUI Slint de respaldo; nunca se le
    # llama aquí sin `cli`. La versión se toma del commit actual.
    echo "Modo \`$MODE\`, idioma \`$LANG_CODE\`, commit \`$(git rev-parse --short HEAD 2>/dev/null || echo '?')\`."
    echo
    echo "| ID | Veredicto | Render | Saltos (recreaciones) | Buffer | Nota |"
    echo "| :--- | :---: | :--- | :---: | :--- | :--- |"
} >"$REPORT"

# Ficha del juego: título, instalado y controles (de controls.rs vía cli status).
game_card() {
    python3 -I - "$STATUS_JSON" "$1" <<'PY'
import json, sys
games = json.load(open(sys.argv[1]))
game = next((g for g in games if g.get("id") == sys.argv[2]), None)
if game is None:
    print("NOT_FOUND")
    sys.exit(0)
print("INSTALLED" if game.get("installed") else "MISSING")
print(game.get("title", sys.argv[2]))
controls = game.get("controls") or {}
print(f"  Movimiento: {controls.get('movement', '?')}")
for action in controls.get("actions", []):
    print(f"  {action.get('name')}: {action.get('keys')}")
PY
}

# Resumen del log del juego: renderizador, recreaciones del swapchain, buffer.
log_summary() {
    python3 -I - "logs/$1.log" <<'PY'
import re, sys
try:
    text = open(sys.argv[1], encoding="utf-8", errors="replace").read()
except OSError:
    print("sin log|-|-|-")
    sys.exit(0)
text = re.sub(r"\x1b\[[0-9;]*m", "", text)
dxvk = re.search(r"DXVK: (v[\d.]+)", text)
render = f"DXVK {dxvk.group(1)}" if dxvk else ("WineD3D/otro" if "Lanzando" in text else "?")
recreate = text.count("VK_SUBOPTIMAL_KHR")
buffers = sorted(set(re.findall(r"Buffer size:\s+(\d+x\d+)", text)))
errors = len(re.findall(r"^err:|Unhandled exception|page fault", text, re.M))
gamescope = re.search(r"gamescope: ([^)]*)\)", text)
print(f"{render}|{recreate}|{', '.join(buffers) or '-'}|{errors}|{gamescope.group(1) if gamescope else '?'}")
PY
}

total=${#IDS[@]}
index=0
ok=0
failed=0
skipped=0
for id in "${IDS[@]}"; do
    index=$((index + 1))
    mapfile -t card < <(game_card "$id")
    echo
    echo "════════════════════════════════════════════════════════════"
    if [ "${card[0]:-}" != "INSTALLED" ]; then
        echo "[$index/$total] $id: no instalado, se salta."
        echo "| \`$id\` | ➖ | - | - | - | no instalado |" >>"$REPORT"
        skipped=$((skipped + 1))
        continue
    fi
    echo "[$index/$total] ${card[1]} ($id)"
    echo "Comprueba: sin ventanas emergentes · pantalla completa a 60 FPS sin saltos"
    echo "           · WASD/JKL y flechas/Z/X · textos en $LANG_CODE"
    printf '%s\n' "${card[@]:2}"

    while true; do
        read -r -p "Enter = lanzar · s = saltar · q = salir: " go
        case "$go" in
            q|Q) echo "Sesión interrumpida."; break 2 ;;
            s|S)
                echo "| \`$id\` | ⏭ | - | - | - | saltado |" >>"$REPORT"
                skipped=$((skipped + 1))
                continue 2 ;;
        esac

        started=$(date +%s)
        output="$("$BIN" cli launch "$id" "$MODE" "$LANG_CODE" 2>/dev/null)"
        elapsed=$(( $(date +%s) - started ))
        IFS='|' read -r render recreate buffers errors gamescope < <(log_summary "$id")
        launch_ok="no"
        printf '%s' "$output" | grep -q '"success":true' && launch_ok="sí"
        echo "→ Cerrado tras ${elapsed}s · lanzamiento correcto: $launch_ok · Gamescope: $gamescope"
        echo "  Render: $render · recreaciones de swapchain: $recreate · buffer: $buffers · errores en log: $errors"
        [ "$launch_ok" = "no" ] && echo "  Salida: $output"
        [ "${recreate:-0}" -gt 3 ] 2>/dev/null && echo "  ⚠ Muchas recreaciones: probablemente hubo saltos de pantalla."

        read -r -p "[o]k · [f]allo · [r]epetir · [s]altar · [q]salir: " verdict
        case "$verdict" in
            r|R) continue ;;
            f|F)
                read -r -p "¿Qué falló? (una línea): " note
                note="${note//|/\/}"
                echo "| \`$id\` | ❌ | $render | $recreate | $buffers | $note |" >>"$REPORT"
                failed=$((failed + 1))
                break ;;
            s|S)
                echo "| \`$id\` | ⏭ | $render | $recreate | $buffers | saltado tras lanzar |" >>"$REPORT"
                skipped=$((skipped + 1))
                break ;;
            q|Q)
                echo "| \`$id\` | ⏭ | $render | $recreate | $buffers | sesión interrumpida |" >>"$REPORT"
                echo "Sesión interrumpida."
                break 2 ;;
            *)
                read -r -p "Nota opcional (Enter para ninguna): " note
                note="${note//|/\/}"
                echo "| \`$id\` | ✅ | $render | $recreate | $buffers | $note |" >>"$REPORT"
                ok=$((ok + 1))
                break ;;
        esac
    done
done

{
    echo
    echo "**Resumen:** $ok ✅ · $failed ❌ · $skipped ⏭ de $total."
} >>"$REPORT"
echo
echo "Resumen: $ok correctos, $failed con fallos, $skipped saltados."
echo "Informe: $ROOT/$REPORT"
