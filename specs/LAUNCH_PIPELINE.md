# Contrato Técnico: Pipeline de Ejecución ("Cero Ventanas Extras")

## 1. Regla de "Cero Ventanas Extras"

Al pulsar **Jugar**, el usuario debe pasar directamente del launcher al juego en pantalla completa (o ventana configurada), sin interrupciones visuales. Queda estrictamente prohibido mostrar:
- Ventanas de `custom.exe` o configuradores heredados de Windows.
- Diálogos visibles de inicialización de `wineboot` ("Wine is updating...").
- Consolas `cmd.exe` o ventanas de progreso/auto-actualización de **THCrap**.
- Menús o barras de herramientas del emulador PC-98 (`np2kai`).

---

## 2. Inicialización Silenciosa de Wine (`WINEPREFIX`)

Antes del primer lanzamiento, o si `$XDG_DATA_HOME/touhou-launcher/runtime/pfx/` no existe, el motor inicializa el prefijo en segundo plano sin servidor X/Wayland:

```bash
DISPLAY= WINEDLLOVERRIDES="mscoree,mshtml=" WINEPREFIX="$XDG_DATA_HOME/touhou-launcher/runtime/pfx" wineboot --init
WINEPREFIX="$XDG_DATA_HOME/touhou-launcher/runtime/pfx" wineserver -w
```

- **Bloqueo estricto a 60 FPS:** Se genera `dxvk.conf` en el prefijo/directorio de ejecución con:
  ```ini
  d3d8.maxFrameRate = 60
  d3d9.maxFrameRate = 60
  d3d9.presentInterval = 1
  ```
- **Variables obligatorias:** `WINEDEBUG=-all`, `WINEFSYNC=1`, `WINEESYNC=1`, `PULSE_LATENCY_MSEC=30`.

---

## 3. Cascada de Perfiles Locales de THCrap (Sin Auto-Update)

El árbol de THCrap en `$XDG_DATA_HOME/touhou-launcher/runtime/thcrap/` se mantiene congelado y sin acceso a red al arrancar. Se invoca `thcrap_loader.exe` de forma silenciosa usando perfiles pre-generados según el idioma global:

- **Inglés (`en.js`):**
  ```json
  ["base_tsa", "lang_en", "TouhouKeymap"]
  ```
- **Español (`es.js`):**
  ```json
  ["base_tsa", "lang_en", "lang_es", "TouhouKeymap"]
  ```
  > El perfil `es.js` hereda siempre de `lang_en` para garantizar fallback automático a inglés en textos o entregas sin traducción completa al español.

---

## 4. Comportamiento por Runner (`launch.runner`)

| Runner | Entregas | Resolución / Gamescope | Particularidades |
| :--- | :--- | :--- | :--- |
| `pc98_np2kai` | TH01–TH05 | `640x480` → Pantalla completa FSR/Integer | Arranque directo con imagen de disco/HDI y menú oculto. |
| `wine_thcrap` | TH06–TH20 y spin-offs Danmaku | `640x480` (TH06–TH12 y TH20) / `1280x960` (TH13–TH19) | Usa `d3d8=n,b` en DX8, `vpatch` si `needs_vpatch=true`, y perfil THCrap (`en.js`/`es.js`). |
| `wine_tasofro` | Spin-offs de lucha (TH07.5, TH10.5, TH12.3, TH13.5, TH14.5, TH15.5, TH17.5) | `640x480` (clásicos) / `1280x720` (modernos) | Ejecución directa del binario con `TouhouKeymap.dll` / parches locales sin `thcrap_loader` si no aplica. |

---

## 5. Cierre Limpio y Post-Ejecución

Al terminar el proceso del juego:
1. **Limpieza de procesos:** Ejecutar `wineserver -k` para asegurar que no queden procesos huérfanos (`winedevice.exe`, `services.exe`).
2. **Telemetría:** Registrar la sesión (`game_id`, `play_time_seconds`, `high_score`, `difficulty`, `launched_at`) en `$XDG_DATA_HOME/touhou-launcher/telemetry.db`.
3. **Respaldo de guardados:** Copiar las rutas declaradas en `saves.paths` hacia `$XDG_DATA_HOME/touhou-launcher/saves_backup/<game_id>/`.
