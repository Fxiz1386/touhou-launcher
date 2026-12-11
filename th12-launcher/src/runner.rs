use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::{apply_game_config_in_prefix, GameConfig};
use crate::models::GameDef;

/// THCrap profile names shipped by the thpatch packs. The real files use an
/// underscore (`thpatch_en.js`), while older code only looked for the hyphen
/// variant; that mismatch silently fell back to `keymap.js` and dropped the
/// translation, which showed up as garbled text in TH18.5.
pub fn thcrap_profile_candidates(mode: &str) -> Vec<&'static str> {
    match mode {
        "es" => vec![
            "thpatch_es.js",
            "thpatch-es.js",
            "es.js",
            "thpatch_en.js",
            "thpatch-en.js",
            "en.js",
            "keymap.js",
        ],
        "en" => vec![
            "thpatch_en.js",
            "thpatch-en.js",
            "en.js",
            "thpatch_es.js",
            "thpatch-es.js",
            "es.js",
            "keymap.js",
        ],
        _ => vec![
            "keymap.js",
            "thpatch_en.js",
            "thpatch-en.js",
            "en.js",
            "thpatch_es.js",
            "thpatch-es.js",
            "es.js",
        ],
    }
}

pub fn launch_game(
    game: &GameDef,
    game_dir: &Path,
    pfx_dir: &Path,
    mode: &str,
    config: &GameConfig,
) -> Result<u64, String> {
    // 0. Desviar entregas PC-98 (TH01-TH05 o .hdi) a RetroArch + np2kai antes de tocar Wine/THCrap
    if crate::core::pc98::is_pc98_game(game.id, game_dir) {
        return crate::core::pc98::launch_pc98_game(
            game,
            game_dir,
            config,
            &launch_log_path(pfx_dir, game.id),
        );
    }

    // 1. Ensure the prefix exists first: TH13+ read their config from
    // %APPDATA% inside the prefix, so the profile must be ready before the
    // file is pre-created. This is what suppresses the first-run
    // "select a window mode" prompt.
    ensure_wine_prefix_initialized(pfx_dir);
    ensure_wine_audio_compatibility(pfx_dir);
    apply_game_config_in_prefix(config, game_dir, Some(pfx_dir))?;

    if game.id == "th06" {
        crate::installer::setup_th06_compatibility(game_dir);
    } else if game.id == "th07" {
        crate::installer::setup_th07_compatibility(game_dir);
    } else if game.id == "th08" {
        crate::installer::setup_th08_compatibility(game_dir);
    }
    if game.era.contains("DirectX 8") || needs_d3d8(&game.id) {
        crate::installer::ensure_dx8_compatibility(game_dir);
    }
    let input_shim = if needs_input_shim(&game.id) {
        crate::installer::ensure_input_shim_compatibility(game_dir, &game.id)
    } else {
        false
    };
    // TH10.5/TH12.3 create DirectInput through COM: the shim only loads if
    // the class points to a bare "dinput8.dll" (see ensure_dinput8_com_redirect).
    if input_shim && uses_com_dinput8(&game.id) {
        ensure_dinput8_com_redirect(pfx_dir);
    }
    crate::installer::ensure_thcrap_integrity(game_dir, game.id);

    // 2. Collect Wine execution arguments
    let mut wine_args: Vec<String> = Vec::new();

    let thcrap_loader = if game_dir.join("thcrap/bin/thcrap_loader.exe").exists() {
        Some("thcrap/bin/thcrap_loader.exe")
    } else if game_dir.join("thcrap/thcrap_loader.exe").exists() {
        Some("thcrap/thcrap_loader.exe")
    } else {
        None
    };

    if mode == "config" {
        let config_exe = if game_dir.join(game.custom_exe).exists() {
            game.custom_exe
        } else {
            "custom.exe"
        };
        wine_args.push(config_exe.to_string());
    } else {
        let mut launched_with_thcrap = false;

        if let Some(loader) = thcrap_loader {
            for config_file in thcrap_profile_candidates(mode) {
                if game_dir.join("thcrap/config").join(config_file).exists() {
                    wine_args.push(loader.to_string());
                    wine_args.push(config_file.to_string());
                    wine_args.push(game.id.to_string());
                    launched_with_thcrap = true;
                    break;
                }
            }
        }

        if !launched_with_thcrap {
            if game.id == "th06" {
                if (mode == "en" || mode == "es") && game_dir.join("th06 (thpatch-en).exe").exists() {
                    wine_args.push("th06 (thpatch-en).exe".to_string());
                } else if (mode == "en" || mode == "es") && game_dir.join("th06e.exe").exists() {
                    wine_args.push("th06e.exe".to_string());
                } else if game_dir.join("vpatch.exe").exists() {
                    wine_args.push("vpatch.exe".to_string());
                } else if game_dir.join("東方紅魔郷.exe").exists() {
                    wine_args.push("東方紅魔郷.exe".to_string());
                } else if game_dir.join("th06nc.exe").exists() {
                    wine_args.push("th06nc.exe".to_string());
                } else {
                    wine_args.push("th06.exe".to_string());
                }
            } else {
                let en_exe = format!("{} (thpatch-en).exe", game.id);
                let en_exe_us = format!("{} (thpatch_en).exe", game.id);
                let en_exe_alt = format!("{} (en).exe", game.id);
                if (mode == "en" || mode == "es") && game_dir.join(&en_exe_us).exists() {
                    wine_args.push(en_exe_us);
                } else if (mode == "en" || mode == "es") && game_dir.join(&en_exe).exists() {
                    wine_args.push(en_exe);
                } else if (mode == "en" || mode == "es") && game_dir.join(&en_exe_alt).exists() {
                    wine_args.push(en_exe_alt);
                } else {
                    let chosen_exe = game
                        .main_exes
                        .iter()
                        .find(|exe| game_dir.join(exe).exists())
                        .copied()
                        .unwrap_or(game.main_exes[0]);
                    wine_args.push(chosen_exe.to_string());
                }
            }
        }
    }

    // 3. For fullscreen modes, wrap execution with Gamescope to achieve true fullscreen,
    // avoiding the GNOME top bar and desktop wallpaper while retaining sharp FSR or integer scaling.
    let is_fullscreen = config.display_mode == "fullscreen_fsr" || config.display_mode == "fullscreen_int";
    let gamescope_opt = find_gamescope_bin();
    let wine_path = find_wine_bin();
    let wineserver_path = find_wineserver_bin();
    let wine_str = wine_path.to_string_lossy().to_string();
    let wineserver_str = wineserver_path.to_string_lossy().to_string();

    let (screen_w, screen_h) = detect_screen_resolution();

    let (game_w, game_h) = gamescope_resolution(&game.id);

    // Conserva el código de salida de Wine (`wait $PID`) para el diagnóstico.
    let runner_script = format!(
        r#""{wine}" "$@" & PID=$!; sleep 1.2; while kill -0 $PID 2>/dev/null || pidof -q "東方紅魔郷.exe" "vpatch.exe" "th06.exe" "th06e.exe" "th075.exe" "th105.exe" "th123.exe" "th135.exe" "th145.exe" "th155.exe" "th175.exe" "th12.exe" "th12 (thpatch-en).exe" "th07.exe" "th08.exe" "th09.exe" "th095.exe" "th10.exe" "th11.exe" "th125.exe" "th128.exe" "th13.exe" "th14.exe" "th143.exe" "th15.exe" "th16.exe" "th165.exe" "th17.exe" "th18.exe" "th185.exe" "th19.exe" "th20.exe" "custom.exe"; do sleep 0.5; done; wait $PID 2>/dev/null; RC=$?; "{wineserver}" -w 2>/dev/null || true; "{wineserver}" -k 2>/dev/null || true; exit $RC"#,
        wine = wine_str,
        wineserver = wineserver_str
    );

    let is_dx8 = game.era.contains("DirectX 8") || needs_d3d8(&game.id);
    // Solo cuenta un d3d9.dll que sea DXVK: el prefijo siempre trae el
    // builtin de Wine (WineD3D), y darlo por DXVK dejaba todos los juegos en
    // WineD3D/OpenGL sin el limitador DXVK_FRAME_RATE.
    let has_dxvk = prefix_has_dxvk(pfx_dir);

    // Identidad de la ventana del juego (app_id en Wayland): con el backend
    // SDL de Gamescope cada juego se anuncia como «touhou-<id>», y la GUI deja
    // un touhou-<id>.desktop oculto con su nombre y portada, así el dock
    // muestra el juego en vez de un «gamescope» genérico. El backend Wayland
    // de Gamescope fija siempre app_id="gamescope", por eso no sirve.
    let window_app_id = game_window_app_id(game.id);

    let build_cmd = |gamescope: Option<GamescopeBackend>| -> Command {
        let mut cmd = if let Some(backend) = gamescope {
            let mut gs = Command::new(gamescope_opt.as_ref().expect("gamescope resuelto"));
            if let Some(name) = backend.flag() {
                gs.arg("--backend").arg(name);
            }
            if backend == GamescopeBackend::Sdl {
                gs.env("SDL_VIDEO_WAYLAND_WMCLASS", &window_app_id)
                    .env("SDL_VIDEO_X11_WMCLASS", &window_app_id)
                    .env("SDL_APP_ID", &window_app_id);
            }
            gs.arg("-w")
                .arg(game_w.to_string())
                .arg("-h")
                .arg(game_h.to_string())
                .arg("-W")
                .arg(screen_w.to_string())
                .arg("-H")
                .arg(screen_h.to_string())
                .arg("-f")
                .arg("--force-windows-fullscreen");

            if config.display_mode == "fullscreen_int" {
                gs.arg("-S").arg("integer").arg("-F").arg("nearest");
            } else {
                gs.arg("-S").arg("fit").arg("-F").arg("fsr");
            }

            gs.arg("--").arg("bash").arg("-c").arg(&runner_script).arg("_");
            gs
        } else {
            let mut b = Command::new("bash");
            b.arg("-c").arg(&runner_script).arg("_");
            b
        };
        cmd.args(&wine_args);

        cmd.current_dir(game_dir)
            .env("WINEPREFIX", pfx_dir)
            // Solo errores (err:): sin el ruido de fixme/trace, pero con lo
            // que explica un cierre (DLL faltante, excepción, audio).
            .env("WINEDEBUG", "-all,err+all")
            .env("WINEFSYNC", "1")
            .env("WINEESYNC", "1")
            .env("PULSE_LATENCY_MSEC", "30");
        cmd.env(
            "WINEDLLOVERRIDES",
            build_wine_dll_overrides(is_dx8, has_dxvk, input_shim),
        );
        if is_dx8 || has_dxvk {
            cmd.env("DXVK_FRAME_RATE", "60");
        }
        cmd
    };

    // 3. Fullscreen va dentro de Gamescope (pantalla completa real sin la
    // barra de GNOME). Si Gamescope no puede arrancar en este equipo (GPU,
    // sesión, permisos), el juego se cae al instante: se reintenta una vez
    // sin Gamescope antes de dar el error.
    // Orden de intentos: SDL (icono y nombre del juego) → backend por defecto
    // de Gamescope → sin Gamescope. TOUHOU_GAMESCOPE_BACKEND fija uno concreto.
    let mut gamescope_attempts: Vec<GamescopeBackend> = if is_fullscreen && gamescope_opt.is_some() && mode != "config" {
        gamescope_backend_attempts(std::env::var("TOUHOU_GAMESCOPE_BACKEND").ok().as_deref())
    } else {
        Vec::new()
    };
    gamescope_attempts.reverse(); // se consumen con pop()
    let mut current_backend = gamescope_attempts.pop();
    let log_path = launch_log_path(pfx_dir, game.id);
    let mut log = LaunchLog::create(&log_path, game.id, mode, &config.display_mode);
    let _ = take_stop_request(&log_path); // marca vieja de otra sesión
    // Resumen único de cómo se lanza: sin esto el log no dice si el juego va
    // por DXVK o por WineD3D, que es lo primero que hay que saber ante tirones.
    for line in launch_summary(&LaunchSummary {
        wine_version: wine_version(&wine_path),
        is_dx8,
        has_dxvk,
        dll_overrides: build_wine_dll_overrides(is_dx8, has_dxvk, input_shim),
        gamescope: gamescope_opt.as_ref().map(|p| p.display().to_string()),
        fullscreen: is_fullscreen,
        game_res: (game_w, game_h),
        screen_res: (screen_w, screen_h),
    }) {
        log.note(&line);
    }

    loop {
        log.note(&format!(
            "Lanzando {} (gamescope: {})",
            wine_args.join(" "),
            match current_backend {
                Some(b) => format!("sí, backend {}", b.label()),
                None => "no".to_string(),
            }
        ));
        let mut cmd = build_cmd(current_backend);
        log.attach(&mut cmd);

        let start_time = std::time::Instant::now();
        let mut child = cmd.spawn().map_err(|e| format!("Error ejecutando juego: {}", e))?;
        let status = child.wait().ok();
        let elapsed = start_time.elapsed().as_secs();
        let code = status.and_then(|s| s.code());
        log.note(&format!(
            "Terminó tras {} s (código {})",
            elapsed,
            code.map(|c| c.to_string()).unwrap_or_else(|| "señal".to_string())
        ));

        // El configurador (custom.exe) se cierra rápido a propósito.
        if mode == "config" || !is_early_exit(elapsed) {
            return Ok(elapsed);
        }
        if take_stop_request(&log_path) {
            log.note("Detenido por el usuario.");
            return Ok(elapsed);
        }
        if let Some(failed) = current_backend {
            current_backend = gamescope_attempts.pop();
            match current_backend {
                Some(next) => log.note(&format!(
                    "Cierre inmediato bajo Gamescope (backend {}); se reintenta con el backend {}.",
                    failed.label(),
                    next.label()
                )),
                None => log.note("Cierre inmediato bajo Gamescope; se reintenta sin Gamescope."),
            }
            continue;
        }
        return Err(early_exit_message(game.title, elapsed, code, &log_path));
    }
}

