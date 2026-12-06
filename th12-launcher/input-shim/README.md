# Traducción de teclado para los juegos de lucha (Bloque B)

Este componente permite jugar los juegos de Touhou de lucha con un teclado
moderno (WASD + JKL) sin perder los controles con los que el juego fue
diseñado originalmente.

## Qué traduce

Mantiene lo clásico y añade lo moderno:

| Tecla física que presionas | Lo que recibe el juego |
|----------------------------|------------------------|
| W                          | Flecha Arriba          |
| A                          | Flecha Izquierda       |
| S                          | Flecha Abajo           |
| D                          | Flecha Derecha         |
| J                          | Z (disparo)            |
| K                          | X (bomba)              |
| L                          | C (foco / especial)    |
| U                          | A (acción extra)       |
| I                          | S (acción extra)       |
| O                          | D (acción extra)       |

Las flechas reales (Arriba/Abajo/Izquierda/Derecha) y las teclas Z, X y C
nativas siguen funcionando exactamente igual que antes: si el juego ya las
recibe, aquí se respetan sin cambios.

## El conflicto asumido

En el teclado clásico de fábrica, las teclas físicas **A, S y D** también
hacen cosas. Como ahora esas tres teclas se reservan para el movimiento
moderno, ese uso clásico se pierde a propósito:

- Al presionar A/S/D **no** se dispara la acción de fábrica A/S/D.
- Para obtener esas acciones de fábrica usa **U (A), I (S) y O (D)**.

Es una decisión deliberada: se gana un control WASD cómodo y se conserva el
acceso a todas las acciones mediante U/I/O, flechas y Z/X/C.

## Mapa configurable por juego (INI)

El shim carga un INI opcional **junto al propio `dinput8.dll`** (mismo
directorio), llamado `touhou_input_shim.ini`:

```ini
[map]
W=0xC8
A=0xCB
S=0xD0
D=0xCD
J=0x2C
K=0x2D
L=0x2E
U=0x1E
I=0x1F
O=0x20
```

- Las claves son las teclas MODERNAS fijas (W/A/S/D/J/K/L/U/I/O).
- Los valores son las teclas de FÁBRICA a las que se traduce cada tecla moderna,
  como códigos DIK en hexadecimal con prefijo `0x` (también se aceptan sin
  prefijo por tolerancia). El mínimo es `0x00` y el máximo `0xFF`.
- `0x00` **desactiva** esa tecla moderna: se limpia del snapshot y no genera
  ninguna tecla de fábrica.
- Si una clave falta, se usa el valor por defecto (el mismo de la tabla de
  arriba).
- Si el archivo no existe o un valor es inválido, se usa el valor por defecto y
  el problema se anota en el log de diagnóstico (si está activado).

Ejemplo para **th075** (movimiento a la derecha con `D`, botón V de fábrica con
`U`, e I/O desactivadas). Recuerda: **la clave es la tecla MODERNA y el valor es
la tecla de FÁBRICA**:

```ini
[map]
D=0xCD
U=0x2F
I=0x00
O=0x00
```

Ejemplo para **th155** (se desactiva O):

```ini
[map]
O=0x00
```

**th175 no usa `dinput8`**, así que este shim no aplica a ese juego.

El INI se carga una sola vez, en el primer `DirectInput8Create`. Los cambios
requieren reiniciar el juego.

## Log de diagnóstico

El shim solo escribe si la variable de entorno `TOUHOU_SHIM_LOG` está definida
y no vacía:

- `TOUHOU_SHIM_LOG=1` → escribe en
  `<directorio del dinput8.dll>/touhou_input_shim.log`.
- `TOUHOU_SHIM_LOG=/ruta/al/archivo.log` → escribe en esa ruta.

El archivo se abre en modo **append**, en ASCII, y cada línea lleva un contador
de ticks (`GetTickCount`). Registra la versión del shim, la ruta del INI y si se
cargó, el número de pares y cada valor, el resultado de `DirectInput8Create`,
cada `CreateDevice` (GUID y si es teclado/registrado) y las primeras llamadas a
`GetDeviceState` (las 5 primeras y luego una cada 300) con `cbData` y si se
aplicó traducción.

Sin la variable, el shim no abre ni escribe ningún archivo y se comporta
exactamente como antes.

## Comando de prueba (en una PC normal, no en el juego)

Desde esta carpeta:

```sh
cd "th12-launcher/input-shim"
cc -std=c99 -Wall -Wextra -Werror translate.c test_translate.c -o test-translate
./test-translate
```

Si todo está bien, el programa imprime `OK`. Esta prueba es de host (Linux, la
misma máquina) y valida solo el núcleo de traducción, no la carga de la DLL.

## Proxy DirectInput8 real (32 bits)

