# Changelog

Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y [Versionado Semántico](https://semver.org/lang/es/).

## [Unreleased] — v2.0 "Plug & Play Reconstruction"
### Added
- Definición de arquitectura desacoplada: launcher ligero + manifiesto remoto (`manifest.json`) + paquetes `.tar.zst`.
- Estructura de documentación y seguimiento (`CHANGELOG.md`, `docs/ROADMAP.md`, `docs/QA_MATRIX.md`).
- Contratos técnicos `specs/MANIFEST_SCHEMA.md` y `specs/LAUNCH_PIPELINE.md`, y script de empaquetado `tools/pack-game.sh`.

### Changed
- Reorganización del workspace v2.0 (`.antigravity/rules.md`, `CHANGELOG.md` en raíz, `specs/`, `tools/`, `packages/`, `staging/`) y protección de `Official Games/` en `.gitignore`.
- (Pendiente) Congelación del fallback Slint para concentrar la reconstrucción visual en `danmaku-launcher/`.

### Fixed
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
