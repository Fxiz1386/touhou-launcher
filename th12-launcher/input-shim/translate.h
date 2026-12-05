#ifndef TOUHOU_TRANSLATE_H
#define TOUHOU_TRANSLATE_H

#include <stddef.h>
#include <stdint.h>

/*
 * Par de traducción: una tecla "moderna" (origen) y la tecla de fábrica
 * (destino) que debe activarse cuando la moderna está pulsada.
 *
 * target == 0 desactiva la tecla moderna: se limpia y no genera nada.
 */
typedef struct {
    uint8_t modern;
    uint8_t target;
} TouhouKeyPair;

/*
 * Traduce el estado del teclado de DirectInput (256 bytes, un byte por DIK)
 * usando el mapa por defecto (W/A/S/D -> flechas, J/K/L -> Z/X/C,
 * U/I/O -> A/S/D).
 *
 * 'in'  : snapshot DirectInput original de 256 bytes, indexado por DIK.
 * 'out' : snapshot DirectInput traducido de 256 bytes, indexado por DIK.
 *
 * Ambos buffers miden exactamente 256 bytes y se indexan por el código DIK
 * (DirectInput Keyboard), no por scancode del sistema operativo.
 */
void touhou_translate_keyboard(const uint8_t in[256], uint8_t out[256]);

/*
 * Igual que touhou_translate_keyboard, pero con un mapa arbitrario de pares.
 *
 * Reglas:
 *   - alias-safe: 'in' y 'out' pueden ser el mismo buffer.
 *   - solo cuenta el bit 0x80 (DirectInput "pressed") de cada tecla moderna.
 *   - primero limpia TODAS las teclas 'modern' de los pares.
 *   - después pone out[target] = 0x80 solo si target != 0 y la modern está
 *     pulsada. target == 0 limpia la moderna y no genera nada.
 *   - flechas, Z/X/C y cualquier tecla no moderna se conservan.
 */
void touhou_translate_keyboard_custom(const uint8_t in[256], uint8_t out[256],
                                      const TouhouKeyPair *pairs, size_t count);

#endif /* TOUHOU_TRANSLATE_H */