`dinput8_proxy.c` es una `dinput8.dll` sustituta que se coloca junto al juego.
El ejecutable de th135 es PE32 i386 y solo importa `DirectInput8Create` de
`DINPUT8.dll`. El proxy:

1. Carga perezosamente la `dinput8.dll` real desde `System32`
   (`GetSystemDirectoryW() + \dinput8.dll`). No la carga en `DllMain`, para no
   chocar con el loader lock.
2. Exporta `DirectInput8Create` y delega en la función real. Si la DLL real no
   se puede cargar o no expone la función, devuelve `E_FAIL`.
3. Tras un `DirectInput8Create` correcto, parchea in-place la vtable del
   `IDirectInput8` devuelto para interceptar `CreateDevice` (slot 3).
4. Cuando el juego crea un dispositivo, consulta su tipo con `GetDeviceInfo`
   (slot 15). Registra el puntero de la instancia y su flag teclado/no-teclado
   en una tabla fija (32 entradas) antes de tocar nada. Solo si es teclado
   —`(dwDevType & 0xFF) == DI8DEVTYPE_KEYBOARD`, con `GUID_SysKeyboard` como
   respaldo— parchea en su vtable `Release` (slot 2) y `GetDeviceState`
   (slot 9).
5. `GetDeviceState` llama al original y decide por **instancia**, no por vtable:
   traduce solo si `This` está registrado como teclado y tuvo éxito con
   `cbData >= 256`. Así una vtable compartida entre teclado y ratón/joystick no
   contamina a los dispositivos que no son teclado.
6. `Release` llama al original; si el contador llega a 0, elimina la instancia
   de la tabla para no dejar punteros obsoletos. Si la tabla de instancias está
   llena, no se parchea (fail-closed).

`GetDeviceData` (modo bufferizado) ya no se intercepta: queda fuera de alcance
por ahora.

No hay un wrapper COM completo: se reemplazan slots de vtable con
`VirtualProtect` + `FlushInstructionCache`. Es más pequeño y suficiente para
th135. Los punteros originales se guardan en una tabla fija protegida por una
`CRITICAL_SECTION`, sin `malloc`.

El export `TouhouShimVersion` (devuelve `1`) existe para que la prueba confirme
que se cargó el proxy y no la `dinput8.dll` de Wine/Windows.

## Cómo se construye

Dependencia: `i686-w64-mingw32-gcc` (toolchain mingw-w64 de 32 bits).

```sh
# Fedora
sudo dnf install mingw32-gcc
# Debian/Ubuntu
sudo apt install gcc-mingw-w64-i686
```

Desde la raíz del repo:

```sh
bash th12-launcher/input-shim/build-dll.sh
```

El script:

- falla con un mensaje claro si no encuentra `i686-w64-mingw32-gcc`;
- compila `dinput8_proxy.c + translate.c + dinput8.def` con
  `-shared -O2 -Wall -Wextra -Werror`;
- escribe el asset final en `th12-launcher/assets/dinput8.dll`;
- deja una copia de prueba en `th12-launcher/input-shim/build/dinput8.dll`;
- compila `test_load.c` como `th12-launcher/input-shim/build/test_load.exe`;
- imprime `sha256sum` y el tamaño del DLL final.

No descarga nada.

## Cómo se prueba bajo Wine

Se usa un prefijo temporal para no tocar el `pfx/` del proyecto. La sobrecarga
`dinput8=n,b` hace que Wine prefiera la DLL nativa (nuestra) antes que la
builtin.

```sh
export WINEPREFIX=/tmp/opencode/shim-pfx
export WINEDLLOVERRIDES='dinput8=n,b'
export WINEDEBUG=-all

cd "th12-launcher/input-shim/build"
cp ../build/dinput8.dll . 2>/dev/null || true

# INI temporal para demostrar el parser (D -> V, O desactivada):
printf '[map]\nD=0x2F\nO=0x00\n' > touhou_input_shim.ini

# Log de diagnóstico junto al DLL:
TOUHOU_SHIM_LOG=1 wine test_load.exe
cat touhou_input_shim.log
```

El log debe contener, entre otras líneas:

```text
ini=...\touhou_input_shim.ini exists=1
pairs=10
D -> 0x2F
O -> 0x00
DirectInput8Create hr=0x00000000
CreateDevice guid=... keyboard=1 registered=1
GetDeviceState call=1 cbData=256 keyboard=1 translated=1 hr=0x00000000
```

La salida del programa termina en `OK`:

```text
TouhouShimVersion=1
DirectInput8Create: 0x00000000
CreateDevice: 0x00000000
SetDataFormat: 0x00000000
SetCooperativeLevel: 0x00000000 (informativo)
Acquire: 0x00000000 (informativo)
GetDeviceState: 0x00000000 (informativo)
OK
```

