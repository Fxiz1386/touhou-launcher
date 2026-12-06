/*
 * Pruebas en el host de keystate_map.h (TH17.5, GetAsyncKeyState).
 *   cc -Wall -Wextra -Werror test_keystate.c -o test_keystate && ./test_keystate
 */
#include <stdio.h>
#include <string.h>

#include "keystate_map.h"

static unsigned char g_down[256];

static short fake_state(int vk)
{
    return (vk >= 0 && vk < 256 && g_down[vk]) ? (short)0x8001 : 0;
}

static int failures = 0;

#define CHECK(cond, msg)                                     \
    do {                                                     \
        if (!(cond)) {                                       \
            printf("FAIL: %s\n", msg);                       \
            ++failures;                                      \
        }                                                    \
    } while (0)

static void put_u32(uint8_t *data, size_t off, uint32_t v)
{
    data[off] = (uint8_t)v;
    data[off + 1] = (uint8_t)(v >> 8);
    data[off + 2] = (uint8_t)(v >> 16);
    data[off + 3] = (uint8_t)(v >> 24);
}

int main(void)
{
    uint8_t targets[KEYSTATE_MAP_COUNT];
    uint8_t data[208];
    size_t i;

    /* system.dat real de TH17.5 (fabrica): flechas, Z, X, C, Esc. */
    memset(data, 0, sizeof(data));
    {
        const uint32_t kb[8] = {0x26, 0x28, 0x25, 0x27, 0x5A, 0x58, 0x43, 0x1B};
        for (i = 0; i < 8; ++i) {
            put_u32(data, TH175_KEYBOARD_OFFSET + i * 4, kb[i]);
        }
    }
    keystate_targets_from_system_dat(data, sizeof(data), targets);
    CHECK(memcmp(targets, KEYSTATE_FACTORY, KEYSTATE_MAP_COUNT) == 0, "lee la asignacion de fabrica");

    /* W pulsada: el juego ve Arriba; las flechas siguen funcionando. */
    memset(g_down, 0, sizeof(g_down));
    g_down[0x57] = 1;
    CHECK(keystate_query(0x26, targets, fake_state) < 0, "W cuenta como Arriba");
    CHECK(keystate_query(0x28, targets, fake_state) == 0, "W no cuenta como Abajo");
    memset(g_down, 0, sizeof(g_down));
    g_down[0x26] = 1;
    CHECK(keystate_query(0x26, targets, fake_state) < 0, "la flecha Arriba sigue funcionando");

    /* J/K/L -> Z/X/C. */
    memset(g_down, 0, sizeof(g_down));
    g_down[0x4B] = 1;
    CHECK(keystate_query(0x58, targets, fake_state) < 0, "K cuenta como X");
    CHECK(keystate_query(0x5A, targets, fake_state) == 0, "K no cuenta como Z");

    /* El jugador reasigno el ataque a V (0x56) dentro del juego: K sigue al ataque. */
    put_u32(data, TH175_KEYBOARD_OFFSET + 5 * 4, 0x56);
    keystate_targets_from_system_dat(data, sizeof(data), targets);
    CHECK(targets[5] == 0x56, "respeta la reasignacion del jugador");
    CHECK(keystate_query(0x56, targets, fake_state) < 0, "K cuenta como la tecla reasignada");

    /* Si el jugador asigno una tecla moderna (W) a Arriba, no se duplica. */
    put_u32(data, TH175_KEYBOARD_OFFSET, 0x57);
    keystate_targets_from_system_dat(data, sizeof(data), targets);
    memset(g_down, 0, sizeof(g_down));
    g_down[0x57] = 1;
    CHECK(keystate_query(0x57, targets, fake_state) < 0, "W asignada en el juego sigue funcionando");

    /* Archivo vacio (paquete limpio) o valores invalidos: fabrica. */
    keystate_targets_from_system_dat(NULL, 0, targets);
    CHECK(memcmp(targets, KEYSTATE_FACTORY, KEYSTATE_MAP_COUNT) == 0, "sin system.dat usa fabrica");
    memset(data, 0, sizeof(data));
    put_u32(data, TH175_KEYBOARD_OFFSET, 0x103);
    keystate_targets_from_system_dat(data, sizeof(data), targets);
    CHECK(targets[0] == 0x26, "un valor fuera de rango cae a fabrica");

    /* GetKeyboardState: K pulsada marca X. */
    {
        uint8_t keys[256];
        memcpy(targets, KEYSTATE_FACTORY, KEYSTATE_MAP_COUNT);
        memset(keys, 0, sizeof(keys));
        keys[0x4B] = 0x80;
        keystate_merge_keyboard(keys, targets);
        CHECK(keys[0x58] & 0x80, "GetKeyboardState: K marca X");
        CHECK(!(keys[0x5A] & 0x80), "GetKeyboardState: K no marca Z");
    }

    if (failures == 0) {
        printf("OK\n");
        return 0;
    }
    return 1;
}
