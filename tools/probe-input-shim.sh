#!/usr/bin/env bash
# Sondea si el shim de dinput8 se carga y traduce el teclado en un juego.
# Solo lanza el launcher normal: no copia ni borra archivos del juego.
set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
cd "$ROOT"

# Grupo de sondeo válido: juegos que cargan dinput8 y aceptan el shim.
PROBE_IDS=(th105 th123 th135 th145 th155 th075 th09)
DEFAULT_IDS=("${PROBE_IDS[@]}")
LOGDIR="${TOUHOU_PROBE_LOG_DIR:-/tmp/opencode/touhou-shim-probe}"
DRY_RUN=0

is_probe_id() {
    local candidate="$1" known
    for known in "${PROBE_IDS[@]}"; do
        if [ "$candidate" = "$known" ]; then
            return 0
        fi
    done
    return 1
}

usage() {
    cat <<'EOF'
Uso: ./tools/probe-input-shim.sh [--dry-run] [id ...]

Sin ids usa: th105 th123 th135 th145 th155 th075 th09
Solo se sondean esos IDs; cualquier otro (p. ej. th175) se marca como [SKIP].

Variables:
  TOUHOU_PROBE_LOG_DIR  Directorio de logs (por defecto /tmp/opencode/touhou-shim-probe)
  TOUHOU_PROBE_TIMEOUT  Segundos máximos por juego (por defecto 900). Al agotarse,
                        el juego y su grupo de procesos se cierran forzosamente.

El script abre cada juego, espera a que lo cierres y analiza el log del shim.
No borra el log: lo necesitarás para revisar el resultado.
EOF
}

# Parseo mínimo de opciones.
IDS=()
for arg in "$@"; do
    case "$arg" in
        -h|--help)
            usage
            exit 0
            ;;
        --dry-run)
            DRY_RUN=1
            ;;
        -*)
            printf 'Opción desconocida: %s\n\n' "$arg" >&2
            usage >&2
            exit 2
            ;;
        *)
            IDS+=("$arg")
            ;;
    esac
done

if [ "${#IDS[@]}" -eq 0 ]; then
    IDS=("${DEFAULT_IDS[@]}")
fi

mkdir -p "$LOGDIR" || {
    printf 'No se pudo crear el directorio de logs: %s\n' "$LOGDIR" >&2
    exit 1
}
# Ruta absoluta para que el log de Wine sea siempre predecible.
LOGDIR="$(cd "$LOGDIR" && pwd)"
STAMP="$(date +%Y%m%d-%H%M%S)"

if [ "$DRY_RUN" -eq 0 ] && [ ! -x ./touhou-launcher ]; then
    printf 'Aviso: ./touhou-launcher no existe o no es ejecutable.\n' >&2
    printf 'Compila/instala el backend antes de lanzar (./install.sh).\n' >&2
fi
if [ "$DRY_RUN" -eq 0 ] && ! command -v timeout >/dev/null 2>&1; then
    printf 'Aviso: timeout no está disponible; los juegos se lanzarán sin límite.\n' >&2
fi

summary_id=()
summary_shim=()
summary_kbd=()
summary_tr=()
summary_log=()

printf 'Directorio de logs: %s\n\n' "$LOGDIR"

