#!/usr/bin/env bash
# Actualizador de Touhou Project Launcher para Linux
set -e

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$DIR"

# Actualiza la interfaz Electron sin destruir una versión funcional.
# force_build=1 recompila siempre; force_build=0 solo si falta dist/index.html
# o si npm install falló (para intentar el build con node_modules existente).
update_frontend() {
    local force_build="${1:-0}"
    local launcher_dir="$DIR/danmaku-launcher"
    local dist_dir="$launcher_dir/dist"
    local backup_dir="$launcher_dir/.dist-backup"
    local install_ok=0
    local backup_ready=0
    local need_build=0

    if [ ! -d "$launcher_dir" ]; then
        echo "Aviso: no se encontró danmaku-launcher; se omite la interfaz."
        return 0
    fi

    if ! command -v npm >/dev/null 2>&1; then
        echo "Aviso: npm no encontrado. Se conserva la interfaz actual."
        return 0
    fi

    echo "Instalando/verificando paquetes de Electron y React (npm install)..."
    if (cd "$launcher_dir" && npm install); then
        install_ok=1
    elif (cd "$launcher_dir" && npm install --legacy-peer-deps); then
        echo "npm install completado con --legacy-peer-deps."
        install_ok=1
    else
        echo "Aviso: 'npm install' falló (normal y --legacy-peer-deps)."
    fi

    if [ "$install_ok" -eq 0 ] && [ ! -d "$launcher_dir/node_modules" ]; then
        echo "La interfaz no se pudo actualizar; se conserva la versión anterior. El motor Rust sí se actualizó."
        return 0
    fi

    if [ "$force_build" -eq 1 ] || [ ! -f "$dist_dir/index.html" ] || [ "$install_ok" -eq 0 ]; then
        need_build=1
    fi

    if [ "$need_build" -eq 0 ]; then
        echo "La interfaz ya está compilada; no se recompila."
        return 0
    fi

    # Respaldo hermano en el mismo filesystem antes de tocar dist.
    # Solo se respalda un dist con interfaz válida (index.html). Si el dist
    # actual está parcial, nunca se pisa un respaldo válido ya existente.
    if [ -d "$dist_dir" ]; then
        if [ -f "$dist_dir/index.html" ]; then
            rm -rf "$backup_dir"
            if cp -a "$dist_dir" "$backup_dir"; then
                backup_ready=1
            else
                echo "Aviso: no se pudo respaldar la interfaz actual; se omite la compilación para conservarla."
                rm -rf "$backup_dir"
                return 0
            fi
        elif [ -d "$backup_dir" ]; then
            backup_ready=1
            echo "Aviso: el dist actual está incompleto (sin index.html); se conserva el respaldo válido existente en: $backup_dir"
        else
            backup_ready=0
            echo "Aviso: el dist actual está incompleto (sin index.html) y no hay respaldo; si el build falla se eliminará el dist parcial."
        fi
    fi

    echo "Compilando interfaz web (npm run build)..."
    local build_ok=0
    if (cd "$launcher_dir" && npm run build); then
        if [ -f "$dist_dir/index.html" ]; then
            build_ok=1
        else
            echo "Aviso: 'npm run build' terminó con código 0 pero no generó dist/index.html."
        fi
    fi

    if [ "$build_ok" -eq 1 ]; then
        rm -rf "$backup_dir"
        rm -rf "$launcher_dir"/dist.broken.*
        return 0
    fi

    echo "La interfaz no se pudo actualizar; se conserva la versión anterior. El motor Rust sí se actualizó."
    if [ "$backup_ready" -eq 1 ] && [ -d "$backup_dir" ]; then
        local broken_dir="$launcher_dir/dist.broken.$$"
        rm -rf "$broken_dir"
        if [ -d "$dist_dir" ] && ! mv "$dist_dir" "$broken_dir"; then
            echo "Aviso: no se pudo apartar el dist parcial; se conserva el respaldo en: $backup_dir"
            return 0
        fi
        if mv "$backup_dir" "$dist_dir"; then
            rm -rf "$broken_dir"
        else
            # La restauración falló: si el dist quedó ausente, recuperar el broken
            # para no dejar la interfaz sin carpeta. Nunca se borra el respaldo.
            if [ ! -d "$dist_dir" ] && [ -d "$broken_dir" ]; then
                if mv "$broken_dir" "$dist_dir"; then
                    echo "Aviso: se devolvió el dist previo a '$dist_dir' para no dejar la interfaz ausente."
                else
                    echo "Aviso: el dist previo quedó en '$broken_dir'."
                fi
            fi
            echo "Aviso: no se pudo restaurar '$backup_dir' en '$dist_dir'."
            echo "La copia válida queda intacta en: $backup_dir"
        fi
    else
        # Sin respaldo: eliminar el dist parcial para que el launcher use el backend nativo.
        rm -rf "$dist_dir"
    fi
    return 0
}

