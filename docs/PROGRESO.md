# Progreso — Documentación para agentes

**Fecha:** 2026-12-03  
**Alcance:** esta entrega no modificó código (el worktree conserva cambios previos de remapeo sin commitear).

## Fuentes revisadas
- `launch.sh`, `install.sh`, `update.sh`, `uninstall.sh` y `.gitignore`.
- `danmaku-launcher/package.json` y `README.md`; `th12-launcher/Cargo.toml` y `src/` (`main.rs`, `runner.rs`, `installer.rs`, `config.rs`, `scanner.rs`, `score.rs`, `patcher.rs`, `models.rs`, `core/`).
- `CHANGELOG.md`, `docs/ROADMAP.md`, `docs/QA_MATRIX.md`, `specs/MANIFEST_SCHEMA.md`, `specs/LAUNCH_PIPELINE.md` y `.antigravity/rules.md`.

## Hallazgos
- QA: 9/33 entregas certificadas; bloques 3–5 pendientes.
- XDG: los specs lo exigen, pero la implementación local usa `pfx/`, `games/` y `launcher_settings.json`; unificación pendiente en Fase 11.
- Dos GUIs vivas: Electron (`danmaku-launcher/`) y Slint (`th12-launcher/`); `backup_slint_launcher/` está congelado.
- `launch.sh` prioriza Electron si hay `dist/` y binario de Electron; después `./touhou-launcher` y, por último, `th12-launcher-bin`. Un `dist/` viejo tapa el backend nuevo.
- `score.rs` lee puntuaciones binarias; la telemetría SQLite está en `core/telemetry.rs`.

## Hecho
- `AGENTS.md`: instrucciones compactas de arranque, arquitectura, contratos y reglas.
- `docs/PROGRESO.md`: este registro.
- `CHANGELOG.md`: línea añadida bajo `## [Unreleased]` → `### Added`.
- Validación de esta documentación por el revisor independiente: hecha (2026-12-03).

## Pendiente
- Unificación de rutas XDG (Fase 11).
- Certificación QA de bloques 3–5 (24 entregas).
- Error TS2322 en `danmaku-launcher/src/components/ZipInstallerModal.tsx:488` (`onClick={handleStartInstall}` pasa el handler directo: su parámetro `overridePassword?: string` recibiría el `MouseEvent`; lo reporta `npm run lint`, no `npm run build`).
- Decidir si se commitea `docs/Reconstrucción del Launcher Touhou.pdf` (por ahora queda sin commitear).
