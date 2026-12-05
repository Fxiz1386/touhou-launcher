# Esquema de controles modernos y convivencia con los nativos

Documento de investigación y diseño. No describe código implementado: fija el contrato
que deberá cumplir el launcher para las 33 entregas.

## 1. Objetivo y principios

El launcher debe ofrecer un esquema moderno cómodo en teclado:

- **WASD** para movimiento.
- **J / K / L** para disparo, bomba y acción especial (según el juego).
- **U / I / O** para acciones extra (cámara, ítem, magia, trance, botones adicionales).
- **Shift** para foco (slow/focus), cuando el juego lo tenga.

Ese esquema debe **convivir** con el esquema nativo de cada entrega (flechas + `Z` / `X` /
`C` y los botones propios del motor). Ambos deben estar activos a la vez siempre que el
motor lo permita. Principios:

1. **No romper lo certificado.** Los 9 juegos certificados y los 20 que hoy funcionan
   deben seguir arrancando y jugándose igual.
2. **El mapa del usuario nunca se pisa.** Si el jugador editó `TouhouKeymap.ini`,
   `config.ini`, un perfil `.pf` / `.dat` / `.prf` o `system.dat`, el launcher no lo
   reescribe salvo que sea exactamente el default que él mismo generó.
3. **Idempotencia.** Aplicar el parche dos veces debe dejar el archivo byte a byte igual
   que aplicarlo una vez.
4. **Un solo lugar de decisión.** La lógica hoy dispersa (INI de thcrap, tres formatos
   DIK, seed binario, cfg de RetroArch) debe quedar descrita por una tabla Rust por juego,
   aunque cada motor siga leyendo su formato nativo.
5. **La falta de soporte se declara, no se inventa.** Si un motor no permite coexistencia
   o no se conoce su archivo de binding, se marca `parcial` / `faltante` y se resuelve en
   QA, no con una suposición.

## 2. Tabla por juego (33 filas)

Criterio de estado:

- **OK**: el esquema moderno funciona con el código actual y el nativo sigue disponible
  (o el juego no tiene equivalente nativo que perder).
- **Parcial**: funciona a medias, o funciona pero pierde el esquema viejo, o tiene una
  colisión / ambigüedad pendiente.
- **Faltante**: hoy no existe un parche efectivo para ese juego.