echo "============================================="
echo "    Actualizando Touhou Project Launcher     "
echo "============================================="
echo ""

# 1. Obtener los últimos cambios de GitHub
if [ -d "$DIR/.git" ]; then
    # Guard: abortar antes de git pull si hay cambios locales sin commitear.
    # "-uno" excluye los archivos untracked, que no bloquean la actualización.
    if [ -n "$(git status --porcelain -uno)" ]; then
        echo ""
        echo "Error: hay cambios locales sin commitear; se aborta antes de 'git pull'"
        echo "para no perder tu trabajo. Archivos modificados:"
        git status --short -uno
        echo ""
        echo "Commiteá tus cambios y volvé a ejecutar ./update.sh"
        exit 1
    fi
    echo "[1/4] Descargando últimos cambios de GitHub (git pull)..."
    git pull origin main
else
    echo "[1/4] Descargando última versión de GitHub..."
    if command -v curl >/dev/null 2>&1; then
        curl -sL "https://github.com/Fxiz1386/touhou-launcher/archive/refs/heads/main.tar.gz" | tar -xz --strip-components=1
    elif command -v wget >/dev/null 2>&1; then
        wget -qO- "https://github.com/Fxiz1386/touhou-launcher/archive/refs/heads/main.tar.gz" | tar -xz --strip-components=1
    else
        echo "Error: Se requiere git, curl o wget para actualizar."
        exit 1
    fi
fi

# 2. Compilar backend primero: si npm falla, el motor Rust ya quedó actualizado
echo "[2/4] Verificando motor en Rust..."
if command -v cargo >/dev/null 2>&1 && [ -d "$DIR/th12-launcher" ]; then
    echo "Compilando nueva versión de Rust en release..."
    (cd "$DIR/th12-launcher" && cargo build --release)
    cp "$DIR/th12-launcher/target/release/th12-launcher" "$DIR/touhou-launcher"
    # th12-launcher-bin queda intacto: es el binario de emergencia (último recurso).
fi

# 3. Actualizar dependencias y compilar frontend con respaldo/restauración de dist
echo "[3/4] Verificando interfaz de usuario..."
update_frontend 1

# 4. Asignar permisos y actualizar acceso directo
echo "[4/4] Actualizando permisos y accesos directos..."
chmod +x "$DIR/launch.sh" "$DIR/install.sh" "$DIR/update.sh" "$DIR/uninstall.sh"
[ -f "$DIR/touhou-launcher" ] && chmod +x "$DIR/touhou-launcher"
[ -f "$DIR/th12-launcher-bin" ] && chmod +x "$DIR/th12-launcher-bin"

# Actualizar el icono y acceso directo de escritorio (sin repetir la interfaz)
"$DIR/install.sh" --skip-deps --skip-frontend 2>/dev/null || true

echo ""
echo "============================================="
echo " ✓ ¡Touhou Project Launcher actualizado con éxito! "
echo "============================================="
echo "Puedes iniciar el lanzador ejecutando: ./launch.sh"
echo ""