/// Backend de Gamescope en modo anidado (ventana dentro del escritorio).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamescopeBackend {
    /// SDL: respeta el app_id por juego (icono y nombre en el dock).
    Sdl,
    /// El que elija Gamescope (hoy, Wayland en sesiones Wayland).
    Default,
}

impl GamescopeBackend {
    fn flag(self) -> Option<&'static str> {
        match self {
            GamescopeBackend::Sdl => Some("sdl"),
            GamescopeBackend::Default => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            GamescopeBackend::Sdl => "sdl",
            GamescopeBackend::Default => "por defecto",
        }
    }
}

/// Intentos en orden. `override_value` es TOUHOU_GAMESCOPE_BACKEND:
/// «sdl» o «default»/«wayland»/«auto» fijan uno solo; vacío o desconocido,
/// SDL primero y el de Gamescope como respaldo.
pub fn gamescope_backend_attempts(override_value: Option<&str>) -> Vec<GamescopeBackend> {
    match override_value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("sdl") => vec![GamescopeBackend::Sdl],
        Some("default") | Some("wayland") | Some("auto") => vec![GamescopeBackend::Default],
        _ => vec![GamescopeBackend::Sdl, GamescopeBackend::Default],
    }
}

/// app_id de la ventana de un juego; debe coincidir con el .desktop oculto
/// que crea la GUI (electron/game-desktop-entry.cjs).
pub fn game_window_app_id(game_id: &str) -> String {
    let safe: String = game_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    format!("touhou-{}", safe)
}