| id | runner/género | acciones reales de gameplay | dónde vive el binding (archivo+formato) | estado | evidencia (archivo:línea o hexdump resumido) | propuesta moderna |
|---|---|---|---|---|---|---|
| th01 | PC-98 / RetroArch + np2kai | movimiento, disparo, bomba | cfg generado por el launcher (`retroarch-pc98.cfg`) + core np2kai; no hay binding por juego en `staging/` | parcial | `pc98.rs:79-86` (`input_player1_up=w`…`r=l`), `pc98.rs:90` (`input_player1_l = "nul"`), `pc98.rs:136` (`Keypad 3button`), `tools/np2kai-dual-input.patch:52-75` (teclado+joypad por OR) | WASD + J/K/L actual; foco Shift a confirmar |
| th02 | PC-98 / RetroArch + np2kai | movimiento, disparo, bomba, foco | cfg generado por el launcher + np2kai; `staging/th02/*.hdi` | parcial | ídem th01; `staging/th02/th02.cfg` y `th02e.hdi` presentes | WASD + J/K/L + Shift foco |
| th03 | PC-98 / RetroArch + np2kai | movimiento, disparo, bomba, foco | cfg generado por el launcher + np2kai; `staging/th03/*.hdi` | parcial | ídem th01; `staging/th03/th03.cfg` y `th03e.hdi` presentes | WASD + J/K/L + Shift foco |
| th04 | PC-98 / RetroArch + np2kai | movimiento, disparo, bomba, foco | cfg generado por el launcher + np2kai; `staging/th04/*.hdi` | parcial | ídem th01; `staging/th04/th04.cfg` y `th04e.hdi` presentes | WASD + J/K/L + Shift foco |
| th05 | PC-98 / RetroArch + np2kai | movimiento, disparo, bomba, foco | cfg generado por el launcher + np2kai; `staging/th05/*.hdi` | parcial | ídem th01; `staging/th05/th05.cfg` y `th05e.hdi` presentes | WASD + J/K/L + Shift foco |
| th06 | danmaku mainline / THCrap | movimiento, disparo, bomba, foco | `TouhouKeymap.ini` (VK, plugin thcrap) + `東方紅魔郷.cfg` nativo | OK | `staging/th06/TouhouKeymap.ini` (149 B), `installer.rs:861-899`; `staging/th06/thcrap/bin` presente | actual: WASD, J/K, Shift+L foco; flechas + Z/X siguen activos |
| th07 | danmaku mainline / THCrap | movimiento, disparo, bomba, foco | `TouhouKeymap.ini` + `th07.cfg` + `vpatch.ini` | OK | `staging/th07/TouhouKeymap.ini`; `installer.rs:861-899` | actual |
| th075 | lucha Tasofro / Wine | movimiento, disparo, bomba, pausa/menú | `config.ini` binario DIK (10 `u32` por bloque) | faltante | `od` real: 90 B (dos bloques de 40 B + 10 B de opciones); parche exige 40 B (`installer.rs:599`, guard en `614-624`) → no-op; `staging/th075/TouhouKeymap.ini` es ignorado y el DLL no lista `th075` | WASD + J/K/L; el slot [7] figura como pausa en el layout de 40 B y debe validarse contra el archivo real de 90 B; Pause menú; identificar bloque P1/P2; layout decidido 2026-12-04 (J/K/L+U/I/O, WASD+Shift) |
| th08 | danmaku mainline / THCrap | movimiento, disparo, bomba, foco | `TouhouKeymap.ini` + `th08.cfg` + `vpatch.ini` | OK | `staging/th08/TouhouKeymap.ini`; `installer.rs:861-899` | actual |
| th09 | versus danmaku / vpatch, sin thcrap | movimiento, disparo, carga, foco | `TouhouKeymap.ini` (pero no hay `thcrap/bin` en staging) | parcial | `staging/th09/TouhouKeymap.ini` con `Charge = 67, 85`; `staging/th09` sin `thcrap/`; `docs/QA_MATRIX.md:30` afirma `U` validada (mecanismo a confirmar) | WASD + J disparo, K bomba, U carga, Shift foco; confirmar cómo se inyecta el keymap |
| th095 | foto / THCrap | movimiento, foto, foco | `TouhouKeymap.ini` (`Photo`) + `th095.cfg` | OK | `installer.rs:875` (`Photo = 90, 74`); `staging/th095/TouhouKeymap.ini` (136 B) | actual: WASD, J foto, Shift+L foco |
| th10 | danmaku mainline / THCrap | movimiento, disparo, bomba, foco | `TouhouKeymap.ini` + `th10.cfg` + `vpatch.ini` | OK | `staging/th10/TouhouKeymap.ini`; `installer.rs:861-899` | actual |
| th105 | lucha Tasofro / Wine | movimiento, disparo, bomba, charge, foco | `profile/Profile1P.dat` (12 `i32` DIK) + keymap ignorado | parcial | `od`: `255,200,208,203,205,44,45,46,30,31,32,16` (legacy); keymap actual sin `Charge`; `installer.rs:808-838`, `892`, `899` | WASD; `J/K/L` = shot/bomb/charge; `U/I/O` extras; **`L` = Charge (`67,76`) y foco solo en `Shift` (`16`, sin `76`)**; layout decidido 2026-12-04 |
| th11 | danmaku mainline / THCrap | movimiento, disparo, bomba, foco | `TouhouKeymap.ini` + `th11.cfg` | OK | `staging/th11/TouhouKeymap.ini`; `installer.rs:861-899` | actual |
| th12 | danmaku mainline / THCrap | movimiento, disparo, bomba, foco | `TouhouKeymap.ini` + `th12.cfg` | OK | `staging/th12/TouhouKeymap.ini`; `installer.rs:861-899` | actual |
| th123 | lucha Tasofro / Wine | movimiento, disparo, bomba, especial, 3 extras, foco | `profile/profile1p.pf` (12 `i32` DIK) | parcial | `od`: `255,17,31,30,32,36,37,38,22,23,24,42` = W/S/A/D + J/K/L + U/I/O + Shift; `installer.rs:674-686`, `808-820` | actual moderno; añadir coexistencia con flechas + Z/X/C; layout decidido 2026-12-04 (J/K/L+U/I/O, WASD+Shift) |
| th125 | foto / THCrap | movimiento, disparo/foto, foco | `TouhouKeymap.ini` (`Shot`/`Bomb`) | OK | `staging/th125/TouhouKeymap.ini`; `installer.rs:861-899` | actual |
| th128 | danmaku spinoff / THCrap | movimiento, disparo, congelar, foco | `TouhouKeymap.ini` (`Bomb` para congelar) | OK | `staging/th128/TouhouKeymap.ini`; `installer.rs:861-899` | actual |
| th13 | danmaku mainline / THCrap | movimiento, disparo, bomba, trance, foco | `TouhouKeymap.ini` + `Trance` | OK | `installer.rs:901-903` (`Trance = 67, 85`); `staging/th13/TouhouKeymap.ini` (165 B) | actual: U trance, Shift+L foco |
| th135 | lucha Tasofro / Wine | movimiento, 5 botones (b0–b4), sin foco dedicado | `system.dat` (zlib, `key@`) + `profile/Profile1.prf` (zlib, `key_assign@`) | parcial | `system.dat` moderno (`b0=J,b1=K,b2=L,b3=U,b4=I`); `Profile1.prf::key_assign@` legacy (`C8,D0,CB,CD,2C,2D,2E,1E,1F,20`); `installer.rs:808-838` | J/K/L/U/I en `system.dat`; decidir si también se parchea `.prf` o cuál gana; layout decidido 2026-12-04 (J/K/L+U/I/O, WASD+Shift) |
| th14 | danmaku mainline / THCrap | movimiento, disparo, bomba, foco | `TouhouKeymap.ini` + `th14.cfg` | OK | `staging/th14/TouhouKeymap.ini`; `installer.rs:861-899` | actual |
| th143 | spinoff ítems / THCrap | movimiento, disparo, ítem, foco | `TouhouKeymap.ini` (`Item`) | OK | `installer.rs:881` (`Item = 88, 75`); `staging/th143/TouhouKeymap.ini` | actual: K ítem |
| th145 | lucha Tasofro / Wine + THCrap | movimiento, 5 botones (b0–b4), sin foco dedicado | `profile/Default.prf` (zlib, `key_assign@`) | faltante | `system.dat` sin `key@`; `Default.prf` legacy (`0:C8,1:D0,2:CB,3:CD,4:2C,5:2D,6:2E,7:1E,8:1F,9:20`); `apply_tasofro_keyboard` cae en `_ => {}` (`installer.rs:808-838`) | `key_assign@` base cero, índices 0–9: `0=W,1=S,2=A,3=D,4=J,5=K,6=L,7=U,8=I,9=O`; Shift si el formato lo permite (a confirmar); 7–9 son A/S/D de fábrica y 10+ a confirmar; layout decidido 2026-12-04 (J/K/L+U/I/O, WASD+Shift) |
| th15 | danmaku mainline / THCrap | movimiento, disparo, bomba, foco | `TouhouKeymap.ini` + `th15.cfg` | OK | `staging/th15/TouhouKeymap.ini`; `installer.rs:861-899` | actual |
| th155 | lucha Tasofro / Wine | movimiento, 5 botones (b0–b4), sin foco dedicado | `system.dat` (zlib, `key@`) | parcial | `staging/th155/system.dat` moderno (`D/S/A/W/J/K/L/U/I`); sin `profile/`; `installer.rs:808-838` | actual + evaluar si el motor admite un botón de foco/dash; layout decidido 2026-12-04 (J/K/L+U/I/O, WASD+Shift) |
| th16 | danmaku mainline / THCrap | movimiento, disparo, bomba, foco | `TouhouKeymap.ini` + `th16.cfg` | OK | `staging/th16/TouhouKeymap.ini`; `installer.rs:861-899` | actual |
| th165 | foto / THCrap | movimiento, disparo, foto, foco | `TouhouKeymap.ini` (`Photo`) | OK | `installer.rs:878` (`Photo = 88, 75`); `staging/th165/TouhouKeymap.ini` | actual: K foto |
| th17 | danmaku mainline / THCrap | movimiento, disparo, bomba, foco | `TouhouKeymap.ini` + `th17.cfg` | OK | `staging/th17/TouhouKeymap.ini`; `installer.rs:861-899` | actual |
| th175 | acción/plataformas Tasofro | movimiento, graze (Z), ataque (X), agua (C), pausa (Esc) | desconocido: no hay `config.ini`, `system.dat`, `profile/` ni keymap en staging; `thcrap_tasofro` presente | faltante | `readme.txt:51-64`; `ls staging/th175` solo `game.exe`, `data.cga`, `data.cgb`, `thcrap/`; DLL sí lista `th175` | WASD + J graze, K ataque, L agua, Esc pausa; descubrir almacenamiento en QA; layout decidido 2026-12-04 (J/K/L+U/I/O, WASD+Shift) |
| th18 | danmaku mainline / THCrap | movimiento, disparo, bomba, foco | `TouhouKeymap.ini` + `th18.cfg` (136 B, preserva teclas nativas) | OK | `config.rs:703-760`; `staging/th18/TouhouKeymap.ini` | actual |
| th185 | spinoff cartas / THCrap | movimiento, disparo, magic circle, foco | `TouhouKeymap.ini` (`Magic Circle`) + `th185.cfg` (136 B) | OK | `installer.rs:883`; `staging/th185/TouhouKeymap.ini` (157 B) | actual: K magic circle |
| th19 | versus danmaku / THCrap | movimiento, disparo, charge, bomba, foco | `TouhouKeymap.ini` + `th19.cfg` (256 B, preserva teclas nativas) | OK | `installer.rs:887-889`; `staging/th19/TouhouKeymap.ini` (`Charge=88,75`, `Bomb=67,76`, `Focus=16`) | actual: J shot, K charge, L bomba C, Shift foco |
| th20 | danmaku mainline / THCrap | movimiento, disparo, bomba, foco | `TouhouKeymap.ini` + `th20.cfg` (176 B) | OK | `config.rs:932-990`; `staging/th20/TouhouKeymap.ini` | actual |

