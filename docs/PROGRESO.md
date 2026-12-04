# Progreso — Documentación para agentes

**Fecha:** 2026-12-04  
**Alcance:** Opción B (empaquetado masivo e importación automática local) y adaptación de la GUI `danmaku-launcher/` implementadas, revisadas de forma independiente y commiteadas. El binario `touhou-launcher` se actualizó por la vía oficial de `update.sh` (compilación local y copia), sin `git pull` y sin tocar `th12-launcher-bin`.

## Hecho

- **Empaquetado masivo 33/33:** `tools/pack-all.sh` generó los paquetes de las 33 entregas de `staging/` (24 nuevos y 9 certificados preservados). Los 9 paquetes certificados (`th01`–`th09`) conservaron exactamente sus hashes; si un paquete existía sin entrada en el manifiesto, se registró y se salteó en vez de reemplazarlo.
- **Manifiesto y bundle único:** `packages/manifest.json` (`schema_version: 1`) con `title_en`, `release_year`, `sha256` y `size_bytes` por juego, y los enums de los specs (`era`, `category`, `runner`). El bundle `packages/touhou-all-games.tar.zst` tiene 34 miembros (`manifest.json` primero + 33 paquetes) y sidecar `.sha256`; ambos se escriben de forma atómica.
- **Idempotencia medida:** una segunda corrida de `pack-all.sh` dio `0 empaquetados / 33 salteados` y no reescribió nada: el manifiesto siguió en `8acaefbc…` y el bundle en `4837447f…`.
- **`cli import-bundle <archivo> [--force]`:** validación del sidecar y de todos los paquetes (todo-o-nada) antes de instalar; extracción atómica por renombrados en el mismo filesystem del proyecto (`root/.import-tmp-*`, no en `/tmp`); destino `staging/<id>` y symlink absoluto `games/<id>`; `defaults/` solo si el archivo no existe; con `--force` se preservan `score*.dat`, `replay/` y la configuración personalizada del usuario (el usuario siempre gana). Rechaza symlinks/hardlinks que escapen del juego y devuelve JSON con código de salida 0/1.
- **Verificación técnica:** `cargo test` dio **55/55** (50 previos + 5 nuevos: escape de symlink, `defaults` con `--force`, atomicidad multi-bundle, `--force` con extracción fallida y detección de TH17.5). `npm run build` y `bash -n tools/pack-all.sh` terminaron OK.
- **Revisión independiente:** se re-ejecutaron los ataques de symlink absoluto, la preservación de configuración con `--force`, el bundle con un paquete corrupto internamente y el rollback con extracción fallida; todos PASAN. Los hashes de los 9 paquetes certificados y los intocables quedaron intactos.
- **TH17.5:** `models.rs` ahora reconoce `game.exe` y `th175 (thpatch_en).exe`; `cli status` reporta la entrega como instalada cuando está extraída. `runner.rs` prefiere `th175 (thpatch_en).exe` en EN/ES y usa `game.exe` como fallback en JA.
- **Cierre del trabajo previo:** los commits `985d5e5` (remapeo de teclas/configs por entrega) y `8ad91a7` (AGENTS.md/PROGRESO.md) dejaron commiteado lo que estaba pendiente de las iteraciones anteriores.
- **Fix de `update.sh`:** guard de seguridad antes de `git pull` (aborta si hay cambios locales sin commitear) y `th12-launcher-bin` intacto como binario de emergencia; ya documentado en `CHANGELOG.md` → `Fixed`.
- **Binario oficial:** `touhou-launcher` fue recompilado en modo release y copiado por el mecanismo oficial de `update.sh`; `th12-launcher-bin` no se modificó.
- **Documentación:** `CHANGELOG.md` (bajo `[Unreleased]`) y este registro reflejan la Opción B.
- **Iteración GUI cerrada:** se quitó «Música ZUN» (pestaña, modal, protocolo `danmaku-media`, 4 handlers IPC y bindings de preload) y el banner de descargas, conservando «Instalar ZIP». El panel del juego se redujo a información real del backend (portada, título, era, descripción, estado, tiempo y récord) con Jugar de un clic en inglés + pantalla completa FSR, Abrir carpeta, Desinstalar y una sección **Ajustes** plegada (modo de pantalla, idioma, volúmenes, deadzone, color de 32 bits y 60 FPS). Eliminados personajes, dificultad, replays, argumentos personalizados, promos y datos hardcodeados. `mergeBackendStatus` hace prevalecer el estado instalado del backend (33/33 con TH17.5). `thcrapLanguage: 'none'` se normaliza a inglés al mostrar y guardar. TS2322 de `ZipInstallerModal` resuelto: `npm run lint` en 0 errores y build OK.