/// Nested Gamescope resolution. The game itself is configured to true
/// fullscreen first, so this surface must match the title's fullscreen mode:
/// TH10-TH12/TH20 use the 640x480 mode 0, TH13-TH19 use the desktop-sized
/// 1280x960 mode, and the widescreen fighting spin-offs use 1280x720.
/// Gamescope then scales this surface to the monitor (FSR or integer).
/// Un juego que se cierra antes de esto no llegó a jugarse: se trata como
/// fallo de arranque (Wine roto, DLL faltante, Gamescope incompatible…).
pub const EARLY_EXIT_SECS: u64 = 5;

pub fn is_early_exit(elapsed_secs: u64) -> bool {
    elapsed_secs < EARLY_EXIT_SECS
}

/// Marca que deja la GUI al pulsar «Detener» (`<raíz>/logs/.stop-requested`):
/// un cierre rápido pedido por el usuario no es un fallo ni se reintenta.
pub fn stop_marker_path(log_path: &Path) -> PathBuf {
    log_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(".stop-requested")
}

/// Consume la marca de parada; `true` si el usuario pidió detener el juego.
pub fn take_stop_request(log_path: &Path) -> bool {
    std::fs::remove_file(stop_marker_path(log_path)).is_ok()
}

/// Datos de un lanzamiento que se vuelcan al log del juego.
pub struct LaunchSummary {
    pub wine_version: String,
    pub is_dx8: bool,
    pub has_dxvk: bool,
    pub dll_overrides: String,
    pub gamescope: Option<String>,
    pub fullscreen: bool,
    pub game_res: (u32, u32),
    pub screen_res: (u32, u32),
}

/// Líneas del resumen de lanzamiento (función pura para poder probarla).
pub fn launch_summary(s: &LaunchSummary) -> Vec<String> {
    let render = match (s.is_dx8, s.has_dxvk) {
        (true, true) => "Direct3D 8 → d3d8to9 → DXVK (Vulkan)",
        (true, false) => "Direct3D 8 → d3d8to9 → WineD3D (OpenGL). AVISO: sin DXVK de 32 bits; puede ir lento. Usa «Reparar» en Sistema.",
        (false, true) => "DXVK (Vulkan)",
        (false, false) => "WineD3D (OpenGL). AVISO: sin DXVK de 32 bits; puede ir lento. Usa «Reparar» en Sistema.",
    };
    let gamescope = match (&s.gamescope, s.fullscreen) {
        (Some(p), true) => format!("sí ({})", p),
        (None, true) => "no encontrado: pantalla completa sin Gamescope".to_string(),
        (_, false) => "no (modo ventana)".to_string(),
    };
    vec![
        format!("Wine: {}", s.wine_version),
        format!("Render: {}", render),
        format!("WINEDLLOVERRIDES: {}", s.dll_overrides),
        format!(
            "Limitador DXVK_FRAME_RATE: {}",
            if s.is_dx8 || s.has_dxvk { "60" } else { "no" }
        ),
        format!("Gamescope: {}", gamescope),
        format!(
            "Resolución: juego {}x{}, pantalla {}x{}",
            s.game_res.0, s.game_res.1, s.screen_res.0, s.screen_res.1
        ),
    ]
}

