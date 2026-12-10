# Touhou Launcher v1.4.1

## Correcciones

- **Tiempo jugado**: TH13 y TH14 podían mostrar miles de horas. El launcher leía mal el archivo de puntuaciones de esos juegos. Ahora el tiempo es el que mide el propio launcher en cada partida, y si ya tenías un valor imposible se corrige solo al abrirlo.
- El informe del sistema confundía una DLL de DXVK con una de Wine, y por eso además la volvía a copiar en cada partida. Corregido.

## Novedades

- **«Reparar» instala el driver Vulkan de 32 bits** cuando falta (Fedora, Debian/Ubuntu, Arch y openSUSE). Sin él DXVK no puede arrancar en los Touhou y los juegos van más lentos. El Diagnóstico muestra si lo tienes, junto al estado de DXVK.

Actualiza desde el propio launcher o descarga el AppImage de esta release. Tus juegos, partidas y configuración se conservan.
