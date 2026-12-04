# Changelog

Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y [Versionado Semántico](https://semver.org/lang/es/).

## [Unreleased] — v2.0 "Plug & Play Reconstruction"
### Added
- Definición de arquitectura desacoplada: launcher ligero + manifiesto remoto (`manifest.json`) + paquetes `.tar.zst`.
- Estructura de documentación y seguimiento (`CHANGELOG.md`, `docs/ROADMAP.md`, `docs/QA_MATRIX.md`).
- Contratos técnicos `specs/MANIFEST_SCHEMA.md` y `specs/LAUNCH_PIPELINE.md`, y script de empaquetado `tools/pack-game.sh`.
- Adaptador PC-98 (`th12-launcher/src/core/pc98.rs`) con RetroArch + `np2kai_libretro.so`, `gamescope` 4:3, cero popups y controles modernos sin pisar `Esc`.
- Parche `tools/np2kai-dual-input.patch` para `np2kai_libretro.so` (evaluación simultánea con lógica OR de `RETRO_DEVICE_JOYPAD` y `RETRO_DEVICE_KEYBOARD`), alineación `j`/`k`/`l` con `Keypad 3button` y `np2kai_SNDboard = "PC9801-86"`.
- Paquete certificado `packages/th01-clean-v1.0.0.tar.zst` y extracción/verificación de arranque del resto del Bloque 1 (`th02`–`th05`) en `staging/`.
- Cierre y empaquetado completo del Bloque 1 PC-98 (`th01`–`th05` certificados 5/5 en `.tar.zst` con perfil PC-9821 y controles duales).
- Certificación de `th06` (0 popups en EN, vpatch + THCrap offline) y paquete `packages/th06-clean-v1.0.0.tar.zst` (`size_bytes: 354600289`, `sha256: 6fbb4200dd3f50c612d7645932ae640894fde18361f12bb137eb4ea1d8bef116`).
- Extracción plana y verificada de `th07`–`th09` en `staging/` (322/391/61 archivos, sin `Thumbs.db`/`.DS_Store`, nombres japoneses en UTF-8) con symlinks en `games/`.
- Congelado de THCrap al empaquetar (`config.js` con `background_updates`, `time_between_updates`, `update_at_exit` y `update_others` desactivados, `skip_check_mbox: true` y `"console": false` en cada perfil `.js`) preservando los parches descargados en `thcrap/repos/`.
- Cierre del Bloque 2 con paquetes certificados `th07` (`490189332` B), `th08` (`512023292` B) y `th09` (`572055628` B) en `packages/`.
- Inventario y extracción masiva de las 24 entregas restantes (`th075`, `th095`, `th10`–`th20`, incluidos spin-offs y fighting games) en `staging/<id>/` con symlinks en `games/<id>`: 33/33 extraídos, 9/33 certificados y sin empaquetar los juegos pendientes de QA.
- `AGENTS.md`: instrucciones de arranque y reglas para agentes; `docs/PROGRESO.md` como registro de trabajo.
- Correcciones a `AGENTS.md`: `scanner.rs` detecta archivos ZIP/7z/RAR (no solo ZIP), la unificación XDG es un ítem pendiente de la Fase 11 de `docs/ROADMAP.md`, y `backup_slint_launcher/` es un fallback Slint congelado, no datos de usuario.

### Changed
- Reorganización del workspace v2.0 (`.antigravity/rules.md`, `CHANGELOG.md` en raíz, `specs/`, `tools/`, `packages/`, `staging/`) y protección de `Official Games/` en `.gitignore`.
- (Pendiente) Congelación del fallback Slint para concentrar la reconstrucción visual en `danmaku-launcher/`.

### Fixed
- `update.sh`: guard de seguridad antes de `git pull`: si `git status --porcelain -uno` detecta cambios locales sin commitear, avisa en español y aborta con `exit 1` (los archivos untracked no bloquean). Además ya no copia el binario recién compilado sobre `th12-launcher-bin`, que queda intacto como binario de emergencia (solo se actualiza `touhou-launcher`).
- Lanzador: el script `launch.sh` y el instalador `install.sh` usaban el binario precompilado legacy `th12-launcher-bin` (BuildID 2a524182119e5bf90ce9625934613b27575677cd, Nov 2024) en lugar del backend recién compilado desde `th12-launcher/` (BuildID nuevo, Dic 2024). Esto hacía aparecer la interfaz antigua ("Touhou Project - Linux Launcher & Installer" con solo TH06, TH12, TH13). Ahora:
  - `launch.sh` prioriza explícitamente `touhou-launcher` (compilado desde `th12-launcher/`) sobre `th12-launcher-bin`.
  - `install.sh` recompila automáticamente si la fuente (`th12-launcher/src/`, `Cargo.toml`) es más nueva que el binario `touhou-launcher`.
  - El binario legacy `th12-launcher-bin` queda solo como último recurso.
- TH07.5 (`th075`) y TH10.5 (`th105`): los controles modernos (`WASD`/`JKL`) no funcionaban. TH07.5 usa su propio `config.ini` con scancodes DIK y no lee `TouhouKeymap.ini`; `installer.rs` ahora parchea `config.ini` directamente con códigos DIK modernos (`W/S/A/D` para movimiento, `J/K/L` para acciones, `Pause` para menú). TH10.5 usa el mismo formato de perfil que TH12.3 (12 enteros DIK en `profile/*.dat`); `installer.rs` ahora lo parchea igual que TH12.3 (`W/S/A/D` movimiento, `J/K/L` disparo/bomba/especial, `U/I/O` extras, `Shift` enfoque). Además `TouhouKeymap.ini` para TH10.5 ahora usa `Charge` (en `C/L`) en lugar de `Magic Circle`/`Item`, y se repara el INI legado que tenía `Charge = 67, 85` y `Focus = 16, 76`. TH07.5 no usa `TouhouKeymap.dll`; TH10.5 sí la usa y el plugin registra `Shot`/`Bomb`/`Charge`/`Focus`.
- Juegos de lucha Tasofro (`th123`, `th135`, `th155`): `WASD`/`JKL` no llegaban a DirectInput porque estas entregas no leen `TouhouKeymap.ini` sino sus tablas nativas de scancodes DIK; `installer.rs` ahora parchea `profile/*.pf` en TH12.3 (up/down/left/right = `W/S/A/D`, disparo/bomba/especial = `J/K/L`, extras = `U/I/O`, enfoque = `Shift`) y las secciones `input/key@` de `system.dat` en TH13.5/TH15.5 (mismos códigos, preservando `B` y los mandos), sembrando `system.dat` en TH13.5 cuando aún no existe, sin tocar el arranque `1280×720` de `runner.rs`.
- TH18.5 (`th185`) y TH19 (`th19`): `K` no accionaba en TH18.5 porque `TouhouKeymap.dll` registra `Magic Circle` (no `Bomb`) para la habilidad, y en TH19 el mapeo por defecto intercambiaba `Charge`/`Bomb` dejando la habilidad de `C` sin tecla; `installer.rs` ahora escribe `Magic Circle = 88, 75` en TH18.5 y `Charge = 88, 75` + `Bomb = 67, 76` en TH19 (L para la habilidad de C, `Focus = 16` sin robar L), reparando los INI antiguos. Los textos corruptos de TH18.5 venían de que `runner.rs` buscaba `thpatch-en.js`/`th* (thpatch-en).exe` con guion mientras los packs usan `thpatch_en.js`/`th* (thpatch_en).exe`, por lo que THCrap caía a `keymap.js` sin traducción; ahora se prefieren los nombres reales con guion bajo. Además `config.rs` deja de truncar TH19 a 100 B: escribe su `.cfg` nativo de 256 B (`version 0x00190006`, modo en `0xC7`, "Always ask" en `0xD0` bit `0x100`), eliminando los saltos de ventana al pulsar teclas, y aplica el mismo escritor de 136 B a TH18.5 (`version 0x01850002`).
- TH18 (`th18`) y TH20 (`th20`): el diálogo *Key Config...* reaparecía y la pantalla completa quedaba limitada porque `config.rs` trataba TH18 como el motor TH15/TH16 (escribía 100 B cuando su validador exige 136 B con `version 0x00180002`, modo en `0x47` y "Ask each startup time" en `0x50` bit `0x100`) y en TH20 escribía el modo `0` (fullscreen 640×480) con el flag `0x84` bit `0x80` activado, que es precisamente "Always ask at startup". Ahora `apply_th18_config` genera el `.cfg` nativo de 136 B preservando los bindings y `apply_th20_config` escribe el modo `2` (fullscreen 1280×960) con escala `2` y ambos flags de "preguntar siempre" en cero; `runner.rs` anida Gamescope a 1280×960 también para TH20. TH17/TH19 y el spin-off TH18.5 no cambian de ruta.
- TH14.3 (`th143`) y TH16.5 (`th165`): `K` no activaba nada porque `TouhouKeymap.dll` registra en TH14.3 la acción `Item` y en TH16.5 la acción `Photo`, no `Bomb`; `installer.rs` ahora escribe `Item = 88, 75` / `Photo = 88, 75` y repara el `TouhouKeymap.ini` antiguo con `Bomb` sin pisar mapas personalizados. Además `config.rs` enruta ambos títulos al escritor moderno (`th143` 92 B, magic `0x01430101`; `th165` 100 B, magic `0x00165001`), pre-crea `%APPDATA%\ShanghaiAlice\<id>\<id>.cfg` en fullscreen 1280x960 (el byte `0x1F` es el enum de modo de los motores TH14+, donde fullscreen 1280x960 = `5`) y limpia el flag "Always ask" (`0x39` en TH14.3, `0x29` en TH16.5), por lo que el diálogo de primer arranque ya no aparece.
- TH09.5: `J`/`K`/`L` no disparaban porque `TouhouKeymap.dll` registra en TH09.5 las acciones `Photo` (mapeada a `Z`) y `Focus` (mapeada a `Shift`), no `Shot`/`Bomb`; `installer.rs` ahora escribe un `TouhouKeymap.ini` específico para `th095` (`Photo = 90, 74`, `Focus = 16, 76`) y repara el default antiguo (`Shot`/`Bomb` sin `Photo`) sin pisar mapas personalizados. `WASD` ya funcionaba porque `Up`/`Down`/`Left`/`Right` sí se registran para todas las entregas; TH09.5 no tiene bomba nativa.
- TH09.5 y TH13: `config.rs` trata `th095.cfg` con su layout nativo de 200 bytes (`version` en `0xA4`, `windowed` en `0xAF`) sin estampar el header de TH12, y reescribe el `vpatch.ini` heredado (1280x960 en `300,20` con titlebar) a 640x480 en `0,0` sin titlebar, eliminando el diálogo de modo de ventana; TH13 en fullscreen usa el slot de resolución 1280x960 (`0x1F = 3`) para llenar la superficie anidada de Gamescope en vez de renderizar una caja de 640x480 en la esquina.
- TH09.5: la ventana negra con scrollbars era la consola de Wine (`conhost`) de `vpatch.exe`, porque `th095.exe` importa `d3d8.dll` y abortaba antes de crear su ventana (`status c0000135`). `runner.rs` ahora instala el wrapper d3d8→d3d9 también para TH09.5 (además de TH06–TH09), de modo que el juego arranca y Gamescope lo muestra a pantalla completa.
- Diálogo "Please select a window mode." y ventana pequeña en la esquina en TH10+: `config.rs` conserva el header/versión real de cada entrega (`03 00 10 00` en TH10, `03 00 11 00` en TH11, `01 00 12 00` en TH12, `01 00 13 00` en TH13, etc.) en vez de forzar el de TH12, escribe modo fullscreen `0x00` en lugar del modo ventana `0x03`, limita TH10 a sus modos válidos (0/1), sincroniza `vpatch.ini` (`AskWindowMode = 0`, 640x480 sin titlebar y en `0,0` para fullscreen) y pre-crea el `.cfg` en `%APPDATA%\ShanghaiAlice\<id>` para TH13–TH20; `runner.rs` anida Gamescope a 640x480 para TH10–TH12/TH20 y 1280x960 para TH13–TH19.
- Diálogo de modo de ventana persistente en TH10, TH12.5 y TH12.8: el flag "preguntar siempre" no vive en el mismo byte en todos los motores (TH10 lo guarda en `0x31`, TH11/TH12 y sus spin-offs en `0x39`) y TH10 valida un `.cfg` de exactamente 52 bytes (`0x34`), no 60; `config.rs` ahora usa tamaño y offset por entrega y escribe también la copia real de `%APPDATA%\ShanghaiAlice\<id>` para TH12.5/TH12.8. La tanda TH09.5→TH13 arranca en 2–4 s sin diálogos.
- Desactivación forzada de auto-updates y MessageBox de THCrap (`config.js` con `background_updates: false`, `update_others: false`, `skip_check_mbox: true`) en `ensure_thcrap_integrity` y espera `wineserver -w` en `runner.rs`.
- Inicialización silenciosa de `WINEPREFIX` (`wineboot --init` headless + `mscoree,mshtml=` + copia automática de DXVK) y `WINEDLLOVERRIDES` unificado en `runner.rs` para arranque con cero popups en `th06`–`th20`.
- Perfil PC-9821 de alto rendimiento para `th02`–`th05` en `pc98.rs` (`np2kai_clk_mult = "40"`, `np2kai_gdc = "uPD72020"`, `np2kai_cpu_feature = "Intel Pentium"`, `np2kai_ExMemory = "13"`, `np2kai_FastMC = "ON"`) manteniendo `np2kai_clk_mult = "8"` para `th01`.
- Inclusión de `ymzadpcmc.c` y `ymzadpcmg.c` en `Makefile.common` (`tools/np2kai-dual-input.patch`) para resolver `undefined symbol: ymzadpcm_getpcm` al cargar `np2kai_libretro.so`.
- Activación de `global_core_options = "true"`, `input_driver = "x"` y `input_player1_select = "nul"` en `pc98.rs` para garantizar carga de `Keypad 3button` y reenvío directo de teclado (`Flechas`, `Z`, `X`, `Esc`).
- Cambio de `np2kai_joymode` a `"Keypad 3button"`, `config_save_on_exit = "false"` y mapeo de `input_player1_select = "escape"` en `pc98.rs` para habilitar flechas físicas simultáneas con `WASD` y pausa con `Esc`.
- Neutralización completa de hotkeys por defecto y botones no usados de RetroArch (`input_frame_advance`, `input_hold_fast_forward`, etc. a `"nul"`) en `pc98.rs` para evitar conflictos con `K`/`L` y `WASD`.
- Detección de juegos PC-98 (`th01`–`th05`) en `GameStatus::check` mediante imágenes `.hdi` (`core::pc98::find_hdi_file`) tanto para `cli launch` como para el listado de la UI.
- (Pendiente) Inicialización silenciosa de Wine y perfiles locales de THCrap sin ventanas emergentes.

---

## [1.0.0] — Línea Base (Fases 1–10)
### Added
- Motor nativo en Rust con edición binaria directa de archivos `.cfg`, Save Data Vault y Anti-Mojibake.
- Inyección de controles modernos (`TouhouKeymap.dll`) vía THCrap y bloqueo estricto a 60 FPS con Gamescope + DXVK.
- Interfaz Danmaku Launcher (Electron 43, React 19, Vite 8, Tailwind CSS v4) con Music Room (`danmaku-media://`) y fallback en Slint.
- Catálogo base de 33 entregas oficiales (PC-98, Clásica DX8, Moderna hasta TH20 y Spin-offs/Lucha).
- Telemetría local persistente en SQLite embebido (`rusqlite`, modo WAL, almacenamiento XDG).
- Scripts de ciclo de vida (instalación, actualización, desinstalación) y empaquetado autocontenido en AppImage (~160 MB) y Flatpak.

### Fixed
- Wrapper `d3d8to9` y `WINEDLLOVERRIDES="d3d8=n,b"` para errores DX8 en TH06–TH08 (`a5fc174`).
- Perfiles de resolución por era y `--force-windows-fullscreen` en Gamescope para TH07 (`7ea3038`).
- Soporte `7z` con detección automática de claves para archivos cifrados y corrección de colisión TH20/TH02 (`36b4cec`).
- Resolución de conflicto `esbuild` en `npm` y migración de URL de clonación a HTTPS (`c696a9f`).
