# Touhou Project Launcher v1.2.1

## Correcciones

- **Wine del AppImage:** el paquete ya no incluye un Wine incompleto que fallaba al arrancar en Fedora con «could not load ntdll.so». El AppImage ahora usa el Wine del sistema; si no está instalado, el diagnóstico (`cli doctor`) lo detecta y ofrece cómo instalarlo.

## Incluido

- **PC-98 (TH01–TH05):** el AppImage empaqueta RetroArch y el núcleo `np2kai`, con soporte para ejecutar los juegos PC-98 sin instalar el emulador por separado.
- El paquete omite el Wine incompleto para reducir tamaño y evitar arranques fallidos; el Wine completo lo aporta el sistema.

Actualiza desde el propio launcher o descarga el AppImage de esta release. Tus partidas, configuración y prefijo de Wine se conservan.