Conteo: **OK 20**, **parcial 10**, **faltante 3**.

**Nota de QA en vivo (2026-12-04):** la categoría de lucha (`th075`, `th105`, `th123`,
`th135`, `th145`, `th155`) se **restauró a fábrica**. Las propuestas modernas de esta
tabla quedan como objetivo del Bloque B, que ahora es un **requisito de capa de
traducción de entrada** y no un simple shim opcional. Ver “QA en vivo 2026-12-04” en la
Sección 6.

## 3. Brechas confirmadas

1. **th075: el parche no se aplica al archivo real.**
   - `staging/th075/config.ini` mide **90 bytes**, no 40.
   - `patch_th075_config_ini` exige `data.len() == TH075_CFG_SIZE` (40) y devuelve
     `Ok(false)` si no coincide (`installer.rs:599` y guard en `installer.rs:614-624`). El
     resultado es un **no-op silencioso**: el juego sigue con flechas + Z/X/C.
   - El `TouhouKeymap.ini` de th075 no sirve como plan B: no hay `thcrap/` en staging y
     `TouhouKeymap.dll` **no incluye** la cadena `th075`.

2. **th145: no hay parche nativo.**
   - `apply_tasofro_keyboard` solo contempla `th105|th123` y `th135|th155`; el resto cae
     en `_ => {}`, así que `th145` nunca se toca (`installer.rs:808-838`).
   - Su binding real está en `profile/Default.prf` → `key_assign@` (zlib), con valores
     legacy: `0:C8 (Up)`, `1:D0 (Down)`, `2:CB (Left)`, `3:CD (Right)`, `4:2C (Z)`,
     `5:2D (X)`, `6:2E (C)`, `7:1E (A)`, `8:1F (S)`, `9:20 (D)`.
   - `system.dat` de th145 no contiene `key@`.
   - Tiene `thcrap/`, pero la eficacia de `TouhouKeymap.ini` en un Tasofro que lee DIK
     está **a confirmar**; el comentario del código afirma que estos títulos no lo leen.

