#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "translate.h"

#define DIK_SPACE 0x39
#define DIK_W     0x11
#define DIK_A     0x1E
#define DIK_S     0x1F
#define DIK_D     0x20
#define DIK_J     0x24
#define DIK_K     0x25
#define DIK_L     0x26
#define DIK_U     0x16
#define DIK_I     0x17
#define DIK_O     0x18

#define DIK_UP    0xC8
#define DIK_DOWN  0xD0
#define DIK_LEFT  0xCB
#define DIK_RIGHT 0xCD
#define DIK_Z     0x2C
#define DIK_X     0x2D
#define DIK_C     0x2E

#define DIK_PRESSED 0x80u

static void check(int cond, const char *expr, const char *file, int line)
{
    if (!cond) {
        fprintf(stderr, "FAIL: %s (%s:%d)\n", expr, file, line);
        exit(1);
    }
}

#define CHECK(cond) check((cond), #cond, __FILE__, __LINE__)

static void clear(uint8_t buf[256])
{
    memset(buf, 0, 256);
}

int main(void)
{
    uint8_t in[256];
    uint8_t out[256];

    /* 1) Todo cero => todo cero. */
    clear(in);
    touhou_translate_keyboard(in, out);
    {
        int i, all_zero = 1;
        for (i = 0; i < 256; ++i) {
            if (out[i] != 0) all_zero = 0;
        }
        CHECK(all_zero);
    }

    /* 2) Tecla no mapeada se conserva. */
    clear(in);
    in[DIK_SPACE] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_SPACE] == DIK_PRESSED);

    /* 3) W => UP, W a cero. */
    clear(in);
    in[DIK_W] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_UP] == DIK_PRESSED);
    CHECK(out[DIK_W] == 0);

    /* 4) A => LEFT, A a cero y out[A] == 0. */
    clear(in);
    in[DIK_A] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_LEFT] == DIK_PRESSED);
    CHECK(out[DIK_A] == 0);

    /* 5) S => DOWN, S a cero. */
    clear(in);
    in[DIK_S] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_DOWN] == DIK_PRESSED);
    CHECK(out[DIK_S] == 0);

    /* 6) D => RIGHT, D a cero. */
    clear(in);
    in[DIK_D] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_RIGHT] == DIK_PRESSED);
    CHECK(out[DIK_D] == 0);

    /* 7) J => Z, K => X, L => C. */
    clear(in);
    in[DIK_J] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_Z] == DIK_PRESSED);
    CHECK(out[DIK_J] == 0);

    clear(in);
    in[DIK_K] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_X] == DIK_PRESSED);
    CHECK(out[DIK_K] == 0);

    clear(in);
    in[DIK_L] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_C] == DIK_PRESSED);
    CHECK(out[DIK_L] == 0);

    /* 8) U => A (acción), I => S, O => D. */
    clear(in);
    in[DIK_U] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_A] == DIK_PRESSED);
    CHECK(out[DIK_U] == 0);

    clear(in);
    in[DIK_I] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_S] == DIK_PRESSED);
    CHECK(out[DIK_I] == 0);

    clear(in);
    in[DIK_O] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_D] == DIK_PRESSED);
    CHECK(out[DIK_O] == 0);

    /* 9) Flecha física UP se conserva. */
    clear(in);
    in[DIK_UP] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_UP] == DIK_PRESSED);

    /* 10) Z, X y C nativas se conservan. */
    clear(in);
    in[DIK_Z] = DIK_PRESSED;
    in[DIK_X] = DIK_PRESSED;
    in[DIK_C] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_Z] == DIK_PRESSED);
    CHECK(out[DIK_X] == DIK_PRESSED);
    CHECK(out[DIK_C] == DIK_PRESSED);

    /* 11) Combinación W+J+A. */
    clear(in);
    in[DIK_W] = DIK_PRESSED;
    in[DIK_J] = DIK_PRESSED;
    in[DIK_A] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_UP] == DIK_PRESSED);
    CHECK(out[DIK_Z] == DIK_PRESSED);
    CHECK(out[DIK_LEFT] == DIK_PRESSED);
    CHECK(out[DIK_W] == 0);
    CHECK(out[DIK_J] == 0);
    CHECK(out[DIK_A] == 0);

    /* 12) in == out con W: debe aplicar UP y limpiar W. */
    clear(in);
    in[DIK_W] = DIK_PRESSED;
    touhou_translate_keyboard(in, in);
    CHECK(in[DIK_UP] == DIK_PRESSED);
    CHECK(in[DIK_W] == 0);

    /* 13) in == out con J: debe aplicar Z y limpiar J. */
    clear(in);
    in[DIK_J] = DIK_PRESSED;
    touhou_translate_keyboard(in, in);
    CHECK(in[DIK_Z] == DIK_PRESSED);
    CHECK(in[DIK_J] == 0);

    /* 14) Flechas nativas DOWN/LEFT/RIGHT se conservan. */
    clear(in);
    in[DIK_DOWN] = DIK_PRESSED;
    in[DIK_LEFT] = DIK_PRESSED;
    in[DIK_RIGHT] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_DOWN] == DIK_PRESSED);
    CHECK(out[DIK_LEFT] == DIK_PRESSED);
    CHECK(out[DIK_RIGHT] == DIK_PRESSED);

    /* 15) UP nativa + W simultáneos: UP queda presionada, W a cero. */
    clear(in);
    in[DIK_UP] = DIK_PRESSED;
    in[DIK_W] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_UP] == DIK_PRESSED);
    CHECK(out[DIK_W] == 0);

    /* 16) Z nativa + J simultáneos: Z presionada, J a cero. */
    clear(in);
    in[DIK_Z] = DIK_PRESSED;
    in[DIK_J] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_Z] == DIK_PRESSED);
    CHECK(out[DIK_J] == 0);

    /* 17) A + U: LEFT (movimiento) y A (acción) simultáneas. */
    clear(in);
    in[DIK_A] = DIK_PRESSED;
    in[DIK_U] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_LEFT] == DIK_PRESSED);
    CHECK(out[DIK_A] == DIK_PRESSED);
    CHECK(out[DIK_U] == 0);

    /* 18) S + I: DOWN y S (acción). */
    clear(in);
    in[DIK_S] = DIK_PRESSED;
    in[DIK_I] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_DOWN] == DIK_PRESSED);
    CHECK(out[DIK_S] == DIK_PRESSED);
    CHECK(out[DIK_I] == 0);

    /* 19) D + O: RIGHT y D (acción). */
    clear(in);
    in[DIK_D] = DIK_PRESSED;
    in[DIK_O] = DIK_PRESSED;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_RIGHT] == DIK_PRESSED);
    CHECK(out[DIK_D] == DIK_PRESSED);
    CHECK(out[DIK_O] == 0);

    /* 20) Valor 0x01 SIN bit alto: NO es pulsación y NO traduce. */
    clear(in);
    in[DIK_W] = 0x01;
    in[DIK_J] = 0x01;
    touhou_translate_keyboard(in, out);
    CHECK(out[DIK_UP] == 0);
    CHECK(out[DIK_Z] == 0);
    CHECK(out[DIK_W] == 0);
    CHECK(out[DIK_J] == 0);

    /* ------------------------------------------------------------------ */
    /* Mapa personalizado                                                  */
    /* ------------------------------------------------------------------ */

    {
        /* D -> 0x2F (V), O -> 0x00 (desactivada). */
        const TouhouKeyPair custom[] = {
            { DIK_D, 0x2F },
            { DIK_O, 0x00 }
        };
        const size_t custom_count = sizeof(custom) / sizeof(custom[0]);

        /* 21) D pulsada => V (0x2F) y D limpia. */
        clear(in);
        in[DIK_D] = DIK_PRESSED;
        touhou_translate_keyboard_custom(in, out, custom, custom_count);
        CHECK(out[0x2F] == DIK_PRESSED);
        CHECK(out[DIK_D] == 0);

        /* 22) O pulsada => solo se limpia O, no genera destino. */
        clear(in);
        in[DIK_O] = DIK_PRESSED;
        touhou_translate_keyboard_custom(in, out, custom, custom_count);
        CHECK(out[DIK_O] == 0);
        CHECK(out[0x2F] == 0);

        /* 23) O sin pulsar también se limpia (regla de limpieza total). */
        clear(in);
        in[DIK_O] = 0x00;
        touhou_translate_keyboard_custom(in, out, custom, custom_count);
        CHECK(out[DIK_O] == 0);

        /* 24) Tecla no moderna se conserva con mapa custom. */
        clear(in);
        in[DIK_SPACE] = DIK_PRESSED;
        touhou_translate_keyboard_custom(in, out, custom, custom_count);
        CHECK(out[DIK_SPACE] == DIK_PRESSED);

        /* 25) Alias in == out con mapa custom (D -> V, O desactivada). */
        clear(in);
        in[DIK_D] = DIK_PRESSED;
        in[DIK_O] = DIK_PRESSED;
        touhou_translate_keyboard_custom(in, in, custom, custom_count);
        CHECK(in[0x2F] == DIK_PRESSED);
        CHECK(in[DIK_D] == 0);
        CHECK(in[DIK_O] == 0);
    }

    puts("OK");
    return 0;
}
