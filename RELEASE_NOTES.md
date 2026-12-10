# Touhou Launcher v1.3.1

## Rendimiento

- Arreglados los bajones de FPS de TH07 (y del resto de juegos DirectX 8/9) en equipos donde no se había pulsado «Reparar», como un Fedora recién instalado. El AppImage traía DXVK (Vulkan), pero nunca llegaba a instalarse y los juegos iban por WineD3D (OpenGL), más lento. Ahora se instala solo al lanzar el primer juego.

## Controles

- La ficha de cada juego muestra sus controles como teclas dibujadas. Pulsa una tecla con el launcher abierto y verás cuál se ilumina y para qué sirve en ese juego.

## Registros

- El registro de cada juego empieza con un resumen de cómo se lanzó: versión de Wine, motor gráfico (DXVK o WineD3D), Gamescope y resolución. Si falta DXVK, aparece un aviso.
- La consola de registros muestra ese resumen al cerrar la partida, sin leer nada mientras juegas para no restar rendimiento.

## Otros

- Retirado el empaquetado Flatpak: el launcher se distribuye solo como AppImage.

Actualiza desde el propio launcher o descarga el AppImage de esta release. Tus juegos, partidas y configuración se conservan.