3. **th175: no hay archivo de binding ni parche.**
   - `staging/th175/` no tiene `config.ini`, `system.dat`, `profile/` ni
     `TouhouKeymap.ini`; solo `game.exe`, `data.cga`, `data.cgb`, `thcrap/`, textos y el
     exe de thpatch.
   - El `readme.txt` oficial (líneas 51–64) define: flechas para mover, `Z` graze,
     `X` ataque, `C` absorber/liberar agua, `Esc` pausa.
   - `TouhouKeymap.dll` sí lista `th175`, pero no hay INI que lo active.
   - Dónde persiste el juego sus bindings (¿`system.dat` al primer arranque?, ¿`profile`?,
     ¿registro/prefix?) es **a confirmar en QA**.

4. **th105: reparación incompleta y colisión en L.**
   - `staging/th105/TouhouKeymap.ini` **no contiene `Charge`** (solo `Shot`, `Bomb`,
     `Focus`).
   - `is_legacy_action_keymap` solo repara si encuentra `Charge = 67, 85` y
     `Focus = 16, 76`; este caso no lo cumple, así que **no se reescribe**.
   - El default nuevo escribe `Charge = 67, 76` y `Focus = 16, 76`: **`L` hace Charge y
     Focus a la vez** (`installer.rs:892` y `installer.rs:899`).
   - El perfil nativo `Profile1P.dat` sigue legacy (`255,200,208,203,205,44,45,46,30,31,32,16`).

