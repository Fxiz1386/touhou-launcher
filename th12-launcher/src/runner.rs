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
        return crate::core::pc98::launch_pc98_game(game, game_dir, config);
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
    let has_gamescope = gamescope_opt.is_some();
    let wine_path = find_wine_bin();
    let wineserver_path = find_wineserver_bin();
    let wine_str = wine_path.to_string_lossy().to_string();
    let wineserver_str = wineserver_path.to_string_lossy().to_string();

    let (screen_w, screen_h) = detect_screen_resolution();

    let (game_w, game_h) = gamescope_resolution(&game.id);

    let runner_script = format!(
        r#""{wine}" "$@" & PID=$!; sleep 1.2; while kill -0 $PID 2>/dev/null || pidof -q "東方紅魔郷.exe" "vpatch.exe" "th06.exe" "th06e.exe" "th075.exe" "th105.exe" "th123.exe" "th135.exe" "th145.exe" "th155.exe" "th175.exe" "th12.exe" "th12 (thpatch-en).exe" "th07.exe" "th08.exe" "th09.exe" "th095.exe" "th10.exe" "th11.exe" "th125.exe" "th128.exe" "th13.exe" "th14.exe" "th143.exe" "th15.exe" "th16.exe" "th165.exe" "th17.exe" "th18.exe" "th185.exe" "th19.exe" "th20.exe" "custom.exe"; do sleep 0.5; done; "{wineserver}" -w 2>/dev/null || true; "{wineserver}" -k 2>/dev/null || true; killall -9 winedevice.exe 2>/dev/null || true"#,
        wine = wine_str,
        wineserver = wineserver_str
    );

    let mut cmd = if is_fullscreen && has_gamescope && mode != "config" {
        let mut gs = Command::new(gamescope_opt.unwrap());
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

        gs.arg("--")
            .arg("bash")
            .arg("-c")
            .arg(&runner_script)
            .arg("_");

        for arg in wine_args {
            gs.arg(arg);
        }
        gs
    } else {
        let mut b = Command::new("bash");
        b.arg("-c")
            .arg(&runner_script)
            .arg("_");
        for arg in wine_args {
            b.arg(arg);
        }
        b
    };

    cmd.current_dir(game_dir)
        .env("WINEPREFIX", pfx_dir)
        .env("WINEDEBUG", "-all")
        .env("WINEFSYNC", "1")
        .env("WINEESYNC", "1")
        .env("PULSE_LATENCY_MSEC", "30");

    let is_dx8 = game.era.contains("DirectX 8") || needs_d3d8(&game.id);
    let has_dxvk = pfx_dir.join("drive_c/windows/syswow64/d3d9.dll").exists()
        || pfx_dir.join("drive_c/windows/system32/d3d9.dll").exists();

    cmd.env(
        "WINEDLLOVERRIDES",
        build_wine_dll_overrides(is_dx8, has_dxvk, input_shim),
    );
    if is_dx8 || has_dxvk {
        cmd.env("DXVK_FRAME_RATE", "60");
    }

    let start_time = std::time::Instant::now();
    let mut child = cmd.spawn().map_err(|e| format!("Error ejecutando juego: {}", e))?;
    let _ = child.wait();
    let elapsed = start_time.elapsed().as_secs();
    Ok(elapsed)
}

/// Nested Gamescope resolution. The game itself is configured to true
/// fullscreen first, so this surface must match the title's fullscreen mode:
/// TH10-TH12/TH20 use the 640x480 mode 0, TH13-TH19 use the desktop-sized
/// 1280x960 mode, and the widescreen fighting spin-offs use 1280x720.
/// Gamescope then scales this surface to the monitor (FSR or integer).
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
        "th13" | "th14" | "th15" | "th16" | "th17" | "th18" | "th19" => (1280, 960),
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

/// Títulos que necesitan el shim de entrada `dinput8.dll`. Son los juegos que
/// importan `DirectInput8Create`: TH07.5, TH10.5, TH12.3, TH13.5, TH14.5 y
/// TH15.5. TH17.5 no lo usa (solo `GetAsyncKeyState`) y queda fuera.
pub fn needs_input_shim(game_id: &str) -> bool {
    matches!(
        game_id,
        "th075" | "th105" | "th123" | "th135" | "th145" | "th155"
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

    // Copiar DLLs de DXVK si están disponibles en el sistema
    let syswow64 = pfx_dir.join("drive_c/windows/syswow64");
    let system32 = pfx_dir.join("drive_c/windows/system32");
    let target_dir = if syswow64.exists() {
        Some(syswow64)
    } else if system32.exists() {
        Some(system32)
    } else {
        None
    };

    if let Some(dest) = target_dir {
        let dxvk_dirs = [
            "/usr/share/dxvk/x32",
            "/usr/lib/dxvk/x32",
            "/usr/lib64/dxvk/x32",
        ];
        for dir in dxvk_dirs {
            let p = Path::new(dir);
            if p.exists() {
                for dll in ["d3d9.dll", "d3d10core.dll", "d3d11.dll", "dxgi.dll"] {
                    let src = p.join(dll);
                    let dst = dest.join(dll);
                    if src.exists() && !dst.exists() {
                        let _ = std::fs::copy(&src, &dst);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        }
        assert!(binary_loads(&ok));
        assert!(!binary_loads(&broken));
        assert!(!binary_loads(&dir.join("no-existe")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_gamescope_resolution_per_title() {
        // TH10 has no 1280x960 mode; it must be nested at its 640x480
        // fullscreen size so Gamescope does the upscale.
        assert_eq!(gamescope_resolution("th10"), (640, 480));
        assert_eq!(gamescope_resolution("th11"), (640, 480));
        assert_eq!(gamescope_resolution("th12"), (640, 480));
        assert_eq!(gamescope_resolution("th13"), (1280, 960));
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

    #[test]
    fn test_input_shim_titles_are_scoped_to_dinput8_games() {
        for game in ["th075", "th105", "th123", "th135", "th145", "th155"] {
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
