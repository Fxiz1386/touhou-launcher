#include "translate.h"

/*
 * Códigos DIK (DirectInput Keyboard) usados en la traducción por defecto.
 *
 * Teclas "modernas" (movimiento / botones):
 *   W = 0x11, A = 0x1E, S = 0x1F, D = 0x20,
 *   J = 0x24, K = 0x25, L = 0x26,
 *   U = 0x16, I = 0x17, O = 0x18
 *
 * Teclas de fábrica (destino):
 *   UP = 0xC8, DOWN = 0xD0, LEFT = 0xCB, RIGHT = 0xCD,
 *   Z = 0x2C, X = 0x2D, C = 0x2E
 */

/*
 * DirectInput define "pressed" como el bit alto del byte (0x80). El valor
 * antiguo 0xFF también funciona en la práctica, pero 0x80 es la convención
 * documentada y la que usan los juegos para probar el bit.
 */
#define DIK_PRESSED 0x80u

/*
 * Mapa por defecto que usa touhou_translate_keyboard. Es exactamente el que
 * tenía el shim antes de existir el mapa configurable por INI.
 */
static const TouhouKeyPair k_default_map[] = {
    { 0x11, 0xC8 }, /* W -> UP    */
    { 0x1E, 0xCB }, /* A -> LEFT  */
    { 0x1F, 0xD0 }, /* S -> DOWN  */
    { 0x20, 0xCD }, /* D -> RIGHT */
    { 0x24, 0x2C }, /* J -> Z     */
    { 0x25, 0x2D }, /* K -> X     */
    { 0x26, 0x2E }, /* L -> C     */
    { 0x16, 0x1E }, /* U -> A     */
    { 0x17, 0x1F }, /* I -> S     */
    { 0x18, 0x20 }  /* O -> D     */
};

void touhou_translate_keyboard_custom(const uint8_t in[256], uint8_t out[256],
                                      const TouhouKeyPair *pairs, size_t count)
{
    uint8_t src[256];
    size_t i;

    /* 0) Copia local: si 'in' y 'out' apuntan al mismo buffer, la limpieza y
     *    escritura posteriores no deben alterar lo que aún falta por leer. */
    for (i = 0; i < 256u; ++i) {
        src[i] = in[i];
    }

    /* 1) Copia 1:1 del snapshot de entrada. */
    for (i = 0; i < 256u; ++i) {
        out[i] = src[i];
    }

    if (pairs == NULL || count == 0) {
        return;
    }

    /* 2) Limpia TODAS las teclas modernas de los pares para que no disparen
     *    acciones de fábrica (p. ej. la 'A' física no debe disparar 'A').
     *    Se hace antes de escribir los destinos, de modo que un target que
     *    coincida con otra tecla moderna no se pierda. */
    for (i = 0; i < count; ++i) {
        out[pairs[i].modern] = 0;
    }

    /* 3) Cada tecla moderna pulsada activa su destino; target == 0 no genera
     *    nada (sirve para desactivar extras). Solo cuenta el bit alto. */
    for (i = 0; i < count; ++i) {
        if (pairs[i].target != 0 &&
            (src[pairs[i].modern] & DIK_PRESSED) != 0) {
            out[pairs[i].target] = DIK_PRESSED;
        }
    }

    /* Las flechas, Z, X, C y cualquier tecla no moderna se conservan tal cual
     * venían en 'in'. */
}

void touhou_translate_keyboard(const uint8_t in[256], uint8_t out[256])
{
    touhou_translate_keyboard_custom(in, out, k_default_map,
                                     sizeof(k_default_map) /
                                         sizeof(k_default_map[0]));
}
