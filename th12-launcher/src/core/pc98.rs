use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::GameConfig;
use crate::models::GameDef;
use crate::runner::{detect_screen_resolution, find_gamescope_bin};

/// Determina si el juego corresponde a la era PC-98 (`th01`..=`th05` o contiene un `.hdi`).
pub fn is_pc98_game(game_id: &str, game_dir: &Path) -> bool {
    matches!(game_id, "th01" | "th02" | "th03" | "th04" | "th05")
        || find_hdi_file(game_dir).is_some()
}

/// Busca el primer archivo `.hdi` dentro del directorio del juego.
pub fn find_hdi_file(game_dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(game_dir).ok()?;
    let mut candidates: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("hdi"))
                    .unwrap_or(false)
        })
        .collect();
    candidates.sort();
    candidates.into_iter().next()
}

/// Resuelve `$XDG_DATA_HOME/touhou-launcher/runtime/pc98`.
pub fn resolve_pc98_runtime_dir() -> PathBuf {
    let base = if let Ok(xdg) = env::var("XDG_DATA_HOME") {
        PathBuf::from(xdg).join("touhou-launcher")
    } else if let Ok(home) = env::var("HOME") {
        PathBuf::from(home).join(".local/share/touhou-launcher")
    } else {
        PathBuf::from("data")
    };
    base.join("runtime/pc98")
}

/// Localiza un ejecutable en `PATH` usando `command -v` (builtin del shell).
fn which_binary(name: &str) -> Option<PathBuf> {
    let output = Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {}", name))
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}

/// Resuelve el binario de RetroArch.
///
/// Orden de preferencia:
/// 1. `RETROARCH_BIN` (lo exporta el AppRun con la ruta dentro del AppDir).
/// 2. `${APPDIR}/usr/bin/retroarch` (bundle AppImage).
/// 3. `command -v retroarch` (`PATH`).
/// 4. `/usr/bin/retroarch`.
pub fn find_retroarch_bin() -> Option<PathBuf> {
    // Un RetroArch copiado sin sus bibliotecas (Qt6, mbedtls, libass…) existe
    // pero no arranca (exit 127): solo se acepta un binario que cargue.
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(bin) = env::var("RETROARCH_BIN") {
        if !bin.trim().is_empty() {
            candidates.push(PathBuf::from(bin));
        }
    }
    if let Ok(appdir) = env::var("APPDIR") {
        candidates.push(PathBuf::from(appdir).join("usr/bin/retroarch"));
    }
    if let Some(path) = which_binary("retroarch") {
        candidates.push(path);
    }
    candidates.push(PathBuf::from("/usr/bin/retroarch"));

    candidates
        .into_iter()
        .find(|p| p.is_file() && crate::runner::binary_loads(p))
}

/// Busca el core `np2kai_libretro.so`.
///
/// Orden de preferencia:
/// 1. `RETROARCH_CORE` (lo exporta el AppRun con la ruta dentro del AppDir).
/// 2. `${APPDIR}/usr/share/libretro/cores/np2kai_libretro.so` (bundle AppImage).
/// 3. `runtime_dir/cores/np2kai_libretro.so` (runtime del usuario).
/// 4. Rutas estándar del sistema y `~/.config/retroarch/cores`.
pub fn find_np2kai_core(runtime_dir: &Path) -> Option<PathBuf> {
    if let Ok(core) = env::var("RETROARCH_CORE") {
        let path = PathBuf::from(core);
        if path.is_file() {
            return Some(path);
        }
    }

    if let Ok(appdir) = env::var("APPDIR") {
        let bundled = PathBuf::from(appdir).join("usr/share/libretro/cores/np2kai_libretro.so");
        if bundled.is_file() {
            return Some(bundled);
        }
    }

    let mut candidates = vec![
        runtime_dir.join("cores/np2kai_libretro.so"),
        PathBuf::from("/usr/lib/libretro/np2kai_libretro.so"),
        PathBuf::from("/usr/lib64/libretro/np2kai_libretro.so"),
    ];
    if let Ok(home) = env::var("HOME") {
        candidates.push(PathBuf::from(home).join(".config/retroarch/cores/np2kai_libretro.so"));
    }
    candidates.into_iter().find(|p| p.exists())
}

