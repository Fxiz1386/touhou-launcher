/*
 * Traduccion WASD/JKL para juegos que leen el teclado con GetAsyncKeyState
 * (TH17.5). Logica pura, sin Windows, para poder probarla en el host.
 *
 * El juego pregunta por la tecla que tiene asignada (p. ej. VK_UP). La
 * respuesta es la de esa tecla OR la de las teclas modernas que la
 * representan (W -> Arriba). Las teclas de fabrica siguen funcionando.
 */
#ifndef TOUHOU_KEYSTATE_MAP_H
#define TOUHOU_KEYSTATE_MAP_H

#include <stdint.h>
#include <stddef.h>

#define KEYSTATE_MAP_COUNT 7

/* Teclas modernas fijas, en el orden de las acciones de system.dat:
 * arriba, abajo, izquierda, derecha, boton 1, boton 2, boton 3. */
static const uint8_t KEYSTATE_MODERN[KEYSTATE_MAP_COUNT] = {
    0x57, /* W */
    0x53, /* S */
    0x41, /* A */
    0x44, /* D */
    0x4A, /* J */
    0x4B, /* K */
    0x4C, /* L */
};

/* Asignacion de fabrica de TH17.5: flechas + Z/X/C. */
static const uint8_t KEYSTATE_FACTORY[KEYSTATE_MAP_COUNT] = {
    0x26, 0x28, 0x25, 0x27, 0x5A, 0x58, 0x43,
};

/* Offset de las teclas del teclado en system.dat de TH17.5 (u32 LE):
 * arriba, abajo, izquierda, derecha, Z, X, C, pausa. Antes estan los botones
 * del mando (0x100+). */
#define TH175_KEYBOARD_OFFSET 48u

typedef short (*keystate_fn)(int vk);

/*
 * Lee los VK asignados desde un system.dat de TH17.5. Si el archivo es corto
 * o un valor no es un VK valido (1..0xFE), usa la asignacion de fabrica para
 * esa accion. `out` recibe KEYSTATE_MAP_COUNT destinos.
 */
static inline void keystate_targets_from_system_dat(const uint8_t *data, size_t len,
                                                    uint8_t out[KEYSTATE_MAP_COUNT])
{
    size_t i;
    for (i = 0; i < KEYSTATE_MAP_COUNT; ++i) {
        size_t off = TH175_KEYBOARD_OFFSET + i * 4u;
        uint32_t v = 0;
        if (data != NULL && off + 4u <= len) {
            v = (uint32_t)data[off] | ((uint32_t)data[off + 1] << 8) |
                ((uint32_t)data[off + 2] << 16) | ((uint32_t)data[off + 3] << 24);
        }
        out[i] = (v >= 1u && v <= 0xFEu) ? (uint8_t)v : KEYSTATE_FACTORY[i];
    }
}

/*
 * Estado de `vk` para el juego: el real OR el de cada tecla moderna cuyo
 * destino es `vk`. Una tecla moderna que el propio juego ya tiene asignada
 * (el jugador la eligio dentro del juego) no se toca.
 */
static inline short keystate_query(int vk, const uint8_t targets[KEYSTATE_MAP_COUNT],
                                   keystate_fn real)
{
    unsigned short result = (unsigned short)real(vk);
    size_t i;
    for (i = 0; i < KEYSTATE_MAP_COUNT; ++i) {
        if (targets[i] == (uint8_t)vk && KEYSTATE_MODERN[i] != (uint8_t)vk) {
            result |= (unsigned short)real(KEYSTATE_MODERN[i]);
        }
    }
    return (short)result;
}

/*
 * Version para GetKeyboardState: el byte de cada tecla asignada recibe el bit
 * de pulsada (0x80) de su tecla moderna.
 */
static inline void keystate_merge_keyboard(uint8_t keys[256],
                                           const uint8_t targets[KEYSTATE_MAP_COUNT])
{
    size_t i;
    for (i = 0; i < KEYSTATE_MAP_COUNT; ++i) {
        if (targets[i] != KEYSTATE_MODERN[i] && (keys[KEYSTATE_MODERN[i]] & 0x80u)) {
            keys[targets[i]] |= 0x80u;
        }
    }
}

#endif
