# AGENTS.md — Instrucciones para agentes

Launcher de Touhou Project para Linux. Documentación y UI en español; cambios atómicos y verificables.

## Codebases
- `th12-launcher/`: motor Rust + GUI Slint. **Fuente de verdad** de lanzamiento e instalación (CLI y GUI).
- `danmaku-launcher/`: GUI Electron 43 + React 19 + Vite 8 + Tailwind 4, en reconstrucción visual; ejecuta el backend como `touhou-launcher cli ...`.
- `backup_slint_launcher/`: fallback Slint archivado y congelado. No modificar.

## Comandos
- Raíz: `./launch.sh` abre la GUI; `./launch.sh cli <cmd>` delega en el backend nativo (p. ej. `status`, `launch th12`).
- Ciclo de vida: `./install.sh`, `./update.sh`, `./uninstall.sh`.
- `danmaku-launcher/`: `npm run dev` (Vite :3000), `npm run build` (→ `dist/`), `npm start` (`electron .`), `npm run lint` (typecheck real: `tsc --noEmit`, no ESLint).
- `th12-launcher/`: `cargo build`, `cargo test`.
- Verificación: Rust → `cargo test` (mínimo `cargo build`); GUI → `npm run build`; tipos → `npm run lint`.

## Prioridad de arranque (gotcha)
1. Electron si existe `danmaku-launcher/dist/index.html` y `danmaku-launcher/node_modules/.bin/electron` es ejecutable.
2. `./touhou-launcher`, compilado desde `th12-launcher/` (`install.sh`/`update.sh` lo copian).
3. `th12-launcher-bin` legacy, solo como último recurso.
- Un `dist/` viejo hace arrancar Electron aunque el backend Rust sea más nuevo: recompila la GUI o prueba el backend directamente con `./touhou-launcher`.

## Arquitectura
- `th12-launcher/src/main.rs`: entrypoint; sin `cli` abre la GUI Slint, con `cli` ejecuta comandos y emite JSON.
- `runner.rs`: Wine/Gamescope/THCrap, inicialización de `WINEPREFIX` y wrapper d3d8→d3d9.
- `installer.rs`: extracción ZIP y parcheo de keymaps/configs por entrega; `config.rs`: escritura binaria de `.cfg` por motor/juego.
- `scanner.rs`: detección de ZIP/7z/RAR; `score.rs`: lectura binaria de puntuaciones/tiempo; `patcher.rs`: parches; `models.rs`: catálogo y estado.
- `core/`: `pc98.rs` (RetroArch/np2kai) y `telemetry.rs` (SQLite).

## Contratos y XDG
- Leer `specs/MANIFEST_SCHEMA.md` y `specs/LAUNCH_PIPELINE.md` antes de tocar instalación o lanzamiento.
- Los specs exigen `$XDG_DATA_HOME/touhou-launcher/`; la implementación local usa `pfx/`, `games/` y `launcher_settings.json` del repo. La unificación XDG es un ítem pendiente de la Fase 11 de `docs/ROADMAP.md`: no asumas XDG.
- Estado QA: 9/33 certificados; bloques 3–5 pendientes (`docs/QA_MATRIX.md`).

## Intocables
- No editar `games/`, `staging/`, `pfx/`, `backups/`, `music/`, `Official Games/`, `packages/` ni `launcher_settings.json` (datos de usuario/copyright, gitignored). `backup_slint_launcher/` es un fallback Slint congelado, no datos de usuario: tampoco modificarlo.
- No editar binarios ni artefactos de build: `touhou-launcher`, `th12-launcher-bin`, `dist/`, `*.bin`, `*.tar.zst`.

## Reglas y cierre
- "Cero ventanas extra": nunca `custom.exe`, `wineboot` visible ni consolas de THCrap.
- EN es idioma base; ES hereda de EN (cascada THCrap).
- Antes de modificar código, leer `docs/ROADMAP.md` y el spec relevante; un cambio atómico por iteración.
- Al cerrar: línea en `CHANGELOG.md` bajo `## [Unreleased]`, checkbox en `docs/ROADMAP.md`, y `docs/QA_MATRIX.md` si se probó/empaquetó un juego.
- Commits convencionales: `feat:`, `fix:`, `refactor:`, `qa:`, `docs:`, `chore:`.
- Reglas completas: `.antigravity/rules.md` (local; `.antigravity/` está gitignored).