5. **Lucha sin coexistencia real.**
   - `th105`, `th123`, `th135` y `th155` parchean la tabla nativa y **sobrescriben** las
     flechas + Z/X/C; el esquema viejo deja de funcionar. `th075` haría lo mismo si el
     parser de 90 B se implementara sin un plan de coexistencia.
   - `th135`/`th155` solo mapean `b0–b4`; no hay acción de foco dedicada.
   - `th135` tiene dos fuentes contradictorias: `system.dat::key@` moderno y
     `profile/Profile1.prf::key_assign@` legacy. **Cuál gana es a confirmar.**

6. **PC-98: foco en Shift sin verificar.**
   - `pc98.rs:79-86` mapea WASD y `J/K/L`, pero `input_player1_l = "nul"` está en
     `pc98.rs:90`; no hay un mapeo explícito de foco.
   - El parche `tools/np2kai-dual-input.patch` garantiza teclado + joypad por OR, pero el
     foco depende de `keys_poll` de np2kai, no del cfg del launcher. **A confirmar en QA.**

## 4. Arquitectura de coexistencia propuesta

### 4.1 Tabla única de decisiones

Crear `th12-launcher/src/controls.rs` con una tabla por juego:

```rust
pub struct GameControls {
    pub id: &'static str,
    pub genre: Genre,
    pub actions: &'static [ActionDef],
    pub binding: BindingKind,
    pub legacy_policy: LegacyPolicy,
}

pub struct ActionDef {
    pub native_name: &'static str,
    pub modern_primary: Key,
    pub modern_secondary: Option<Key>,
    pub native_default: Key,
}

pub enum BindingKind {
    ThcrapIni,          // TouhouKeymap.ini (VK)
    TasofroSystemDat,   // system.dat zlib + key@
    TasofroProfile,     // profile/*.pf, *.dat, *.prf
    Th075Config,        // config.ini DIK de 90 B
    Th145Profile,       // Default.prf + key_assign@
    Th175Unknown,       // a descubrir en QA
    Pc98RetroArch,      // retroarch-pc98.cfg + np2kai
}

pub enum LegacyPolicy {
    PreserveBoth,       // el motor admite ambas entradas
    ReplaceNative,      // solo una tabla; se documenta la pérdida
    ShimRequired,       // hace falta capa externa para conservar ambas
    Unknown,
}
```

La tabla no reemplaza los formatos nativos: solo decide **qué archivo se toca, con qué
acciones y con qué política**. Cada writer sigue siendo específico del motor.

### 4.2 Escritores por formato

- **`ThcrapIni`**: escribir el default solo si el contenido es exactamente el default
  generado por el launcher; si difiere, asumir mapa de usuario y no tocar. Reparar
  variantes legacy conocidas con una lista explícita, no con una heurística parcial.
- **`TasofroSystemDat`**: descomprimir, recorrer `key@`, reemplazar solo `right/down/
  left/up/b0..b4`, preservar `t0/t1/t2`, `b10` y cualquier mando; recomprimir con el mismo
  formato (longitud cruda + zlib).
- **`TasofroProfile`**: para th105/th123, 12 `i32` al inicio; para th135, decidir si se
  parchea `key_assign@` además de `system.dat`; para th145, pares `(índice, DIK)` dentro de
  `key_assign@`, tocando solo los índices **0–9**.
  - `key_assign@` es **base cero**: `0=Up, 1=Down, 2=Left, 3=Right, 4=Z, 5=X, 6=C, 7=A,
    8=S, 9=D`. El moderno propuesto es `0=W, 1=S, 2=A, 3=D, 4=J, 5=K, 6=L, 7=U, 8=I, 9=O`.
  - Shift/foco solo donde el formato lo permita; queda **a confirmar en QA**.
  - Los slots 7–9 hoy contienen A/S/D de fábrica. El significado del slot 10 en adelante
    (en th135 `Profile1.prf`: `10=1`, `11–14=-1`) queda **a confirmar en QA**.