/// `wine --version`, o «desconocida» si no responde.
fn wine_version(wine: &Path) -> String {
    Command::new(wine)
        .arg("--version")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "desconocida".to_string())
}

/// `<raíz>/logs/<juego>.log`, junto a `pfx/` (la raíz de datos del launcher).
pub fn launch_log_path(pfx_dir: &Path, game_id: &str) -> PathBuf {
    pfx_dir
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("logs")
        .join(format!("{}.log", game_id))
}

/// Últimas `n` líneas no vacías del log, para mostrarlas en la GUI.
pub fn log_tail(path: &Path, n: usize) -> String {
    let content = std::fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<&str> = content.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

pub fn early_exit_message(title: &str, elapsed: u64, code: Option<i32>, log_path: &Path) -> String {
    let code_txt = match code {
        Some(c) => format!(" (código {})", c),
        None => String::new(),
    };
    format!(
        "{} se cerró a los {} s de abrirse{}. Revisa el diagnóstico del sistema («Sistema») o el log: {}",
        title,
        elapsed,
        code_txt,
        log_path.display()
    )
}

/// `<juego>.log` → `<juego>.prev.log` antes de un lanzamiento nuevo: así el
/// registro de la partida que falló sigue ahí aunque el jugador vuelva a
/// abrir el juego para reproducirlo.
pub fn rotate_previous_log(path: &Path) {
    if path.exists() {
        let _ = std::fs::rename(path, path.with_extension("prev.log"));
    }
}

/// Log por juego: se trunca en cada lanzamiento y recibe stdout/stderr del
/// proceso. Si no se puede crear, el lanzamiento sigue sin log.
pub struct LaunchLog {
    file: Option<std::fs::File>,
}

impl LaunchLog {
    pub fn create(path: &Path, game_id: &str, mode: &str, display: &str) -> Self {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        rotate_previous_log(path);
        let file = std::fs::File::create(path).ok();
        let mut log = LaunchLog { file };
        log.note(&format!(
            "Lanzamiento de {} (modo {}, pantalla {})",
            game_id,
            mode,
            display
        ));
        log
    }

    pub fn note(&mut self, msg: &str) {
        use std::io::Write;
        if let Some(f) = self.file.as_mut() {
            let _ = writeln!(f, "[launcher] {}", msg);
        }
    }

    pub fn attach(&self, cmd: &mut Command) {
        if let Some(f) = self.file.as_ref() {
            if let (Ok(out), Ok(err)) = (f.try_clone(), f.try_clone()) {
                cmd.stdout(out).stderr(err);
            }
        }
    }
}

pub fn gamescope_resolution(game_id: &str) -> (u32, u32) {
    match game_id {
        // PC-98 (TH01-TH05) and classic Windows titles (TH06-TH09.5,
        // TH07.5, TH10.5, TH12.3): native 640x480.
        "th01" | "th02" | "th03" | "th04" | "th05" => (640, 480),
        "th06" | "th07" | "th075" | "th08" | "th09" | "th095" | "th105" | "th123" => (640, 480),
        // TH10/TH11/TH12 fullscreen mode 0 is 640x480. TH10 only knows this
        // mode, so using 1280x960 here was what produced the cornered window.
        "th10" | "th11" | "th12" | "th125" | "th128" => (640, 480),
        // TH13-TH19 fullscreen uses the desktop-sized surface inside Gamescope.
        // TH13's only fullscreen mode is 640x480 (custom.exe, QA 2026-12-06).
        "th13" => (640, 480),
        "th14" | "th15" | "th16" | "th17" | "th18" | "th19" => (1280, 960),
        // TH20 now runs at its native fullscreen 1280x960 mode (mode 2), so the
        // nested Gamescope surface must be 1280x960 instead of 640x480.
        "th20" => (1280, 960),
        // 16:9 widescreen fighting & action spin-offs.
        "th135" | "th145" | "th155" | "th175" => (1280, 720),
        _ => (1280, 960),
    }
}

pub fn ensure_wine_audio_compatibility(pfx_dir: &Path) {
    let user_reg = pfx_dir.join("user.reg");
    if user_reg.exists() {
        if let Ok(content) = std::fs::read_to_string(&user_reg) {
            if !content.contains("[Software\\\\Wine\\\\DirectSound]") {
                let ds_entry = "\n[Software\\\\Wine\\\\DirectSound]\n\"DefaultBitsPerSample\"=dword:00000010\n\"DefaultSampleRate\"=dword:0000ac44\n\"HardwareAcceleration\"=\"Emulation\"\n\"SpeakerConfig\"=dword:00000004\n";
                use std::io::Write;
                if let Ok(mut file) = std::fs::OpenOptions::new().append(true).open(&user_reg) {
                    let _ = file.write_all(ds_entry.as_bytes());
                }
            }
        }
    }
}

pub fn detect_screen_resolution() -> (u32, u32) {
    if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Ok(status) = std::fs::read_to_string(path.join("status")) {
                if status.trim() == "connected" {
                    if let Ok(modes) = std::fs::read_to_string(path.join("modes")) {
                        if let Some(first_mode) = modes.lines().next() {
                            let parts: Vec<&str> = first_mode.split('x').collect();
                            if parts.len() == 2 {
                                if let (Ok(w), Ok(h)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>()) {
                                    return (w, h);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    (1920, 1080)
}

/// Indica si un binario puede cargarse (el enlazador dinámico encuentra todas
/// sus bibliotecas). Un gamescope copiado al AppImage sin sus dependencias
/// (libwlroots, libliftoff, luajit) existe pero falla con exit 127 al ejecutarse,
/// así que comprobar solo `exists()` lo da por válido y tapa al del sistema.
pub fn binary_loads(path: &Path) -> bool {
    use std::process::Stdio;
    match Command::new(path)
        .arg("--help")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(status) => status.code() != Some(127),
        Err(_) => false,
    }
}

/// Resuelve `name` recorriendo `PATH` y devuelve el primer candidato que carga.
fn find_loadable_in_path(name: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    env::split_paths(&path_var)
        .map(|dir| dir.join(name))
        .find(|p| p.is_file() && binary_loads(p))
}

pub fn find_gamescope_bin() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(path) = env::var("GAMESCOPE_BIN") {
        candidates.push(PathBuf::from(path));
    }
    if let Ok(appdir) = env::var("APPDIR") {
        candidates.push(PathBuf::from(appdir).join("usr/bin/gamescope"));
    }
    candidates.push(PathBuf::from("/app/bin/gamescope"));
    if let Ok(exe) = env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("gamescope"));
            candidates.push(parent.join("../bin/gamescope"));
        }
    }
    candidates.push(PathBuf::from("/usr/bin/gamescope"));

    if let Some(found) = candidates.into_iter().find(|p| p.exists() && binary_loads(p)) {
        return Some(found);
    }
    find_loadable_in_path("gamescope")
}

pub fn find_wine_bin() -> PathBuf {
    if let Ok(path) = env::var("WINE_BIN") {
        let p = PathBuf::from(path);
        if p.exists() {
            return p;
        }
    }
    if let Ok(appdir) = env::var("APPDIR") {
        let p = PathBuf::from(appdir).join("usr/bin/wine");
        if p.exists() {
            return p;
        }
    }
    if Path::new("/app/bin/wine").exists() {
        return PathBuf::from("/app/bin/wine");
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(parent) = exe.parent() {
            let p1 = parent.join("wine");
            if p1.exists() {
                return p1;
            }
            let p2 = parent.join("../bin/wine");
            if p2.exists() {
                return p2;
            }
        }
    }
    PathBuf::from("wine")
}

pub fn find_wineserver_bin() -> PathBuf {
    if let Ok(path) = env::var("WINESERVER_BIN") {
        let p = PathBuf::from(path);
        if p.exists() {
            return p;
        }
    }
    if let Ok(appdir) = env::var("APPDIR") {
        let p = PathBuf::from(appdir).join("usr/bin/wineserver");
        if p.exists() {
            return p;
        }
    }
    if Path::new("/app/bin/wineserver").exists() {
        return PathBuf::from("/app/bin/wineserver");
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(parent) = exe.parent() {
            let p1 = parent.join("wineserver");
            if p1.exists() {
                return p1;
            }
            let p2 = parent.join("../bin/wineserver");
            if p2.exists() {
                return p2;
            }
        }
    }
    PathBuf::from("wineserver")
}

/// Titles that import `d3d8.dll` at load time. Without the d3d8→d3d9
/// wrapper they abort before creating a window (`status c0000135`), which is
/// what left TH09.5 showing only vpatch's console.
pub fn needs_d3d8(game_id: &str) -> bool {
    matches!(game_id, "th06" | "th07" | "th075" | "th08" | "th09" | "th095")
}

/// Títulos que reciben el shim de entrada `dinput8.dll`: TH07.5, TH10.5,
/// TH12.3, TH13.5, TH14.5, TH15.5 y TH09. TH09 importa `DirectInput8Create`
/// y no trae THCrap, así que el shim es su única vía para WASD/JKL.
/// TH17.5 no lo usa (solo `GetAsyncKeyState`) y queda fuera.
///
/// QA 2026-12-06: `th105.exe`/`th123.exe` no importan DINPUT8 (crean
/// DirectInput por COM desde ole32), así que hoy el shim no llega a cargarse
/// en ellos; necesitaría exportar `DllGetClassObject`.
pub fn needs_input_shim(game_id: &str) -> bool {
    matches!(
        game_id,
        "th075" | "th105" | "th123" | "th135" | "th145" | "th155" | "th09"
    )
}

pub fn build_wine_dll_overrides(
    is_dx8: bool,
    has_dxvk: bool,
    input_shim: bool,
) -> String {
    let mut parts = vec!["mscoree,mshtml=".to_string()];
    if is_dx8 {
        parts.push("d3d8=n,b".to_string());
    }
    if has_dxvk {
        parts.push("d3d9=n,b".to_string());
    }
    if input_shim {
        parts.push("dinput8=n,b".to_string());
    }
    parts.join(";")
}

/// Qué es una DLL del prefijo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DllKind {
    Missing,
    /// DLL de Wine: llevan la firma «Wine builtin DLL» en el offset 0x40.
    WineBuiltin,
    Dxvk,
    /// Nativa de otro origen (o un módulo de DXVK sin la cadena «dxvk»,
    /// como `d3d10core.dll` de DXVK 2.x).
    Native,
}

const WINE_BUILTIN_SIG: &[u8] = b"Wine builtin DLL";

/// Firma de Wine en su posición fija de la cabecera DOS. Buscarla en todo el
/// archivo daba falsos positivos: el `dxgi.dll` de DXVK contiene ese texto
/// en su código (lo usa para reconocer las DLL de Wine).
pub fn is_wine_builtin_bytes(bytes: &[u8]) -> bool {
    bytes.get(0x40..0x50) == Some(WINE_BUILTIN_SIG)
}

pub fn dll_kind(path: &Path) -> DllKind {
    let Ok(bytes) = std::fs::read(path) else {
        return DllKind::Missing;
    };
    if is_wine_builtin_bytes(&bytes) {
        DllKind::WineBuiltin
    } else if bytes.windows(4).any(|w| w == b"dxvk") {
        DllKind::Dxvk
    } else {
        DllKind::Native
    }
}

/// `true` si el DLL es DXVK (y no el builtin de Wine que ocupa el mismo nombre).
pub fn is_dxvk_dll(path: &Path) -> bool {
    dll_kind(path) == DllKind::Dxvk
}

/// DLL de 32 bits del prefijo: `syswow64` en prefijos de 64 bits/WoW64,
/// `system32` en prefijos puramente de 32 bits.
pub fn prefix_dll32_dir(pfx_dir: &Path) -> PathBuf {
    let syswow64 = pfx_dir.join("drive_c/windows/syswow64");
    if syswow64.exists() {
        syswow64
    } else {
        pfx_dir.join("drive_c/windows/system32")
    }
}

/// Todos los Touhou son de 32 bits: lo que importa es el `d3d9.dll` de 32 bits.
pub fn prefix_has_dxvk(pfx_dir: &Path) -> bool {
    is_dxvk_dll(&prefix_dll32_dir(pfx_dir).join("d3d9.dll"))
}

pub fn ensure_wine_prefix_initialized(pfx_dir: &Path) {
    if !pfx_dir.join("system.reg").exists() {
        let _ = std::fs::create_dir_all(pfx_dir);
        let wine_bin = find_wine_bin();
        let wineserver_bin = find_wineserver_bin();

        let _ = Command::new(&wine_bin)
            .arg("wineboot")
            .arg("--init")
            .env("WINEPREFIX", pfx_dir)
            .env("DISPLAY", "")
            .env("WAYLAND_DISPLAY", "")
            .env("WINEDLLOVERRIDES", "mscoree,mshtml=")
            .env("WINEDEBUG", "-all")
            .output();

        let _ = Command::new(&wineserver_bin)
            .arg("-w")
            .env("WINEPREFIX", pfx_dir)
            .output();
    }

    // DXVK de 32 bits del sistema o del paquete (AppImage/Flatpak exportan
    // DXVK_PATH). Reemplaza el builtin de Wine, pero nunca otra copia de DXVK.
    let dest = prefix_dll32_dir(pfx_dir);
    if dest.exists() {
        let mut dxvk_dirs: Vec<PathBuf> = Vec::new();
        if let Ok(p) = env::var("DXVK_PATH") {
            // x32/ es la estructura de DXVK; la carpeta plana es la de los
            // AppImage ≤ 1.3.0, que copiaban las DLL sin subcarpeta.
            dxvk_dirs.push(PathBuf::from(&p).join("x32"));
            dxvk_dirs.push(PathBuf::from(p));
        }
        for dir in ["/usr/share/dxvk/x32", "/usr/lib/dxvk/x32", "/usr/lib64/dxvk/x32"] {
            dxvk_dirs.push(PathBuf::from(dir));
        }
        if let Some(src_dir) = dxvk_dirs.iter().find(|d| is_dxvk_dll(&d.join("d3d9.dll"))) {
            for dll in ["d3d9.dll", "d3d10core.dll", "d3d11.dll", "dxgi.dll"] {
                let src = src_dir.join(dll);
                let dst = dest.join(dll);
                if src.exists() && !is_dxvk_dll(&dst) {
                    let _ = std::fs::copy(&src, &dst);
                }
            }
        }
    }
}

/// Titles that create DirectInput through COM (`CoCreateInstance` from
/// ole32) instead of importing `DirectInput8Create`. QA 2026-12-06:
/// `th105.exe`/`th123.exe` import ole32 but not DINPUT8.
pub fn uses_com_dinput8(game_id: &str) -> bool {
    matches!(game_id, "th105" | "th123")
}

const DINPUT8_CLSID: &str = "{25E609E4-B259-11CF-BFC7-444553540000}";

/// Registry views a 32-bit game may read the DirectInput8 class from.
const DINPUT8_COM_KEYS: [&str; 2] = [
    "Software\\\\Classes\\\\CLSID\\\\{25E609E4-B259-11CF-BFC7-444553540000}\\\\InprocServer32",
    "Software\\\\Classes\\\\Wow6432Node\\\\CLSID\\\\{25E609E4-B259-11CF-BFC7-444553540000}\\\\InprocServer32",
];

/// Default value of a key in a Wine `system.reg` (keys are written with
/// escaped backslashes, e.g. `Software\\Classes`). `None` if missing.
fn reg_default_value(system_reg: &str, key: &str) -> Option<String> {
    let header = format!("[{}]", key).to_ascii_lowercase();
    let mut lines = system_reg.lines();
    while let Some(line) = lines.next() {
        if !line.to_ascii_lowercase().starts_with(&header) {
            continue;
        }
        for line in lines.by_ref() {
            if line.starts_with('[') || line.trim().is_empty() {
                return None;
            }
            if let Some(value) = line.strip_prefix("@=\"") {
                return Some(value.trim_end_matches('"').replace("\\\\", "\\"));
            }
        }
        return None;
    }
    None
}

/// True when some registry view still loads DirectInput8 from a full path
/// (Wine's default `C:\windows\system32\dinput8.dll`), which bypasses the
/// shim in the game folder.
pub fn dinput8_com_needs_redirect(system_reg: &str) -> bool {
    DINPUT8_COM_KEYS.iter().any(|key| match reg_default_value(system_reg, key) {
        Some(value) => !value.eq_ignore_ascii_case("dinput8.dll"),
        None => false,
    })
}

/// Points the DirectInput8 COM class to a bare `dinput8.dll`, in both the
/// 64-bit and 32-bit registry views. COM then resolves it with the normal
/// DLL search order: the shim when the game folder has one, otherwise the
/// system DLL, so titles without a shim behave exactly as before.
///
/// Idempotent and re-applied on every launch (a Wine update can restore the
/// full path). To undo it, set the value back to
/// `C:\windows\system32\dinput8.dll`.
pub fn ensure_dinput8_com_redirect(pfx_dir: &Path) {
    let Ok(system_reg) = std::fs::read_to_string(pfx_dir.join("system.reg")) else {
        return;
    };
    if !dinput8_com_needs_redirect(&system_reg) {
        return;
    }
    let wine_bin = find_wine_bin();
    for view in ["/reg:64", "/reg:32"] {
        let key = format!("HKLM\\Software\\Classes\\CLSID\\{}\\InprocServer32", DINPUT8_CLSID);
        let result = Command::new(&wine_bin)
            .args(["reg", "add", &key, "/ve", "/d", "dinput8.dll", "/f", view])
            .env("WINEPREFIX", pfx_dir)
            .env("DISPLAY", "")
            .env("WAYLAND_DISPLAY", "")
            .env("WINEDLLOVERRIDES", "mscoree,mshtml=")
            .env("WINEDEBUG", "-all")
            .output();
        match result {
            Ok(out) if out.status.success() => {}
            Ok(out) => eprintln!(
                "Aviso: no se pudo redirigir la clase COM de DirectInput8 ({}): {}",
                view,
                String::from_utf8_lossy(&out.stderr).trim()
            ),
            Err(e) => eprintln!(
                "Aviso: no se pudo ejecutar wine reg ({}): {}",
                view, e
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_log_anterior_se_conserva_como_prev() {
        let dir = std::env::temp_dir().join(format!("rotate-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let log = dir.join("th07.log");
        std::fs::write(&log, "partida que falló").unwrap();
        let _ = LaunchLog::create(&log, "th07", "es", "fullscreen_fsr");
        assert_eq!(std::fs::read_to_string(dir.join("th07.prev.log")).unwrap(), "partida que falló");
        assert!(std::fs::read_to_string(&log).unwrap().contains("Lanzamiento de th07"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_resumen_avisa_cuando_no_hay_dxvk() {
        let base = LaunchSummary {
            wine_version: "wine-11.0".into(),
            is_dx8: true,
            has_dxvk: false,
            dll_overrides: "mscoree,mshtml=;d3d8=n,b".into(),
            gamescope: Some("/usr/bin/gamescope".into()),
            fullscreen: true,
            game_res: (640, 480),
            screen_res: (1920, 1080),
        };
        let lines = launch_summary(&base).join("\n");
        assert!(lines.contains("WineD3D"));
        assert!(lines.contains("AVISO"));
        assert!(lines.contains("Gamescope: sí"));
        let ok = launch_summary(&LaunchSummary { has_dxvk: true, ..base }).join("\n");
        assert!(ok.contains("DXVK (Vulkan)"));
        assert!(!ok.contains("AVISO"));
    }

    /// Cabecera mínima de una DLL builtin de Wine (firma en 0x40).
    fn fake_wine_builtin() -> Vec<u8> {
        let mut b = vec![0u8; 0x60];
        b[..2].copy_from_slice(b"MZ");
        b[0x40..0x50].copy_from_slice(WINE_BUILTIN_SIG);
        b
    }

    #[test]
    fn test_dxgi_de_dxvk_con_el_texto_de_wine_sigue_siendo_dxvk() {
        let dir = std::env::temp_dir().join(format!("dllkind-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // DXVK dxgi real: cabecera DOS normal y el texto en su código.
        let mut dxgi = vec![0u8; 0x60];
        dxgi[..2].copy_from_slice(b"MZ");
        dxgi[0x40..0x50].copy_from_slice(b"\x0e\x1f\xba\x0e\0\xb4\t\xcd!\xb8\x01L\xcd!Th");
        dxgi.extend_from_slice(b"...dxvk::DxgiAdapter... Wine builtin DLL ...");
        std::fs::write(dir.join("dxgi.dll"), &dxgi).unwrap();
        std::fs::write(dir.join("dinput8.dll"), fake_wine_builtin()).unwrap();
        std::fs::write(dir.join("d3d10core.dll"), b"MZ sin cadena").unwrap();
        assert_eq!(dll_kind(&dir.join("dxgi.dll")), DllKind::Dxvk);
        assert_eq!(dll_kind(&dir.join("dinput8.dll")), DllKind::WineBuiltin);
        assert_eq!(dll_kind(&dir.join("d3d10core.dll")), DllKind::Native);
        assert_eq!(dll_kind(&dir.join("no.dll")), DllKind::Missing);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_detecta_dxvk_real_y_no_el_builtin_de_wine() {
        let dir = std::env::temp_dir().join(format!("dxvk-detect-{}", std::process::id()));
        let wow = dir.join("drive_c/windows/syswow64");
        std::fs::create_dir_all(&wow).unwrap();
        std::fs::create_dir_all(dir.join("drive_c/windows/system32")).unwrap();

        std::fs::write(wow.join("d3d9.dll"), fake_wine_builtin()).unwrap();
        assert!(!prefix_has_dxvk(&dir), "el builtin de Wine no es DXVK");

        std::fs::write(wow.join("d3d9.dll"), b"MZ...dxvk-d3d9 v3.2...").unwrap();
        assert!(prefix_has_dxvk(&dir));

        // Un DXVK de 64 bits en system32 no cuenta: los juegos son de 32 bits.
        std::fs::write(wow.join("d3d9.dll"), fake_wine_builtin()).unwrap();
        std::fs::write(dir.join("drive_c/windows/system32/d3d9.dll"), b"dxvk").unwrap();
        assert!(!prefix_has_dxvk(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_cierre_inmediato_umbral() {
        assert!(is_early_exit(0));
        assert!(is_early_exit(EARLY_EXIT_SECS - 1));
        assert!(!is_early_exit(EARLY_EXIT_SECS));
    }

    #[test]
    fn test_log_por_juego_junto_al_prefijo() {
        assert_eq!(
            launch_log_path(Path::new("/datos/touhou/pfx"), "th10"),
            PathBuf::from("/datos/touhou/logs/th10.log")
        );
    }

    #[test]
    fn test_launch_log_captura_salida_y_cola() {
        let dir = std::env::temp_dir().join(format!("launchlog-{}", std::process::id()));
        let path = dir.join("logs/th99.log");
        let mut log = LaunchLog::create(&path, "th99", "en", "window_960");
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg("echo salida; echo err:module:falta >&2");
        log.attach(&mut cmd);
        cmd.status().unwrap();
        log.note("fin");

        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("Lanzamiento de th99"));
        assert!(content.contains("salida"));
        assert!(content.contains("err:module:falta"));
        assert_eq!(log_tail(&path, 2), "err:module:falta\n[launcher] fin");

        // Cada lanzamiento empieza un log limpio.
        LaunchLog::create(&path, "th99", "en", "window_960");
        assert!(!std::fs::read_to_string(&path).unwrap().contains("salida"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_mensaje_de_cierre_inmediato() {
        let msg = early_exit_message("Touhou 10", 1, Some(53), Path::new("/x/logs/th10.log"));
        assert!(msg.contains("Touhou 10 se cerró a los 1 s"));
        assert!(msg.contains("código 53"));
        assert!(msg.contains("/x/logs/th10.log"));
    }

    #[test]
    fn test_binary_loads_distingue_binario_roto() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("binloads-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ok = dir.join("ok");
        let broken = dir.join("broken");
        // exit 127 = el enlazador dinámico no encontró una biblioteca.
        std::fs::write(&ok, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::write(&broken, "#!/bin/sh\nexit 127\n").unwrap();
        for p in [&ok, &broken] {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
            // Otro test en paralelo puede hacer fork() justo cuando el
            // script aún está abierto para escritura y heredar ese
            // descriptor: exec falla con ETXTBSY (26) un instante. Se espera
            // a que se pueda ejecutar para que el test no sea intermitente.
            for _ in 0..100 {
                match Command::new(p).status() {
                    Err(e) if e.raw_os_error() == Some(26) => {
                        std::thread::sleep(std::time::Duration::from_millis(10))
                    }
                    _ => break,
                }
            }
        }
        assert!(binary_loads(&ok));
        assert!(!binary_loads(&broken));
        assert!(!binary_loads(&dir.join("no-existe")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_gamescope_backend_attempts() {
        assert_eq!(
            gamescope_backend_attempts(None),
            vec![GamescopeBackend::Sdl, GamescopeBackend::Default]
        );
        assert_eq!(gamescope_backend_attempts(Some("SDL")), vec![GamescopeBackend::Sdl]);
        assert_eq!(gamescope_backend_attempts(Some("wayland")), vec![GamescopeBackend::Default]);
        assert_eq!(
            gamescope_backend_attempts(Some("otro")),
            vec![GamescopeBackend::Sdl, GamescopeBackend::Default]
        );
    }

    #[test]
    fn test_game_window_app_id() {
        assert_eq!(game_window_app_id("th13"), "touhou-th13");
        assert_eq!(game_window_app_id("th075"), "touhou-th075");
        assert_eq!(game_window_app_id("TH07.5/../x"), "touhou-th075x");
    }

    #[test]
    fn test_gamescope_resolution_per_title() {
        // TH10 has no 1280x960 mode; it must be nested at its 640x480
        // fullscreen size so Gamescope does the upscale.
        assert_eq!(gamescope_resolution("th10"), (640, 480));
        assert_eq!(gamescope_resolution("th11"), (640, 480));
        assert_eq!(gamescope_resolution("th12"), (640, 480));
        assert_eq!(gamescope_resolution("th13"), (640, 480));
        assert_eq!(gamescope_resolution("th18"), (1280, 960));
        assert_eq!(gamescope_resolution("th19"), (1280, 960));
        assert_eq!(gamescope_resolution("th20"), (1280, 960));
        assert_eq!(gamescope_resolution("th135"), (1280, 720));
        assert_eq!(gamescope_resolution("th06"), (640, 480));
        assert_eq!(gamescope_resolution("th095"), (640, 480));
    }

    #[test]
    fn test_thcrap_profile_candidates_prefer_real_thpatch_names() {
        let en = thcrap_profile_candidates("en");
        assert_eq!(en.first(), Some(&"thpatch_en.js"));
        assert!(en.iter().position(|p| *p == "thpatch_en.js") < en.iter().position(|p| *p == "keymap.js"));

        let es = thcrap_profile_candidates("es");
        assert_eq!(es.first(), Some(&"thpatch_es.js"));
        assert!(es.contains(&"thpatch_en.js"), "es falls back to en");

        let default = thcrap_profile_candidates("default");
        assert_eq!(default.first(), Some(&"keymap.js"));
    }

    #[test]
    fn test_d3d8_titles_include_th095() {
        assert!(needs_d3d8("th06"));
        assert!(needs_d3d8("th07"));
        assert!(needs_d3d8("th08"));
        assert!(needs_d3d8("th09"));
        assert!(needs_d3d8("th095"));
        assert!(!needs_d3d8("th10"));
        assert!(!needs_d3d8("th13"));
    }

    const SYSTEM_REG_SAMPLE: &str = "WINE REGISTRY Version 2\n\
\n\
[Software\\\\Classes\\\\CLSID\\\\{25E609E4-B259-11CF-BFC7-444553540000}\\\\InprocServer32] 1796189038\n\
#time=1dd821d5516c6c2\n\
@=\"C:\\\\windows\\\\system32\\\\dinput8.dll\"\n\
\"ThreadingModel\"=\"Both\"\n\
\n\
[Software\\\\Classes\\\\Wow6432Node\\\\CLSID\\\\{25E609E4-B259-11CF-BFC7-444553540000}\\\\InprocServer32] 1796189045\n\
#time=1dd821d5913e818\n\
@=\"C:\\\\windows\\\\system32\\\\dinput8.dll\"\n\
\"ThreadingModel\"=\"Both\"\n\
\n";

    #[test]
    fn test_dinput8_com_redirect_detection() {
        assert_eq!(
            reg_default_value(SYSTEM_REG_SAMPLE, DINPUT8_COM_KEYS[1]).as_deref(),
            Some("C:\\windows\\system32\\dinput8.dll")
        );
        assert!(dinput8_com_needs_redirect(SYSTEM_REG_SAMPLE));

        let redirected = SYSTEM_REG_SAMPLE.replace(
            "@=\"C:\\\\windows\\\\system32\\\\dinput8.dll\"",
            "@=\"dinput8.dll\"",
        );
        assert!(!dinput8_com_needs_redirect(&redirected));

        // Only one view redirected: still needs the other one.
        let half = SYSTEM_REG_SAMPLE.replacen(
            "@=\"C:\\\\windows\\\\system32\\\\dinput8.dll\"",
            "@=\"dinput8.dll\"",
            1,
        );
        assert!(dinput8_com_needs_redirect(&half));

        // Unregistered class: nothing to fix.
        assert!(!dinput8_com_needs_redirect("WINE REGISTRY Version 2\n"));

        assert!(uses_com_dinput8("th105") && uses_com_dinput8("th123"));
        assert!(!uses_com_dinput8("th135") && !uses_com_dinput8("th09"));
    }

    #[test]
    fn test_input_shim_titles_are_scoped_to_dinput8_games() {
        for game in ["th075", "th105", "th123", "th135", "th145", "th155", "th09"] {
            assert!(needs_input_shim(game), "{game} must use the input shim");
        }
        for game in ["th175", "th06", "th12", "th185", "th19", "th20"] {
            assert!(!needs_input_shim(game), "{game} must not use the input shim");
        }
    }

    #[test]
    fn test_wine_dll_overrides_for_th06() {
        assert_eq!(
            build_wine_dll_overrides(true, false, false),
            "mscoree,mshtml=;d3d8=n,b"
        );
        assert_eq!(
            build_wine_dll_overrides(true, true, false),
            "mscoree,mshtml=;d3d8=n,b;d3d9=n,b"
        );
        assert_eq!(
            build_wine_dll_overrides(false, true, false),
            "mscoree,mshtml=;d3d9=n,b"
        );
        assert_eq!(
            build_wine_dll_overrides(false, false, true),
            "mscoree,mshtml=;dinput8=n,b"
        );
        assert_eq!(
            build_wine_dll_overrides(true, true, true),
            "mscoree,mshtml=;d3d8=n,b;d3d9=n,b;dinput8=n,b"
        );
    }
}
