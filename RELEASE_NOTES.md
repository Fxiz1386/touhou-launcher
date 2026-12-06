# Touhou Project Launcher v1.2.2

## Correcciones

- **Instalación de dependencias en Fedora:** la reparación automática fallaba si la caché de `dnf` estaba desactualizada (error 404 en todos los mirrors) y no instalaba nada, ni siquiera Wine. Ahora refresca los metadatos antes de instalar y un repositorio de terceros roto ya no bloquea la instalación.
- **Gamescope y RetroArch:** la reparación los instala junto a Wine, winetricks y cabextract, en un solo paso. Antes había que instalarlos a mano.

## Novedades

- **Acceso directo en el menú de aplicaciones:** al abrir el AppImage, el launcher se añade automáticamente al menú de tu escritorio con su icono. Si mueves el AppImage, el acceso se actualiza solo.

Actualiza desde el propio launcher o descarga el AppImage de esta release. Tus partidas, configuración y prefijo de Wine se conservan.
