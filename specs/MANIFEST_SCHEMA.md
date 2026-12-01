# Contrato Técnico: `manifest.json` y Anatomía de Paquetes `.tar.zst`

## 1. Rutas Persistentes en Runtime (XDG)

Toda escritura en tiempo de ejecución ocurre exclusivamente bajo `$XDG_DATA_HOME/touhou-launcher/` (por defecto `~/.local/share/touhou-launcher/`). El bundle del launcher (AppImage / Flatpak) es inmutable.

```text
$XDG_DATA_HOME/touhou-launcher/
├── config.json                  # Preferencias globales (idioma, URL de manifiesto, modo gráfico)
├── telemetry.db                 # Base de datos SQLite (tabla play_stats, modo WAL)
├── manifests/
│   └── catalog.cache.json       # Caché offline del último manifest.json válido
├── runtime/
│   ├── pfx/                     # WINEPREFIX unificado y pre-inicializado silenciosamente
│   ├── pc98/                    # BIOS/NVRAM y configuración del emulador PC-98 (np2kai)
│   └── thcrap/                  # Árbol congelado de THCrap (sin auto-update) + TouhouKeymap.dll
├── games/
│   └── <game_id>/               # Contenido extraído de files/ y defaults/
└── saves_backup/
    └── <game_id>/               # Respaldos automáticos de saves.paths al cerrar/desinstalar
```

---

## 2. Esquema de `manifest.json` (`schema_version: 1`)

```json
{
  "schema_version": 1,
  "updated_at": "2026-12-01T00:00:00Z",
  "assets_base_url": "https://example.com/touhou/assets",
  "games": [
    {
      "id": "th12",
      "number": "12",
      "era": "modern_win",
      "category": "mainline",
      "title_en": "Touhou 12: Undefined Fantastic Object",
      "title_es": "Touhou 12: Objeto Fantástico Indefinido",
      "release_year": 2009,
      "package": {
        "version": "1.0.0",
        "filename": "th12-clean-v1.0.0.tar.zst",
        "url": "https://example.com/touhou/packages/th12-clean-v1.0.0.tar.zst",
        "size_bytes": 412000000,
        "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
      },
      "launch": {
        "runner": "wine_thcrap",
        "executable": "th12.exe",
        "working_dir": ".",
        "resolution": "1280x960",
        "gamescope_args": ["-f", "--force-windows-fullscreen", "-S", "fit", "-F", "fsr"],
        "dll_overrides": "",
        "needs_vpatch": false,
        "keymap_profile": "standard"
      },
      "i18n": {
        "en_supported": true,
        "es_supported": true,
        "thcrap_game_id": "th12"
      },
      "saves": {
        "paths": ["scoreth12.dat", "replay/"]
      }
    }
  ]
}
```

### Enums Estrictos

- `era`:
  - `"pc98"`
  - `"classic_dx8"`
  - `"modern_win"`
  - `"spinoff_danmaku"`
  - `"spinoff_fighter"`
- `category`:
  - `"mainline"`
  - `"spinoff_danmaku"`
  - `"spinoff_fighter"`
- `launch.runner`:
  - `"pc98_np2kai"`
  - `"wine_thcrap"`
  - `"wine_tasofro"`

---

## 3. Anatomía Interna de cada `.tar.zst`

Cada paquete `<game_id>-clean-v<version>.tar.zst` debe contener exactamente esta estructura en su raíz:

```text
<game_id>-clean-v<version>.tar.zst
├── package.json        # Metadatos de empaquetado (id, version, executable, built_at, files_count)
├── files/              # Archivos limpios del juego (sin Thumbs.db, .DS_Store, logs, etc.)
└── defaults/           # (Opcional) Configuración dorada inicial (ej. th12.cfg, vpatch.ini)
```

### Política de Instalación y Preservación (`defaults/` y `saves.paths`)

1. **Verificación previa:** Validar `size_bytes` y `sha256` antes de extraer.
2. **Extracción de `files/`:** Se extrae hacia `$XDG_DATA_HOME/touhou-launcher/games/<game_id>/`.
3. **Política de `defaults/`:** Los archivos dentro de `defaults/` se copian al directorio del juego **únicamente si no existen previamente** en destino. Nunca se sobrescribe la configuración personalizada del usuario.
4. **Política de `saves.paths`:** Durante actualizaciones o reinstalaciones, las rutas listadas en `saves.paths` se respaldan en `saves_backup/<game_id>/` y **jamás se sobrescriben** si ya existen en el directorio del juego.