Los tres primeros pasos (`DirectInput8Create`, `CreateDevice`,
`SetDataFormat`) son obligatorios. `SetCooperativeLevel`, `Acquire` y
`GetDeviceState` se imprimen como informativos porque pueden depender del
entorno (foco, ventana, X11/Wayland, etc.).

## Limitaciones

- **`GetDeviceData` bufferizado queda fuera de alcance.** No se intercepta en
  absoluto: th135 usa `GetDeviceState`; el modo bufferizado necesitaría su
  propia traducción de `DIDEVICEOBJECTDATA` y QA específica.
- **El mapa por defecto es el de th135.** Otros juegos pueden usar otra
  disposición de acciones; para eso existe `touhou_input_shim.ini` (por
  ejemplo `D=0x2F` en th075 o `O=0x00` en th155), pero el resultado debe
  verificarse jugando.
- **Solo se traducen teclados.** `Hook_CreateDevice` identifica el dispositivo
  con `GetDeviceInfo` (respaldo: `GUID_SysKeyboard`) y registra el flag por
  instancia. `Hook_GetDeviceState` consulta ese flag por `This`, así que aunque
  la vtable se comparta, mandos, joysticks y ratones nunca se traducen. La
  traducción asume además un snapshot de teclado de 256 bytes.
- **La coexistencia real aún requiere QA en th135.** Las pruebas actuales
  cubren el núcleo en host y la carga/delegación de la DLL bajo Wine, pero no
  demuestran todavía que el juego completo reciba correctamente W/A/S/D + JKL
  en una partida real.

## Juegos que crean DirectInput por COM (TH10.5, TH12.3)

`th105.exe` y `th123.exe` no importan `DirectInput8Create`: crean DirectInput
con `CoCreateInstance` (ole32). Wine registra esa clase COM con ruta completa
(`C:\windows\system32\dinput8.dll`), así que el proxy de la carpeta del juego
nunca se cargaba.

- El proxy exporta `DllGetClassObject` (y `DllCanUnloadNow`, que siempre
  devuelve `S_FALSE`). Delega en la `dinput8` real y engancha
  `IClassFactory::CreateInstance` para parchear el `IDirectInput8` igual que
  en la ruta normal.
- Antes de lanzar TH10.5/TH12.3, el launcher apunta
  `HKLM\Software\Classes\CLSID\{25E609E4-B259-11CF-BFC7-444553540000}\InprocServer32`
  a `dinput8.dll` sin ruta, en las vistas de 64 y 32 bits. COM usa entonces
  el orden normal de búsqueda: el proxy si la carpeta del juego lo tiene y,
  si no, la DLL del sistema. Los juegos sin proxy no notan ningún cambio.
- Para deshacerlo: `wine reg add <clave> /ve /d "C:\windows\system32\dinput8.dll" /f`
  con `/reg:64` y `/reg:32`.
- `build/test_com.exe` prueba la ruta COM; `build/test_com.exe cocreate` usa
  `CoCreateInstance` real contra el registro del prefijo.
- `SHIM_VERSION` es 2. El launcher actualiza cualquier versión anterior
  propia (las reconoce por la exportación `TouhouShimVersion`); un
  `dinput8.dll` ajeno nunca se sobrescribe.

## TH17.5: plugin de THCrap para GetAsyncKeyState

TH17.5 no usa DirectInput para el teclado: lee las teclas con
`GetAsyncKeyState`, y guarda su asignación como códigos VK en `system.dat`
(offset 48: arriba, abajo, izquierda, derecha, Z, X, C, pausa; antes van los
botones del mando). El proxy `dinput8` no le llega.

- `keystate_plugin.c` → `assets/touhou_keystate.dll` (32 bits). El launcher lo
  copia a `thcrap/bin` de TH17.5; THCrap lo carga y llama a
  `thcrap_plugin_init` antes de arrancar el juego.
- El plugin sustituye `GetAsyncKeyState` en la tabla de importaciones de
  `game.exe`: el juego recibe el estado de su tecla asignada OR el de su tecla
  moderna (W/S/A/D → arriba/abajo/izquierda/derecha, J/K/L → botones 1–3).
  Lee las asignaciones reales de `system.dat`, así que respeta lo que el
  jugador cambie dentro del juego; sin `system.dat` usa flechas + Z/X/C.
- En cualquier otro ejecutable devuelve 1 y THCrap lo descarga.
- Pruebas: `test_keystate.c` (lógica, en el host) y
  `build/keystate/game.exe` (carga bajo Wine). `TOUHOU_SHIM_LOG=1` escribe
  `touhou_keystate.log` junto al juego.