for id in "${IDS[@]}"; do
    if ! is_probe_id "$id"; then
        printf '[SKIP] %s: no usa DINPUT8 / no está en el grupo de sondeo\n' "$id"
        summary_id+=("$id")
        summary_shim+=("skip")
        summary_kbd+=("-")
        summary_tr+=("-")
        summary_log+=("-")
        continue
    fi

    game_dir=""
    if [ -d "staging/$id" ]; then
        game_dir="staging/$id"
    elif [ -d "games/$id" ]; then
        game_dir="games/$id"
    fi

    if [ -z "$game_dir" ]; then
        printf '[OMITIDO] %s: no existe staging/%s ni games/%s\n' "$id" "$id" "$id" >&2
        continue
    fi

    log_path="$LOGDIR/${id}-${STAMP}.log"
    # Wine entiende las rutas absolutas de Linux como Z:\ruta\con\barra.
    log_win="Z:$(printf '%s' "$log_path" | tr '/' '\\')"

    printf '=== %s ===\n' "$id"
    printf 'Directorio del juego: %s\n' "$game_dir"
    printf 'Log previsto: %s (Wine: %s)\n' "$log_path" "$log_win"

    if [ "$DRY_RUN" -eq 1 ]; then
        printf '[dry-run] No se lanza el juego; se probaría con TOUHOU_SHIM_LOG=%s\n\n' "$log_win"
        summary_id+=("$id")
        summary_shim+=("dry-run")
        summary_kbd+=("-")
        summary_tr+=("-")
        summary_log+=("$log_path")
        continue
    fi

    printf 'Se abrirá el juego.\n'
    printf 'Prueba W/A/S/D + J/K/L/U/I/O y las flechas + Z/X/C, y ciérralo para continuar.\n'
    if command -v timeout >/dev/null 2>&1; then
        printf 'Aviso: si el juego sigue abierto a los %s s, se cerrará forzosamente.\n' \
            "${TOUHOU_PROBE_TIMEOUT:-900}"
    fi
    printf 'Pulsa Enter para lanzar...'
    IFS= read -r _ || true

    if command -v timeout >/dev/null 2>&1; then
        # Sin --foreground: timeout usa un grupo de procesos propio y lo mata
        # entero (incluidas las instancias de Wine), evitando huérfanos.
        TOUHOU_SHIM_LOG="$log_win" timeout --kill-after=5 "${TOUHOU_PROBE_TIMEOUT:-900}" \
            ./touhou-launcher cli launch "$id"
        launch_status=$?
        if [ "$launch_status" -eq 124 ] || [ "$launch_status" -eq 137 ]; then
            printf 'Aviso: timeout agotado; el juego y sus procesos Wine se cerraron forzosamente.\n'
        fi
    else
        printf 'Aviso: timeout no disponible; se ejecuta sin límite de tiempo.\n'
        TOUHOU_SHIM_LOG="$log_win" ./touhou-launcher cli launch "$id"
        launch_status=$?
    fi
    if [ "$launch_status" -ne 0 ] && [ "$launch_status" -ne 124 ] && [ "$launch_status" -ne 137 ]; then
        printf 'Aviso: el launcher terminó con código %s (puede ser normal al cerrar).\n' "$launch_status"
    fi

    if [ ! -s "$log_path" ]; then
        printf '[SIN SHIM] %s: no cargó dinput8 (o no usa DINPUT8)\n' "$id"
        printf 'Log: %s (no existe o está vacío)\n\n' "$log_path"
        summary_id+=("$id")
        summary_shim+=("no")
        summary_kbd+=("-")
        summary_tr+=("-")
        summary_log+=("$log_path")
        continue
    fi

    ini_line="$(grep -m1 'ini=' "$log_path" || true)"
    pairs_line="$(grep -m1 -o 'pairs=[0-9]*' "$log_path" || true)"
    state_calls="$(grep -c 'GetDeviceState' "$log_path" || true)"

    if grep -q 'keyboard=1' "$log_path"; then
        kbd="sí"
    else
        kbd="no"
    fi
    if grep -q 'translated=1' "$log_path"; then
        translated="sí"
    else
        translated="no"
    fi

    printf 'Shim cargado: sí\n'
    printf '  ini: %s\n' "${ini_line:-<sin línea ini=>}"
    printf '  pairs: %s\n' "${pairs_line:-<sin línea pairs=>}"
    printf '  keyboard=1: %s\n' "$kbd"
    printf '  translated=1: %s\n' "$translated"
    printf '  líneas GetDeviceState: %s\n' "$state_calls"
    printf 'Log completo: %s\n\n' "$log_path"

    summary_id+=("$id")
    summary_shim+=("sí")
    summary_kbd+=("$kbd")
    summary_tr+=("$translated")
    summary_log+=("$log_path")
done

printf '\nResumen\n'
printf '%-8s | %-11s | %-7s | %-9s | %s\n' 'id' 'shim_cargado' 'teclado' 'traducido' 'log'
printf '%-8s-+-%-11s-+-%-7s-+-%-9s-+-%s\n' '--------' '-----------' '-------' '---------' '---'
if [ "${#summary_id[@]}" -eq 0 ]; then
    printf '(sin juegos procesados)\n'
else
    for i in "${!summary_id[@]}"; do
        printf '%-8s | %-11s | %-7s | %-9s | %s\n' \
            "${summary_id[$i]}" "${summary_shim[$i]}" "${summary_kbd[$i]}" \
            "${summary_tr[$i]}" "${summary_log[$i]}"
    done
fi
