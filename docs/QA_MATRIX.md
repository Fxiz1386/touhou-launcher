# Matriz de Certificación QA — Catálogo Completo (33 Entregas)

**Leyenda de estados:** `⬜` Pendiente | `🟡` Con incidencias | `✅` Certificado | `➖` No aplica  
**Progreso global:** `9 / 33` certificados  
**Inventario local:** `33 / 33` juegos extraídos en `staging/` y enlazados en `games/` (24 pendientes de prueba manual).

---

## Bloque 1: Era PC-98 (5 entregas)
*Runner: `pc98_np2kai` · Objetivo: arranque directo sin menú de emulador, aspecto 4:3, guardado `.hdi` persistente.*

| ID | Título | 0 Popups | 60 FPS / Fullscreen | Controles | EN | ES | Golden CFG | `.tar.zst` | Notas |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `th01` | Highly Responsive to Prayers | ✅ | ✅ | ✅ | ✅ | ➖ | ✅ | ✅ | PC-98 .hdi EN + np2kai dual-input |
| `th02` | Story of Eastern Wonderland | ✅ | ✅ | ✅ | ✅ | ➖ | ✅ | ✅ | PC-98 .hdi EN + perfil PC-9821 40x + np2kai dual-input |
| `th03` | Phantasmagoria of Dim.Dream | ✅ | ✅ | ✅ | ✅ | ➖ | ✅ | ✅ | PC-98 .hdi EN + perfil PC-9821 40x + np2kai dual-input |
| `th04` | Lotus Land Story | ✅ | ✅ | ✅ | ✅ | ➖ | ✅ | ✅ | PC-98 .hdi EN + perfil PC-9821 40x + np2kai dual-input |
| `th05` | Mystic Square | ✅ | ✅ | ✅ | ✅ | ➖ | ✅ | ✅ | PC-98 .hdi EN + perfil PC-9821 40x + np2kai dual-input |

---

## Bloque 2: Era Clásica Windows / DX8 (4 entregas)
*Runner: `wine_thcrap` · Objetivo: `d3d8to9` (`d3d8=n,b`), Gamescope `640x480` + `--force-windows-fullscreen`, `vpatch` a 60 FPS.*

| ID | Título | 0 Popups | 60 FPS / Fullscreen | Controles | EN | ES | Golden CFG | `.tar.zst` | Notas |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `th06` | Embodiment of Scarlet Devil | ✅ | ✅ | ✅ | ✅ | ➖ | ✅ | ✅ | d3d8to9 + vpatch + THCrap offline EN |
| `th07` | Perfect Cherry Blossom | ✅ | ✅ | ✅ | ✅ | ➖ | ✅ | ✅ | d3d8to9 + vpatch + THCrap EN congelado sin updates/popups |
| `th08` | Imperishable Night | ✅ | ✅ | ✅ | ✅ | ➖ | ✅ | ✅ | d3d8to9 + vpatch + THCrap EN congelado sin updates/popups |
| `th09` | Phantasmagoria of Flower View | ✅ | ✅ | ✅ | ✅ | ➖ | ✅ | ✅ | vpatch + `th09e.exe` EN (sin thcrap); tecla `U` (Carga) validada |

---

## Bloque 3: Era Moderna Windows (11 entregas)
*Runner: `wine_thcrap` · Objetivo: DXVK a 60 FPS, Gamescope `1280x960` / `1280x720`, `.cfg` parcheado sin `custom.exe`.*  
*Inventario: 11/11 extraídos en `staging/`; pendientes de certificación manual.*

| ID | Título | 0 Popups | 60 FPS / Fullscreen | Controles | EN | ES | Golden CFG | `.tar.zst` | Notas |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `th10` | Mountain of Faith | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | |
| `th11` | Subterranean Animism | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | |
| `th12` | Undefined Fantastic Object | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Título base de referencia |
| `th13` | Ten Desires | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Validar tecla `U` (Trance) |
| `th14` | Double Dealing Character | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | |
| `th15` | Legacy of Lunatic Kingdom | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | |
| `th16` | Hidden Star in Four Seasons | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | |
| `th17` | Wily Beast and Weakest Creature | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | |
| `th18` | Unconnected Marketeers | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Revisar estructura `.cfg` |
| `th19` | Unfinished Dream of All Living Ghost | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Validar tecla `U` (Carga) |
| `th20` | Fossilized Wonders | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Verificar cobertura EN/ES en THCrap |

---

## Bloque 4: Spin-offs Danmaku (6 entregas)
*Runner: `wine_thcrap` · Objetivo: comprobar nombres de `.exe`/`.cfg` no estándar y teclas especiales.*  
*Inventario: 6/6 extraídos en `staging/`; pendientes de certificación manual.*

| ID | Título | 0 Popups | 60 FPS / Fullscreen | Controles | EN | ES | Golden CFG | `.tar.zst` | Notas |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `th095` | Shoot the Bullet (TH09.5) | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Mecánica de cámara |
| `th125` | Double Spoiler (TH12.5) | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Mecánica de cámara |
| `th128` | Fairy Wars (TH12.8) | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Mecánica de congelar |
| `th143` | Impossible Spell Card (TH14.3) | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Ítems especiales |
| `th165` | Violet Detector (TH16.5) | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Mecánica de cámara |
| `th185` | 100th Black Market (TH18.5) | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Cartas / mercado |

---

## Bloque 5: Spin-offs de Lucha / Twilight Frontier (7 entregas)
*Runner: `wine_tasofro` · Objetivo: configuración `.ini` propia, resolución panorámica `1280x720`, controles de pelea y parches de idioma específicos.*  
*Inventario: 7/7 extraídos en `staging/`; pendientes de certificación manual.*

| ID | Título | 0 Popups | 60 FPS / Fullscreen | Controles | EN | ES | Golden CFG | `.tar.zst` | Notas |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `th075` | Immaterial and Missing Power (TH07.5) | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Motor Tasofro antiguo |
| `th105` | Scarlet Weather Rhapsody (TH10.5) | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | |
| `th123` | Touhou Hisoutensoku (TH12.3) | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Link opcional con perfiles TH10.5 |
| `th135` | Hopeless Masquerade (TH13.5) | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | |
| `th145` | Urban Legend in Limbo (TH14.5) | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | |
| `th155` | Antinomy of Common Flowers (TH15.5) | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | |
| `th175` | Sunken Fossil World (TH17.5) | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Acción/plataformas 2D Tasofro |
