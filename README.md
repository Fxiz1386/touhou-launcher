# Touhou Launcher (Linux)

Launcher para jugar Touhou Project en Linux. Instala los juegos desde sus
archivos, configura Wine, la pantalla completa (Gamescope) y la traducción al
inglés (THCrap), y deja los controles listos para jugar con teclado.

Es un proyecto hecho por fans. No incluye ningún juego: necesitas tus propias
copias. Touhou Project y todos sus personajes, música y juegos son de
ZUN / Team Shanghai Alice.

## Qué hace

- Reconoce el juego al instalar un `.zip`, `.7z` o `.rar` (también los de
  Moriya Shrine con contraseña) o al importar el bundle `.tar.zst`.
- Pantalla completa sin bordes con Gamescope, a 60 FPS, con DXVK.
- Traducción al inglés con THCrap, sin ventanas extra ni actualizaciones.
- Juegos de PC-98 (TH01–TH05) con RetroArch y np2kai.
- Récords, tiempo de juego y una consola de registros por si algo falla.

## Controles

En los 33 juegos puedes usar el teclado moderno sin perder las teclas
originales:

| Acción | Moderno | Original |
| --- | --- | --- |
| Moverse | `W` `A` `S` `D` | Flechas |
| Disparo | `J` | `Z` |
| Bomba | `K` | `X` |
| Foco / especial | `L` | `Shift` / `C` |

Los juegos de lucha usan además `U` `I` `O` para sus botones extra. La ficha de
cada juego en el launcher muestra sus teclas exactas.

## Instalación (AppImage)

1. Descarga `TouhouLauncher-x86_64.AppImage` desde
   [Releases](https://github.com/Fxiz1386/touhou-launcher/releases/latest).
2. Dale permiso de ejecución y ábrelo:
   ```bash
   chmod +x TouhouLauncher-x86_64.AppImage
   ./TouhouLauncher-x86_64.AppImage
   ```

La primera vez se instala solo en `~/.local/share/touhou-launcher/app/`, crea
el acceso en el menú y borra copias viejas. Desde ahí se actualiza solo al
arrancar. Puedes borrar el archivo descargado (o dejar que lo haga él).

### Paquetes del sistema

El launcher necesita Wine con soporte de 32 bits. Si falta algo, la ventana de
**Diagnóstico** te dice qué y te da el comando para tu distro.

**Fedora**
```bash
sudo dnf install wine winetricks cabextract gamescope 7zip
```

**Ubuntu, Linux Mint, Debian** (en Debian activa `contrib`; en Ubuntu, `multiverse`)
```bash
sudo dpkg --add-architecture i386 && sudo apt update
sudo apt install wine wine64 wine32:i386 winetricks cabextract p7zip-full
```

**Arch Linux**
```bash
sudo pacman -S wine winetricks cabextract gamescope 7zip
```

Gamescope es opcional (sin él, los juegos van en ventana). RetroArch solo hace
falta para los PC-98; el núcleo np2kai ya viene en el AppImage.

### Distros probadas

- Fedora 44: todo el catálogo probado juego por juego.
- Ubuntu 22.04 / 24.04 y Debian 12: probados el backend y la instalación de
  Wine en contenedores limpios. Ubuntu 22.04 trae un Wine antiguo (6.0); si
  algún juego falla, instala Wine desde [WineHQ](https://wiki.winehq.org/Download).

## Agregar juegos

- **Instalar ZIP**: elige el archivo del juego y el launcher hace el resto.
- **Importar bundle**: si tienes el paquete `touhou-all-games.tar.zst`, instala
  todos los juegos que te falten de una vez.

Al desinstalar un juego, tus partidas y récords se guardan en `backups/` y
vuelven solas si lo instalas otra vez.

## Desde el código

```bash
git clone https://github.com/Fxiz1386/touhou-launcher.git
cd touhou-launcher
./install.sh     # compila y crea el acceso en el menú
./launch.sh      # abre el launcher
./update.sh      # baja cambios y recompila
./uninstall.sh   # quita el launcher
```

Hace falta Rust (cargo) y Node.js 18 o superior.

- `th12-launcher/`: backend en Rust (Wine, Gamescope, instalación, parches).
- `danmaku-launcher/`: interfaz (Electron + React).
- `tools/qa-loop.sh`: prueba los juegos uno por uno y guarda un informe.

## Problemas conocidos

- TH10.5 y TH12.3 se juegan en ventana: su modo de pantalla completa se cierra
  bajo Wine.

## Licencia

Código bajo licencia MIT. Touhou Project pertenece a ZUN / Team Shanghai Alice.