/// Genera el contenido de `retroarch-pc98.cfg` con pantalla completa 4:3, cero popups y controles modernos sin pisar `Esc`.
pub fn build_retroarch_cfg(system_dir: &Path, core_options_path: &Path) -> String {
    format!(
        r#"video_fullscreen = "true"
aspect_ratio_index = "0"
video_vsync = "true"
video_scale_integer = "false"
config_save_on_exit = "false"
global_core_options = "true"
input_driver = "x"
input_auto_game_focus = "0"
video_font_enable = "false"
menu_enable_widgets = "false"
notification_show_autoconfig = "false"
notification_show_config_override_load = "false"
notification_show_remap_load = "false"
notification_show_refresh_rate = "false"
notification_show_fast_forward = "false"
system_directory = "{system_dir}"
core_options_path = "{core_options_path}"
input_player1_up = "w"
input_player1_down = "s"
input_player1_left = "a"
input_player1_right = "d"
input_player1_y = "j"
input_player1_b = "k"
input_player1_r = "l"
input_player1_a = "nul"
input_player1_start = "enter"
input_player1_select = "nul"
input_player1_x = "nul"
input_player1_l = "nul"
input_player1_l2 = "nul"
input_player1_r2 = "nul"
input_player1_l3 = "nul"
input_player1_r3 = "nul"
input_enable_hotkey = "nul"
input_frame_advance = "nul"
input_hold_fast_forward = "nul"
input_toggle_fast_forward = "nul"
input_hold_slowmotion = "nul"
input_toggle_slowmotion = "nul"
input_rewind = "nul"
input_pause_toggle = "nul"
input_reset = "nul"
input_audio_mute = "nul"
input_volume_up = "nul"
input_volume_down = "nul"
input_save_state = "nul"
input_load_state = "nul"
input_state_slot_increase = "nul"
input_state_slot_decrease = "nul"
input_screenshot = "nul"
input_movie_record_toggle = "nul"
input_shader_next = "nul"
input_shader_prev = "nul"
input_cheat_toggle = "nul"
input_cheat_index_plus = "nul"
input_cheat_index_minus = "nul"
input_grab_mouse_toggle = "nul"
input_game_focus_toggle = "nul"
input_menu_toggle = "nul"
input_desktop_menu_toggle = "nul"
input_fps_toggle = "nul"
input_disk_eject_toggle = "nul"
input_disk_next = "nul"
input_disk_prev = "nul"
input_exit_emulator = "f12"
"#,
        system_dir = system_dir.to_string_lossy(),
        core_options_path = core_options_path.to_string_lossy()
    )
}

/// Genera el contenido de `retroarch-core-options.cfg` para `np2kai` según el juego.
pub fn build_core_options_cfg(game_id: &str) -> String {
    if game_id == "th01" {
        r#"np2kai_joymode = "Keypad 3button"
np2kai_clk_base = "2.4576 MHz"
np2kai_clk_mult = "8"
np2kai_SNDboard = "PC9801-86"
"#
        .to_string()
    } else {
        r#"np2kai_joymode = "Keypad 3button"
np2kai_clk_base = "2.4576 MHz"
np2kai_clk_mult = "40"
np2kai_gdc = "uPD72020"
np2kai_cpu_feature = "Intel Pentium"
np2kai_ExMemory = "13"
np2kai_FastMC = "ON"
np2kai_SNDboard = "PC9801-86"
"#
        .to_string()
    }
}