- **`Th075Config`**: parser real de 90 B = dos bloques de 10 `u32` + 10 B de opciones.
  Identificar en QA cuál bloque es P1 y cuál P2; parchear solo P1 y dejar P2/opciones
  intactos.
- **`Pc98RetroArch`**: generar cfg con WASD/JKL y, si np2kai lo permite, un mapeo
  explícito de foco; no depender de que `keys_poll` lo haga por accidente.

### 4.3 Coexistencia en los juegos de lucha

Una sola tabla de scancodes no puede tener dos teclas por acción. Opciones:

1. **Shim externo evdev/xkb** que traduzca flechas + Z/X/C a los mismos scancodes que
   WASD + J/K/L antes de que el juego lea DirectInput. Conserva ambos esquemas, pero añade
   una dependencia de sistema y hay que excluir teclados virtuales.
2. **Interceptación tipo TouhouKeymap de `GetDeviceState`** (DINPUT8) para duplicar el
   estado: si se pulsa `J`, exponer también `Z`; si se pulsa `W`, exponer también `Up`.
   Es la opción más integrada, pero requiere un DLL propio o extender el existente y
   probarlo juego por juego.
3. **Documentar la pérdida del esquema viejo** en lucha y dejar solo el moderno. Es la
   opción más simple, pero **no cumple** el requisito de convivencia.

Recomendación: empezar por (3) solo como fallback temporal, y diseñar (1) o (2) para el
bloque de lucha. La opción (1) es la más rápida de validar; la (2) es la más limpia a
largo plazo.

### 4.4 Validación y GUI

- **Tests unitarios con fixtures por formato**: 90 B de th075, 12 `i32` de th105/th123,
  `system.dat` comprimido de th135/th155, `Default.prf` de th145, INI de thcrap con y sin
  mapa de usuario.
- **Tests de idempotencia**: dos pasadas → mismo hash.
- **Tests de preservación**: un mapa custom no cambia; `t0/t1/t2`, `b10` y mandos no
  cambian.
- **GUI (fase posterior)**: visor del mapa efectivo por juego, botón “restaurar moderno”
  que solo actúa sobre el default del launcher, y aviso si el usuario tiene un mapa
  personalizado.

## 5. Plan de implementación por bloques

### Bloque A — brechas críticas sin parche

- th075: parser de 90 B y parcheo del bloque P1.
- th145: writer de `key_assign@` en `Default.prf`, base cero: índices 0–3 = W/S/A/D y
  4–9 = J/K/L/U/I/O; Shift solo si el formato lo permite. Los slots 7–9 son A/S/D de
  fábrica y el slot 10+ queda a confirmar en QA.
- th175: descubrir el almacenamiento en QA y sembrar el binding.
- th105: reparar el keymap sin `Charge` y dejar `L` = Charge (`67, 76`) con foco solo en
  Shift (`16`, sin `76`); eliminar la colisión actual.
- **Alcance del Bloque A: solo teclado.** Gamepad y foco de PC-98 no entran en este bloque.
- **Remediación posterior al QA (2026-12-04):** el forward de lucha queda dormante y los
  perfiles que el launcher ya había escrito se auto-restauran a fábrica en el próximo
  lanzamiento. Ver “QA en vivo 2026-12-04” en la Sección 6.

Pruebas: unit tests con los fixtures reales de cada formato + QA humano lanzando cada
juego y comprobando WASD, J/K/L, U/I/O, Shift y que las flechas + Z/X/C sigan activas.
Criterio de salida: los 4 juegos dejan de ser `faltante`/`parcial` por estas causas.

### Bloque B — consolidación y robustez

- **REQUISITO (decisión 2026-12-04): capa de traducción de entrada que deje los juegos
  vírgenes.** No se vuelve a escribir el mapa moderno en los perfiles nativos de lucha;
  la capa traduce las teclas modernas a las teclas de fábrica antes de que el juego las
  lea. Modelos a seguir: el proxy `d3d8.dll` del launcher y el `retroarch-pc98.cfg` del
  PC-98.
- **Primer paso del Bloque B:** evaluar/instalar el toolchain `mingw-w64` para construir
  un proxy/shim de entrada. En este entorno `command -v x86_64-w64-mingw32-gcc
  i686-w64-mingw32-gcc` no encontró el toolchain.
- Introducir `controls.rs` y migrar los writers existentes sin cambiar su salida byte a
  byte.
