# Roadmap — Touhou Project Launcher v2.0 (Plug & Play)

**Repositorio:** https://github.com/Fxiz1386/touhou-launcher  
**Línea base cerrada:** v1.0.0 (Fases 1–10: motor Rust, wrappers DX8/DXVK, Gamescope, `TouhouKeymap.dll`, UI Electron 43/React 19, telemetría SQLite embebida, AppImage y Flatpak).

---

## Fase 11 — Cimientos de Arquitectura y Contratos
- [x] Crear carpeta `specs/` con contratos cortos (`MANIFEST_SCHEMA.md`, `LAUNCH_PIPELINE.md`).
- [x] Crear `CHANGELOG.md`, `docs/ROADMAP.md`, `docs/QA_MATRIX.md` y `.antigravity/rules.md`.
- [x] Congelar/aislar el fallback en Slint en `backup_slint_launcher/` para enfocar la reconstrucción visual en `danmaku-launcher/`.
- [ ] Unificar rutas persistentes en `$XDG_DATA_HOME/touhou-launcher/` (`config.json`, `manifests/`, `runtime/`, `games/`, `assets/`, `saves_backup/`).
- [x] Comando de diagnóstico `cli doctor`: distro/gestor, `wine`, `gamescope`, `winetricks`, `cabextract`, RetroArch, core `np2kai` y D3DX11, con `th175_ready`; redacta rutas privadas (`~/...`/`pfx/...`).

## Fase 12 — Motor de Catálogo Remoto y Paquetes `.tar.zst`
- [ ] Implementar `th12-launcher/src/catalog/`: lectura de `manifest.json` remoto, caché offline (`catalog.cache.json`) y soporte para URL de manifiesto personalizable (BYOS).
- [ ] Implementar `th12-launcher/src/downloader/`: descarga por streaming con reporte de progreso en tiempo real, validación estricta SHA-256 y extracción directa `.tar.zst`.
- [x] Aplicar política de `defaults/golden.cfg` al instalar sin sobrescribir configuraciones ni partidas previas.
- [x] Crear carpeta `tools/` (scripts locales `pack-game.sh` y `build-manifest.py` pendientes para empaquetar cada juego aprobado y regenerar el manifiesto).

## Fase 13 — Pipeline "Cero Ventanas Extras" e Idiomas (EN → ES)
- [ ] Inicialización silenciosa de `WINEPREFIX` en segundo plano (`DISPLAY= wineboot --init` + `WINEDLLOVERRIDES="mscoree,mshtml="`) con barra de progreso en la UI.
- [ ] Congelar árbol de THCrap local sin ventanas CMD ni actualizaciones automáticas al lanzar.
- [ ] Implementar `th12-launcher/src/i18n/`: conmutador global de idioma (`en` / `es`) con cascada THCrap (`[base_tsa, lang_en, lang_es, TouhouKeymap]`) y fallback automático a inglés.
- [ ] Separar adaptadores en `th12-launcher/src/runner/`: `pc98.rs`, `wine_thcrap.rs` y `wine_tasofro.rs`.

## Fase 14 — Certificación QA 1 por 1 (33 Entregas)
- [x] Bloque 1: Era PC-98 (TH01–TH05) — 5/5 certificados.
- [x] Bloque 2: Era Clásica Windows / DX8 (TH06–TH09) — 4/4 certificados (`th06`–`th09` ✅).
- [ ] Bloque 3: Era Moderna Windows (TH10–TH20) — 0/11 certificados (11 extraídos en `staging/`, pendientes de QA).
- [ ] Bloque 4: Spin-offs Danmaku (TH09.5–TH18.5) — 0/6 certificados (6 extraídos en `staging/`, pendientes de QA).
- [ ] Bloque 5: Lucha / Twilight Frontier (TH07.5–TH17.5) — 0/7 certificados (7 extraídos en `staging/`, pendientes de QA).

## Fase 15 — Reconstrucción Visual (Experiencia Consola)
- [x] Splash de arranque solo-versión: consulta únicamente la versión del launcher en GitHub (timeout 4 s, apertura garantizada en ≤6 s), modo offline (`TOUHOU_UPDATE_OFFLINE=1`) y caché local (`update-check.json`, 7 días); lista blanca de enlaces externos.
- [x] Barra superior con «Jugar» que sigue al juego seleccionado, se deshabilita con aviso si no está instalado y se oculta cuando no hay selección.
- [x] Reparación asistida `cli repair`: plan JSON sin ejecutar (`install_packages`, `d3dx11` y `retroarch`/`np2kai` manuales) y `--apply` con `pkexec` para paquetes y `winetricks -q d3dx11_43` con `WINEPREFIX`; comandos como arrays (sin shell), acciones manuales omitidas y aviso de `apt-get update` en Debian/Ubuntu.
- [x] Botón «Sistema» y modal de diagnóstico/reparación: `cli doctor`, «Preparar reparación» (`cli repair`) y «Reparar ahora» (`cli repair --apply`) con confirmación, resultados `ok`/`skipped`/`failed`, guard contra reparaciones simultáneas y refresco posterior.
- [ ] Rediseñar biblioteca principal con vista unificada (Instalados / Disponibles en catálogo) y navegación completa con teclado y gamepad.
- [ ] Integrar gestor de descargas en vivo (velocidad, progreso, verificación de hash, cancelación).
- [ ] Integrar selector de idioma global (EN / ES) y URL de manifiesto en Ajustes.
- [ ] Refinar Music Room (`danmaku-media://`) y panel de telemetría (`telemetry.db`).

## Fase 16 — Empaquetado Final v2.0
- [x] Primer arranque AppImage: detección por `APPDIR` + `TOUHOU_FIRST_RUN` (override) que abre `SystemDoctorModal` con banner de primera ejecución y escribe `.first-run-done` al cerrar; no se repite en la segunda ejecución ni en `npm start` (tests Electron **36/36**, segunda ejecución verificada en vivo). Falta el AppImage real (ver validación abajo).
- [x] Robustez de `install.sh`, `update.sh` y `packaging/appimage/build-appimage.sh` ante fallo de `npm`: backend primero, respaldo/restauración de `dist`, build válido solo con `index.html`, AppImage anterior intacto y sin pérdida de datos (sandbox **50/50 + 56/56 + 66/66**, `bash -n` OK).
- [ ] Compilar y validar AppImage v2.0 limpio desde cero (incluye el flujo de primer arranque ya implementado y su validación real).
- [ ] Compilar y validar Flatpak v2.0 limpio desde cero.
- [ ] Prueba de punta a punta en entorno virgen: abrir → descargar 1 juego por bloque → jugar en EN → cambiar a ES → jugar sin ventanas emergentes.