/// Crea/actualiza `retroarch-pc98.cfg` y `retroarch-core-options.cfg` dentro de `runtime_dir`.
pub fn ensure_pc98_configs(runtime_dir: &Path, game_id: &str) -> Result<(PathBuf, PathBuf), String> {
    let system_dir = runtime_dir.join("system");
    let np2kai_sys_dir = system_dir.join("np2kai");
    fs::create_dir_all(&np2kai_sys_dir)
        .map_err(|e| format!("Error creando directorio system/np2kai PC-98: {}", e))?;

    let cfg_path = runtime_dir.join("retroarch-pc98.cfg");
    let core_opts_path = runtime_dir.join("retroarch-core-options.cfg");

    fs::write(&cfg_path, build_retroarch_cfg(&system_dir, &core_opts_path))
        .map_err(|e| format!("Error escribiendo retroarch-pc98.cfg: {}", e))?;
    fs::write(&core_opts_path, build_core_options_cfg(game_id))
        .map_err(|e| format!("Error escribiendo retroarch-core-options.cfg: {}", e))?;

    Ok((cfg_path, core_opts_path))
}

/// Lanza un juego PC-98 (`.hdi`) mediante RetroArch + `np2kai_libretro.so`, envuelto en Gamescope si está en pantalla completa.
pub fn launch_pc98_game(
    game: &GameDef,
    game_dir: &Path,
    config: &GameConfig,
    log_path: &Path,
) -> Result<u64, String> {
    let hdi_path = find_hdi_file(game_dir).ok_or_else(|| {
        format!(
            "No se encontró ningún archivo .hdi para {} en {}",
            game.id,
            game_dir.display()
        )
    })?;

    let runtime_dir = resolve_pc98_runtime_dir();
    let core_path = find_np2kai_core(&runtime_dir).ok_or_else(|| {
        "No se encontró np2kai_libretro.so en runtime/pc98/cores ni en rutas del sistema."
            .to_string()
    })?;

    let (cfg_path, _) = ensure_pc98_configs(&runtime_dir, game.id)?;

    let retroarch_bin = find_retroarch_bin().ok_or_else(|| {
        "No se encontró RetroArch (RETROARCH_BIN, bundle AppImage, PATH ni /usr/bin/retroarch)."
            .to_string()
    })?;

    let is_fullscreen =
        config.display_mode == "fullscreen_fsr" || config.display_mode == "fullscreen_int";
    let gamescope_opt = find_gamescope_bin();

    // El AppRun del AppImage antepone ${APPDIR}/usr/lib al LD_LIBRARY_PATH para
    // Wine. RetroArch es un binario del sistema y puede cargar versiones
    // incompatibles de esas rutas, así que se limpia solo para su proceso:
    // en modo directo con env_remove y, bajo Gamescope, con `env -u` para no
    // alterar el entorno de Gamescope (que puede necesitar el bundle).
    let build_cmd = |use_gamescope: bool| -> Command {
        let mut cmd = if use_gamescope {
            let (screen_w, screen_h) = detect_screen_resolution();
            let mut gs = Command::new(gamescope_opt.as_ref().expect("gamescope resuelto"));
            gs.arg("-w")
                .arg("640")
                .arg("-h")
                .arg("400")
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

            gs.arg("--")
                .arg("env")
                .arg("-u")
                .arg("LD_LIBRARY_PATH")
                .arg(&retroarch_bin)
                .arg("-f")
                .arg("-L")
                .arg(&core_path)
                .arg("--config")
                .arg(&cfg_path)
                .arg(&hdi_path);
            gs
        } else {
            let mut ra = Command::new(&retroarch_bin);
            ra.env_remove("LD_LIBRARY_PATH")
                .arg("-f")
                .arg("-L")
                .arg(&core_path)
                .arg("--config")
                .arg(&cfg_path)
                .arg(&hdi_path);
            ra
        };
        cmd.current_dir(game_dir);
        cmd
    };

    // Igual que en Wine: log por juego y, si RetroArch se cierra al instante
    // bajo Gamescope, un reintento sin él antes de reportar el error.
    let mut use_gamescope = is_fullscreen && gamescope_opt.is_some();
    let mut log = crate::runner::LaunchLog::create(log_path, game.id, "pc98", &config.display_mode);
    let _ = crate::runner::take_stop_request(log_path); // marca vieja de otra sesión
    loop {
        log.note(&format!(
            "Lanzando RetroArch {} con {} (gamescope: {})",
            retroarch_bin.display(),
            hdi_path.display(),
            if use_gamescope { "sí" } else { "no" }
        ));
        let mut cmd = build_cmd(use_gamescope);
        log.attach(&mut cmd);

        let start_time = std::time::Instant::now();
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Error ejecutando RetroArch (PC-98): {}", e))?;
        let code = child.wait().ok().and_then(|s| s.code());
        let elapsed = start_time.elapsed().as_secs();
        log.note(&format!(
            "Terminó tras {} s (código {})",
            elapsed,
            code.map(|c| c.to_string()).unwrap_or_else(|| "señal".to_string())
        ));

        if !crate::runner::is_early_exit(elapsed) {
            return Ok(elapsed);
        }
        if crate::runner::take_stop_request(log_path) {
            log.note("Detenido por el usuario.");
            return Ok(elapsed);
        }
        if use_gamescope {
            log.note("Cierre inmediato bajo Gamescope; se reintenta sin Gamescope.");
            use_gamescope = false;
            continue;
        }
        return Err(crate::runner::early_exit_message(game.title, elapsed, code, log_path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// Serializa los tests que mutan variables de entorno del proceso.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn make_temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = env::temp_dir().join(format!("{}_{}", prefix, nanos));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_find_hdi_in_dir() {
        let dir = make_temp_dir("pc98_hdi_test");
        fs::write(dir.join("readme.txt"), b"info").unwrap();
        fs::write(dir.join("th01e.hdi"), b"dummy-hdi").unwrap();

        let found = find_hdi_file(&dir);
        assert!(found.is_some());
        assert_eq!(found.unwrap().file_name().unwrap(), "th01e.hdi");
        assert!(is_pc98_game("th01", &dir));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_retroarch_cfg_preserves_esc_and_maps_controls() {
        let sys_dir = PathBuf::from("/tmp/pc98/system");
        let opts_path = PathBuf::from("/tmp/pc98/retroarch-core-options.cfg");
        let cfg = build_retroarch_cfg(&sys_dir, &opts_path);

        assert!(cfg.contains("input_player1_up = \"w\""));
        assert!(cfg.contains("input_player1_y = \"j\""));
        assert!(cfg.contains("input_player1_b = \"k\""));
        assert!(cfg.contains("input_player1_r = \"l\""));
        assert!(cfg.contains("config_save_on_exit = \"false\""));
        assert!(cfg.contains("global_core_options = \"true\""));
        assert!(cfg.contains("input_driver = \"x\""));
        assert!(cfg.contains("input_player1_select = \"nul\""));
        assert!(cfg.contains("input_frame_advance = \"nul\""));
        assert!(cfg.contains("input_hold_fast_forward = \"nul\""));
        assert!(cfg.contains("input_exit_emulator = \"f12\""));
        assert!(cfg.contains("input_menu_toggle = \"nul\""));

        let core_opts_th01 = build_core_options_cfg("th01");
        assert!(core_opts_th01.contains("np2kai_joymode = \"Keypad 3button\""));
        assert!(core_opts_th01.contains("np2kai_clk_mult = \"8\""));
        assert!(core_opts_th01.contains("np2kai_SNDboard = \"PC9801-86\""));

        for id in ["th02", "th03", "th04", "th05"] {
            let core_opts = build_core_options_cfg(id);
            assert!(core_opts.contains("np2kai_clk_mult = \"40\""));
            assert!(core_opts.contains("np2kai_gdc = \"uPD72020\""));
            assert!(core_opts.contains("np2kai_cpu_feature = \"Intel Pentium\""));
            assert!(core_opts.contains("np2kai_ExMemory = \"13\""));
            assert!(core_opts.contains("np2kai_FastMC = \"ON\""));
        }
    }

    fn write_script(path: &Path, code: i32) {
        use std::os::unix::fs::PermissionsExt;
        fs::write(path, format!("#!/bin/sh\nexit {code}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn test_find_retroarch_bin_prioriza_env_y_appdir() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());

        let env_dir = make_temp_dir("pc98_ra_env");
        let env_bin = env_dir.join("retroarch-env");
        write_script(&env_bin, 0);

        let appdir = make_temp_dir("pc98_ra_appdir");
        let bundled_dir = appdir.join("usr/bin");
        fs::create_dir_all(&bundled_dir).unwrap();
        let bundled_bin = bundled_dir.join("retroarch");
        write_script(&bundled_bin, 0);

        env::set_var("RETROARCH_BIN", &env_bin);
        env::set_var("APPDIR", &appdir);
        assert_eq!(
            find_retroarch_bin().as_deref(),
            Some(env_bin.as_path()),
            "RETROARCH_BIN debe tener prioridad sobre el bundle"
        );

        env::remove_var("RETROARCH_BIN");
        assert_eq!(
            find_retroarch_bin().as_deref(),
            Some(bundled_bin.as_path()),
            "APPDIR debe resolver el RetroArch empaquetado"
        );

        // Un bundle al que le faltan bibliotecas (exit 127) se descarta.
        write_script(&bundled_bin, 127);
        assert_ne!(
            find_retroarch_bin().as_deref(),
            Some(bundled_bin.as_path()),
            "un RetroArch que no carga no debe aceptarse"
        );

        env::remove_var("APPDIR");
        let _ = fs::remove_dir_all(&env_dir);
        let _ = fs::remove_dir_all(&appdir);
    }

    #[test]
    fn test_find_np2kai_core_prioriza_env_appdir_y_runtime() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());

        let runtime = make_temp_dir("pc98_core_runtime");
        let runtime_cores = runtime.join("cores");
        fs::create_dir_all(&runtime_cores).unwrap();
        let runtime_core = runtime_cores.join("np2kai_libretro.so");
        fs::write(&runtime_core, b"core").unwrap();

        let env_dir = make_temp_dir("pc98_core_env");
        let env_core = env_dir.join("np2kai-env.so");
        fs::write(&env_core, b"core").unwrap();

        let appdir = make_temp_dir("pc98_core_appdir");
        let bundled_dir = appdir.join("usr/share/libretro/cores");
        fs::create_dir_all(&bundled_dir).unwrap();
        let bundled_core = bundled_dir.join("np2kai_libretro.so");
        fs::write(&bundled_core, b"core").unwrap();

        env::set_var("RETROARCH_CORE", &env_core);
        env::set_var("APPDIR", &appdir);
        assert_eq!(
            find_np2kai_core(&runtime).as_deref(),
            Some(env_core.as_path()),
            "RETROARCH_CORE debe tener prioridad sobre el bundle"
        );

        env::remove_var("RETROARCH_CORE");
        assert_eq!(
            find_np2kai_core(&runtime).as_deref(),
            Some(bundled_core.as_path()),
            "APPDIR debe resolver el core empaquetado"
        );

        env::remove_var("APPDIR");
        assert_eq!(
            find_np2kai_core(&runtime).as_deref(),
            Some(runtime_core.as_path()),
            "el runtime del usuario es el fallback tras el bundle"
        );

        let _ = fs::remove_dir_all(&env_dir);
        let _ = fs::remove_dir_all(&appdir);
        let _ = fs::remove_dir_all(&runtime);
    }
}
