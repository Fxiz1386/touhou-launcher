# Touhou Launcher v1.5.0

## Estadísticas de tus partidas

- La ficha de cada juego tiene una sección nueva, **Estadísticas**, con datos reales leídos del archivo de puntuaciones del propio juego: tu mejor puntuación por dificultad, partidas jugadas y completadas, tiempo en partida, las cartas de hechizo que más se te resisten y tus mejores puntuaciones de práctica por fase. Disponible para TH06–TH08 y TH10–TH18.
- Solo se muestran datos comprobados. Cada lectura se valida, y los resultados se han contrastado con la pantalla «Player Data» de los juegos. Si un juego no guarda un dato (por ejemplo, TH06 no guarda el número de partidas), se indica en lugar de inventarlo.
- El récord de la biblioteca sale ahora de esa misma lectura verificada. Antes, TH06 y TH12 mostraban 0.

## Preferencias

- Nuevo botón **⚙ Preferencias** en la barra superior, con todo en un solo sitio: tema, fondo animado, minimizar al jugar, mostrar el juego en Discord, buscar actualizaciones, la carpeta de datos y exportar los registros.
- **Accesibilidad**:
  - fuente **OpenDyslexic**, pensada para la dislexia (los títulos en japonés siguen en su fuente);
  - **tamaño del texto** del 90 % al 130 %; solo agranda las letras y el resto de la interfaz se mantiene.
- **Probador de mando**: el mando aparece dibujado y se ilumina en vivo al pulsar botones o mover los sticks. Muestra las etiquetas de Xbox, PlayStation o Nintendo según el mando.

## Discord

- Mientras juegas, tu perfil de Discord muestra el juego, el tiempo de partida y su portada. Si Discord no está abierto no hace nada, y se puede desactivar en Preferencias.

## Añadir juegos

- «Instalar ZIP» e «Importar juegos» se unen en **«Añadir juegos»**: un solo sitio para instalar un juego suelto (ZIP, 7z o RAR) o un paquete de varios. Los que tengas en Descargas aparecen solos.

## Más ligero

- **El fondo animado gasta menos de la mitad de CPU** que antes. Además, se detiene cuando el launcher está en segundo plano o hay una ventana abierta encima, y mientras juegas no consume nada.
- Las fuentes vienen incluidas en el launcher: se ve igual sin conexión a Internet y ya no se conecta a Google al arrancar.
- Las portadas ocupan mucho menos (de 21 MB a 3,6 MB).

## Correcciones

- La consola de registros podía mostrar el registro de la partida anterior si un lanzamiento fallaba antes de empezar. Corregido.
- Arreglos menores de estabilidad encontrados en una revisión de todo el código.

Actualiza desde el propio launcher o descarga el AppImage de esta release. Tus juegos, partidas y configuración se conservan.