- Unificar la detección de “mapa default vs mapa de usuario”.
- Decidir el ganador de th135 (`system.dat` vs `.prf`) y documentarlo.
- Completar los bytes de fábrica de th123 y th135 si QA consigue perfiles originales.

Pruebas: snapshot tests de los archivos generados, idempotencia, preservación de mapas
custom, y QA de los 7 juegos de lucha (th075, th105, th123, th135, th145, th155, th175).

### Bloque C — PC-98

- Verificar foco Shift en th02–th05 y, si falta, añadirlo al cfg o al core.
- Validar `Keypad 3button` y el OR teclado+joypad.
- Decidir si el gamepad entra en esta fase.

Pruebas: snapshot del `retroarch-pc98.cfg`, QA de th02–th05 con WASD/JKL/Shift y con
gamepad; confirmar que `Esc` sigue saliendo y que no se disparan hotkeys.

### Bloque D — GUI y QA final

- Visor/restaurador de mapa por juego.
- Matriz QA de 33 juegos con estado real (no solo “arranca”).
- Actualizar `docs/QA_MATRIX.md` y `CHANGELOG.md` al cerrar.

Pruebas: QA humano guiado por la matriz; el usuario final prueba un mapa custom y
confirma que el launcher no lo pisa.

## 6. Decisiones del usuario y pendientes de QA

### Decisiones (2026-12-04)

1. **DECIDIDO (2026-12-04) — Lucha (`th075/th105/th123/th135/th145/th155/th175`):**
   ataques en `J/K/L` (disparo/bomba/especial) + `U/I/O` (extras); movimiento/dash en
   `W/A/S/D` + `Shift`.
2. **DECIDIDO (2026-12-04) — Coexistencia en lucha:** se abandona el moderno puro. Los
   perfiles nativos se restauran a fábrica y el Bloque B pasa a ser un **requisito**:
   una capa de traducción de entrada que mantenga los juegos vírgenes y agregue las
   teclas modernas por fuera del perfil nativo.
3. **DECIDIDO (2026-12-04) — `L` en mainline (`th06`–`th20`):** se mantiene como foco
   alternativo (`Focus = 16, 76`).
4. **DECIDIDO (2026-12-04) — TH10.5 (`th105`):** `L` = Charge (`Charge = 67, 76`) y el foco
   queda **solo en Shift** (`Focus = 16`, sin `76`) — espejo del criterio ya aplicado a
   TH19, eliminando la colisión actual.
5. **DECIDIDO (2026-12-04) — Alcance de esta fase:** solo teclado; gamepad y foco de
   PC-98 quedan para bloques posteriores (Bloque C).

### QA en vivo 2026-12-04

- **th075 (IaMP):** el parche del Bloque A aplicó en el bloque correcto, pero con layout
  parcial: `J/K/L` sí ejecutaron los tres ataques (índices 5–7 confirmados), `W/S/D` no
  hicieron nada visible, `A` hizo saltar (índice 3 ≈ arriba/salto) y las flechas murieron
  porque el bloque 1 era el teclado real de P1. PCGamingWiki documenta que las teclas de
  IaMP están fijas de fábrica (flechas + `Z/X/C`; `V` = botón D según Touhou Wiki).
  `config.exe` es un ejecutable PE32 (i386). En la primera prueba aún no se había
  verificado su funcionamiento en Wine; la segunda parte documenta el formato real y el
  QA cerrado con `config_e.exe`.
- **th145 (ULiL):** el gameplay sí leyó el perfil parcheado (`WASD` + `J/K/L` funcionaron),
  pero menús y diálogos usan teclas **hardcodeadas** flechas/`Z/X/C`. Confirmado por los
  strings oficiales del juego (Touhou Patch Center):
  `Ｐａｄ１·ＫｅｙＺ決定 Ｐａｄ２·ＫｅｙＸキャンセル Ｐａｄ３·ＫｅｙＣプロファイル ↑↓←→選択`.
  Defaults oficiales: `Z` = golpe (melee), `X` = disparo (projectile), `C` = especial,
  `A` = carta (spellcard), `S` = dash/vuelo, `Esc` = pausa, flechas = movimiento.
- **DECISIÓN DEL USUARIO:** restaurar toda la categoría de lucha a su configuración de
  fábrica hasta que exista la capa de coexistencia real.
