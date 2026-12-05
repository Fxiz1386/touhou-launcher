# Publicar una release

Esta guía cubre la release del launcher (AppImage + manifiesto de
actualización). **Los juegos no se suben**: `games/`, `staging/`, `packages/`,
`pfx/`, `music/` y `Official Games/` son datos locales/copyright y están
ignorados por git. La release solo lleva el AppImage del launcher y
`latest.json`.

## Requisitos

- Linux con las dependencias de `packaging/appimage/build-appimage.sh`
  (Rust, Node/npm, `cargo`, herramientas AppImage) para construir.
- `jq`, `curl`, `git`, `sha256sum` y `stat`.
- Un token de GitHub con permiso de escritura sobre el repositorio
  (`contents: write`; para tokens clásicos, scope `repo`). Se lee de
  `GITHUB_TOKEN` o `GH_TOKEN`; nunca se pasa como argumento.
- Repo por defecto: `Fxiz1386/touhou-launcher`. Se puede cambiar con
  `GITHUB_REPO=owner/repo`; úsalo también al generar el manifiesto para que la
  URL de descarga apunte al repo correcto.

El token debe estar exportado solo en la sesión que publica:

```bash
export GITHUB_TOKEN='...'
```

## 1. Preparar la versión

1. Sube la versión en `danmaku-launcher/package.json` (`version`). Para la
   release v1.1.0 ya está en `1.1.0`.
2. Actualiza `CHANGELOG.md` (bajo `## [Unreleased]`) y `docs/PROGRESO.md`.
3. Verifica la GUI:

```bash
cd danmaku-launcher
npm run test:electron
npm run lint
npm run build
cd ..
```

## 2. Construir y generar el manifiesto

```bash
tools/build-release.sh
```

Esto ejecuta `packaging/appimage/build-appimage.sh`, verifica
`dist/TouhouLauncher-x86_64.AppImage`, calcula `size_bytes` y `sha256`, y
escribe `dist/latest.json` y `dist/TouhouLauncher-x86_64.AppImage.sha256`.
El tag por defecto es `v<versión>`; para un tag distinto:

```bash
tools/build-release.sh --tag v1.1.0
```

Si ya tienes el AppImage en `dist/` y solo quieres regenerar el manifiesto:

```bash
tools/build-release.sh --no-build --tag v1.1.0
```

Las notas de `latest.json` salen de `RELEASE_NOTES.md` (raíz del repo) o
`docs/RELEASE_NOTES.md` si existen; también puedes indicar otro archivo:

```bash
RELEASE_NOTES_FILE=/ruta/a/notas.md tools/build-release.sh
```

Revisa el manifiesto antes de publicar:

```bash
jq . dist/latest.json
```

## 3. Simular la publicación (sin red)

```bash
tools/publish-release.sh --dry-run --tag v1.1.0
```

`--dry-run` valida los archivos locales, imprime el plan (buscar/crear la
release y subir/reemplazar los assets) y sale sin hacer peticiones de red ni
cambios. No requiere token.

## 4. Publicar

```bash
export GITHUB_TOKEN='...'
tools/publish-release.sh --tag v1.1.0
```

El script:

1. Busca la release por tag; si no existe, la crea con
   `tag_name`, `name`, `body` (desde `latest.json.notes`), `draft:false` y
   `prerelease:false`. Si existe, la reutiliza.
2. Borra los assets `TouhouLauncher-x86_64.AppImage` y `latest.json` que ya
   existan y los vuelve a subir.
3. Verifica que ambos assets existan, que el tamaño remoto coincida y que el
   `latest.json` descargado declare el mismo SHA-256 y tamaño que el AppImage.

El token se guarda en un archivo de configuración temporal de curl con
permisos `600` y se borra con `trap`; no aparece en `ps` ni en la salida.

Comprobación manual opcional:

```bash
curl -fsSL https://github.com/Fxiz1386/touhou-launcher/releases/latest/download/latest.json | jq .
```

La release queda como "latest" si es la más reciente y no es prererelease.
GitHub/CDN puede tardar unos minutos en servir el manifiesto nuevo.

## 5. Probar la actualización con un AppImage viejo

Necesitas conservar un AppImage de una versión anterior (por ejemplo, copia el
v1.0.0 antes de publicar). El actualizador solo se activa cuando corre desde un
AppImage real (`APPIMAGE` definido) y compara la versión del paquete con
`latest.json`.

1. Guarda el AppImage viejo con otro nombre y permisos de ejecución:

   ```bash
   cp TouhouLauncher-x86_64.AppImage /tmp/TouhouLauncher-v1.0.0.AppImage
   chmod +x /tmp/TouhouLauncher-v1.0.0.AppImage
   ```

2. Ejecútalo. Si la release publicada es más nueva, debe aparecer la franja de
   actualización; pulsa actualizar y espera la descarga/verificación.

   ```bash
   /tmp/TouhouLauncher-v1.0.0.AppImage
   ```

3. Comprueba que la versión mostrada es la nueva y que quedó el respaldo
   `/tmp/TouhouLauncher-v1.0.0.AppImage.previous` junto al archivo actualizado.
   Si algo falla, el actualizador restaura el AppImage original.

Probar contra una release de ensayo sin tocar `latest`: publica con
`--tag v1.1.0-rc.1` y apunta el manifiesto del AppImage viejo a ese tag:

```bash
TOUHOU_UPDATE_MANIFEST_URL='https://github.com/Fxiz1386/touhou-launcher/releases/download/v1.1.0-rc.1/latest.json' \
  /tmp/TouhouLauncher-v1.0.0.AppImage
```

Para desactivar comprobaciones de red durante una prueba:

```bash
TOUHOU_UPDATE_OFFLINE=1 /tmp/TouhouLauncher-v1.0.0.AppImage
```

## 6. Revertir o borrar una release

- **Volver al AppImage anterior en tu máquina:** cierra el launcher y restaura
  el respaldo que dejó el actualizador (ajusta la ruta al AppImage que usaste):

  ```bash
  mv /tmp/TouhouLauncher-v1.0.0.AppImage.previous /tmp/TouhouLauncher-v1.0.0.AppImage
  chmod +x /tmp/TouhouLauncher-v1.0.0.AppImage
  ```

- **Borrar la release y su tag con GitHub CLI:**

  ```bash
  export GH_TOKEN='...'
  gh release delete v1.1.0 --cleanup-tag
  ```

- **Borrar la release con la API** (equivalente, sin `gh`): usa un archivo de
  configuración temporal de curl para no exponer el token en `ps`. El `id` de
  la release se obtiene de la API:

  ```bash
  umask 077
  curl_config="$(mktemp)"
  printf 'header = "Authorization: Bearer %s"\n' "$GITHUB_TOKEN" > "$curl_config"
  release_id="$(curl --config "$curl_config" -fsSL \
    https://api.github.com/repos/Fxiz1386/touhou-launcher/releases/tags/v1.1.0 \
    | jq -r .id)"
  curl --config "$curl_config" -fsSL -X DELETE \
    "https://api.github.com/repos/Fxiz1386/touhou-launcher/releases/$release_id"
  rm -f "$curl_config"
  ```

  También puedes borrarla desde la interfaz de GitHub (Release → Delete). Si
  borras solo los assets, la release queda vacía; si necesitas republicar,
  vuelve a ejecutar `tools/publish-release.sh`.

- **Volver a publicar una versión anterior:** sube de nuevo su AppImage y su
  `latest.json` con `--tag`, o crea manualmente la release con esos dos assets.
  Recuerda que `latest.json` debe declarar la versión y el SHA-256 del AppImage
  que estás publicando; el script lo valida antes de subir.
