#!/usr/bin/env bash
set -e

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

SKIP_FRONTEND=false
if [[ "$*" == *"--skip-frontend"* ]]; then
    SKIP_FRONTEND=true
fi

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

echo "=== Configurando Touhou Project Launcher ==="

install_system_packages() {
    local missing=("$@")
    if [ ${#missing[@]} -eq 0 ]; then
        return 0
    fi

    echo ""
    echo "Faltan paquetes necesarios en el sistema: ${missing[*]}"
    if [ -t 0 ]; then
        read -p "¿Deseas intentar instalarlos automáticamente con sudo? (s/N): " -r resp
        if [[ "$resp" =~ ^[sSyY]$ ]]; then
            if command -v dnf >/dev/null 2>&1; then
                sudo dnf install -y "${missing[@]}"
            elif command -v apt-get >/dev/null 2>&1; then
                sudo apt-get update && sudo apt-get install -y "${missing[@]}"
            elif command -v pacman >/dev/null 2>&1; then
                sudo pacman -S --needed --noconfirm "${missing[@]}"
            elif command -v zypper >/dev/null 2>&1; then
                sudo zypper install -y "${missing[@]}"
            else
                echo "No se reconoció el gestor de paquetes. Por favor instálalos manualmente: ${missing[*]}"
            fi
        fi
    else
        echo "Ejecuta tu gestor de paquetes para instalarlos: ${missing[*]}"
    fi
}

if [[ "$*" != *"--skip-deps"* ]]; then
    echo "[1/6] Comprobando dependencias del sistema..."
    missing_pkgs=()

    if ! command -v wine >/dev/null 2>&1; then
        echo "✗ Wine no detectado."
        missing_pkgs+=("wine")
    else
        echo "✓ Wine detectado: $(wine --version)"
    fi

    if ! command -v node >/dev/null 2>&1; then
        echo "✗ Node.js no detectado."
        missing_pkgs+=("nodejs")
    else
        echo "✓ Node.js detectado: $(node --version)"
    fi

    if ! command -v npm >/dev/null 2>&1; then
        missing_pkgs+=("npm")
    fi

    if command -v gamescope >/dev/null 2>&1; then
        echo "✓ Gamescope detectado (escalado FSR disponible)."
    else
        echo "ℹ Gamescope no detectado (opcional, para escalado FSR a pantalla completa)."
    fi

    if [ ${#missing_pkgs[@]} -gt 0 ]; then
        install_system_packages "${missing_pkgs[@]}"
    fi
else
    echo "[1/6] Omitiendo comprobación de paquetes del sistema (--skip-deps)."
fi

# 2. Backend nativo primero: si npm falla, el motor ya quedó actualizado.
echo "[2/6] Verificando/compilando backend nativo..."
REBUILD=false
if [ ! -f "$DIR/touhou-launcher" ]; then
    REBUILD=true
# `-nt` sobre una carpeta compara la fecha de la carpeta, que no cambia al
# editar un archivo existente: se busca cualquier archivo más nuevo que el
# binario en el código, los assets embebidos (include_bytes!) y el manifiesto.
elif [ -n "$(find "$DIR/th12-launcher/src" "$DIR/th12-launcher/assets" \
        "$DIR/th12-launcher/Cargo.toml" "$DIR/th12-launcher/Cargo.lock" \
        -type f -newer "$DIR/touhou-launcher" -print -quit 2>/dev/null)" ]; then
    echo "Fuente de th12-launcher más nueva que binario; recompilando..."
    REBUILD=true
fi
if [ "$REBUILD" = true ]; then
    if command -v cargo >/dev/null 2>&1; then
        echo "Compilando backend nativo en Rust (cargo build --release)..."
        (cd "$DIR/th12-launcher" && cargo build --release)
        cp "$DIR/th12-launcher/target/release/th12-launcher" "$DIR/touhou-launcher"
    else
        echo "Aviso: cargo no disponible; no se puede compilar backend."
    fi
fi

# 3. Dependencias de la interfaz y compilación (con respaldo/restauración de dist)
echo "[3/6] Actualizando interfaz de usuario..."
if [ "$SKIP_FRONTEND" = true ]; then
    echo "Omitiendo interfaz (--skip-frontend)."
else
    update_frontend 0
fi

# 4. Permisos de ejecutables
echo "[4/6] Asignando permisos..."
chmod +x "$DIR/launch.sh"
[ -f "$DIR/update.sh" ] && chmod +x "$DIR/update.sh"
[ -f "$DIR/uninstall.sh" ] && chmod +x "$DIR/uninstall.sh"
chmod +x "$DIR/touhou-launcher"
[ -f "$DIR/th12-launcher-bin" ] && chmod +x "$DIR/th12-launcher-bin"

# 5. Directorios de trabajo
echo "[5/6] Creando carpetas de datos..."
mkdir -p "$DIR/games"
mkdir -p "$DIR/pfx"
mkdir -p "$DIR/backups"
mkdir -p "$DIR/music"

# 6. Acceso directo de escritorio
echo "[6/6] Instalando acceso directo de escritorio..."
ICON_SRC="$DIR/danmaku-launcher/public/launcher_icon.png"
ICON_DEST_DIR="$HOME/.local/share/icons/hicolor/512x512/apps"
mkdir -p "$ICON_DEST_DIR"
if [ -f "$ICON_SRC" ]; then
    cp "$ICON_SRC" "$ICON_DEST_DIR/touhou-launcher.png"
fi

DESKTOP_DIR="$HOME/.local/share/applications"
mkdir -p "$DESKTOP_DIR"
cat << EOF > "$DESKTOP_DIR/touhou-launcher.desktop"
[Desktop Entry]
Name=Touhou Launcher
GenericName=Danmaku Shoot 'em up Launcher
Comment=Lanzador e instalador para Touhou Project en Linux
Exec="$DIR/launch.sh"
Path=$DIR
Icon=touhou-launcher
Terminal=false
Type=Application
Categories=Game;ArcadeGame;
StartupWMClass=touhou-launcher
StartupNotify=true
EOF

chmod +x "$DESKTOP_DIR/touhou-launcher.desktop"
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$DESKTOP_DIR" 2>/dev/null || true
fi

echo ""
echo "Instalación completada con éxito."
echo "Puedes iniciar el lanzador ejecutando: ./launch.sh"
echo "O buscando 'Touhou Project Launcher' en tu menú de aplicaciones."