- **Bloque B = REQUISITO:** capa de traducción de entrada que deja los juegos vírgenes
  (modelo: proxy `d3d8.dll` y `retroarch-pc98.cfg`). Primer paso: evaluar/instalar
  `mingw-w64`; en esta máquina no está disponible.

### QA en vivo 2026-12-04 (segunda parte)

- **th075 — formato descifrado y QA CERRADO.** El usuario ejecutó el configurador
  oficial (`wine config_e.exe`), asignó teclas y confirmó en juego que
  **flechas + `Z/X/C/V` funcionan**. Su `config.ini` regenerado (90 B, SHA-256
  `21ec5777d273df966cfbc894656d980937529857bb92ac22844abea233e57ff7`) define el layout
  definitivo:
  - Por jugador, bloque de 10 `u32` LE:
    `[0]=0xFF (marca) · [1]=LEFT · [2]=RIGHT · [3]=UP · [4]=DOWN · [5]=A · [6]=B · [7]=C · [8]=D · [9]=Pause`.
  - Dos bloques (1P y 2P) + 10 bytes de opciones (dificultad/pantalla/volúmenes).
  - Ejemplo funcional verificado, bloques 1 y 2 idénticos:
    `0xFF, 0xCB(←), 0xCD(→), 0xC8(↑), 0xD0(↓), 0x2C(Z), 0x2D(X), 0x2E(C), 0x2F(V), 0x01(Esc)`;
    cola: `01 00 01 00 00 00 01 00 64 64`.
  - El `config.ini` del repack (SHA-256 `b9d92897…`, idéntico al ZIP original) era un
    remapeo **injugable**: con este layout decodifica
    Left=`G`, Right=`J`, Up=`Y`, Down=`N`, A=`M`, B=`W`, C=`O`, D=`D`, Pause=`F11`
    (`0x57 = F11`; `F12` es `0x58` y aparece en P2).
  - **Remedio documentado:** ejecutar una vez el `config_e.exe` del propio juego y asignar
    las teclas; escribe un `config.ini` válido. El launcher ya no toca ese archivo.
- **th175 / THCrap — el “congelado” anterior era falso.** El updater de arranque se
  mostraba en cada inicio pese a `background_updates: false` (“Updates are enabled.
  Initializing update UI… Looking for thcrap updates…”). En la primera corrida actualizó
  el motor (2024-02-29 → 2026-10-21, 74 archivos de `bin/` reemplazados) y descargó 191
  archivos de parches.
  - **Congelado real:** neutralizar `thcrap_update.dll` (y `thcrap_update_64.dll`) según el
    README del pack (“stay offline forever”); implementado como rename a `.off`,
    reversible y re-enforzado en cada lanzamiento.
  - El `games.js` correcto del pack apunta a `../game.exe`; el writer genérico anterior
    apuntaba a `../th175.exe` (inexistente) y ahora es exe-aware.
  - El log del pack dice literalmente `TouhouKeymap.dll: not used for this game`, por lo
    que el launcher dejó de escribir `TouhouKeymap.ini`/`keymap.js` genéricos para th175.
  - **Almacenamiento probable:** `system.dat`/`save.dat` creados vacíos al arrancar;
    **a confirmar** cuando el juego no crashee.
  - **Crash `C0000005`:** documentado como pendiente de investigación tras el congelado.

### Pendientes de QA (sin responder)

- **th135:** ¿manda `system.dat::key@` o `profile::key_assign@`?
- **th175:** ¿dónde guarda los controles? ¿`system.dat`, `profile` o el prefix de Wine?
- **th09:** ¿cómo se inyecta el keymap sin `thcrap/bin`?
- **th145:** ¿tiene efecto `TouhouKeymap.ini` en este Tasofro?
- **PC-98:** ¿el foco en Shift depende de `keys_poll` de np2kai?

### Afirmaciones marcadas “a confirmar”

- **th09**: el mecanismo por el que `U` (Carga) funciona sin `thcrap/bin` ni parche nativo
  no está identificado; `docs/QA_MATRIX.md:30` lo da por validado.
- **th135**: no se sabe si el motor prioriza `system.dat::key@` o
  `profile/Profile1.prf::key_assign@`.
- **th145**: no se sabe si `TouhouKeymap.ini` tiene efecto en este Tasofro; el parche
  nativo de `key_assign@` es la vía segura.
- **PC-98**: el foco en Shift depende de `keys_poll` de np2kai y no está verificado.
- **th175**: se desconoce el archivo/canal donde persiste el binding.