- **Investigación y contrato de controles (2026-12-04):** `specs/CONTROLS_SCHEMA.md` documenta las 33 entregas con evidencia real por juego (**20 OK / 10 parcial / 3 faltante**), las brechas confirmadas (th075 con parche de 40 B frente a `config.ini` de 90 B, th145 sin parche y `Default.prf` legacy, th175 sin binding, colisión `L` en th105), la arquitectura de coexistencia (tabla Rust por juego + writers por formato nativo) y el plan de bloques A–D.
- **Decisiones del usuario registradas (2026-12-04):** lucha con `J/K/L + U/I/O` y `W/A/S/D + Shift`; coexistencia en lucha por etapas (Bloque A moderno puro, shim después del QA); `L` como foco alternativo en mainline (`Focus = 16, 76`); th105 con `L = Charge (67, 76)` y foco solo en Shift (`16`); alcance inicial solo teclado, gamepad y foco PC-98 al Bloque C.
- **Bloque A de controles implementado y verificado (2026-12-04):** th075 parchea el `config.ini` real de 90 B solo si el bloque P1 es exactamente el de fábrica (preserva P2, índice 9 y opciones); th145 estrena writer de `profile/Default.prf::key_assign@` base cero con preservación de entradas 10+, buffer y convención de cabecera (ambiguo/inválido → no escribe); th105 elimina la colisión de `L` (`L = Charge 67,76`, `Focus = 16`) y repara los tres estados dañados conocidos exigiendo el bloque completo de defaults. `cargo test`: **73/73** (55 → 73; 18 pruebas nuevas de controles).
- **Revisión independiente del Bloque A:** re-ataques con archivos custom → intactos byte a byte; th19 sin regresión; convención de cabecera inequívoca; mapas de usuario nunca pisados.
- **Binario oficial:** `touhou-launcher` recompilado en release y copiado por la vía oficial de `update.sh`; `th12-launcher-bin` intacto. `launcher_settings.json` conservó tamaño (11286 B), aunque la GUI Electron ya en ejecución (PID 9402) actualizó su mtime a las 18:52:36; el smoke usó `TOUHOU_PROJECT_DIR` temporal y no escribió en el proyecto. Smoke con `TOUHOU_PROJECT_DIR` temporal: `cli status` devuelve los 33 juegos.

## Pendiente

- **QA humano del Bloque A (teclado):** validar en juego `th075` (hipótesis del bloque P1 y significado de los slots 7–9), `th145` (WASD/J/K/L/U/I/O in-game), `th105` (`L = Charge`, foco solo Shift) y `th175` (lanzar **una vez** y reportar qué archivo nuevo aparece; almacenamiento todavía desconocido).
- **Controles — Bloque B:** consolidar `controls.rs`, unificar la detección de mapa default vs usuario, evaluar el shim de coexistencia en lucha después del QA del Bloque A y añadir logging (hoy `ensure_thcrap_integrity` ignora silenciosamente los errores de `apply_*_keyboard`).
- **Controles — Bloque C:** foco de PC-98 y gamepad (fuera del alcance inicial).
- **Controles — Bloque D:** sección «Controles» amigable por juego en la GUI (ya pedida por el usuario), visor/restaurador de mapa y matriz QA final.
- **QA de controles “a confirmar”:** th09 (mecanismo sin `thcrap`), th135 (`system.dat` vs `Profile1.prf`), th145 (eficacia de `TouhouKeymap.ini`), th175 (almacenamiento del binding) y PC-98 (foco en Shift).

- Unificación de rutas persistentes en `$XDG_DATA_HOME/touhou-launcher/` (Fase 11 de `docs/ROADMAP.md`).
- Certificación QA de arranque de los bloques 3–5: las 24 entregas restantes ya están **empaquetadas**, pero no certificadas; `docs/QA_MATRIX.md` sigue en 9/33 porque no se abrió ningún juego en esta entrega.
- Decidir si se commitea `docs/Reconstrucción del Launcher Touhou.pdf` (sigue sin commitear).
- **N1:** un manifiesto con IDs duplicados podría dejar una instalación parcial; falta endurecer `bundle.rs` para rechazarlo antes de instalar.
- **N2:** el rollback y la limpieza son *best-effort* si falla el filesystem por segunda vez durante una instalación.
- La importación del bundle completo de 13 GB no se ejercitó en vivo (solo mini-bundles); la lógica de validación y extracción es la misma.
- El lanzamiento real de TH17.5 no se probó: la detección se validó con auditoría estática de `runner.rs` y una prueba de `cli status` con un proyecto temporal.
- GUI: el aviso «Ajustes guardados» se muestra de inmediato y todavía no confirma el resultado real del guardado vía IPC (`save-config`); falta reflejar éxito/error del backend.
