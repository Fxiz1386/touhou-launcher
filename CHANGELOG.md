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

### Changed
- Reorganización del workspace v2.0 (`.antigravity/rules.md`, `CHANGELOG.md` en raíz, `specs/`, `tools/`, `packages/`, `staging/`) y protección de `Official Games/` en `.gitignore`.
- (Pendiente) Congelación del fallback Slint para concentrar la reconstrucción visual en `danmaku-launcher/`.

### Fixed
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
