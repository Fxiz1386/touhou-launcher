
mod bundle;
mod config;
mod controls;
mod core;
mod doctor;
mod export;
mod installer;
mod models;
mod patcher;
mod repair;
mod runner;
mod scanner;
mod score;
mod scoredata;
mod sysinfo;

use std::env;
use std::path::{Path, PathBuf};

use config::LauncherSettings;
use models::{find_game_def, GameStatus};

fn get_project_root() -> PathBuf {
    if let Ok(dir) = env::var("TOUHOU_PROJECT_DIR") {
        let p = PathBuf::from(dir);
        let _ = std::fs::create_dir_all(&p);
        return p;
    }

    let is_sandboxed = env::var("APPDIR").is_ok()
        || env::var("FLATPAK_ID").is_ok()
        || Path::new("/.flatpak-info").exists();

    if is_sandboxed {
        let base_dir = if let Ok(data_dir) = env::var("TOUHOU_DATA_DIR") {
            PathBuf::from(data_dir)
        } else if let Ok(xdg_data) = env::var("XDG_DATA_HOME") {
            PathBuf::from(xdg_data).join("touhou-launcher")
        } else if let Ok(home) = env::var("HOME") {
            PathBuf::from(home).join(".local/share/touhou-launcher")
        } else {
            PathBuf::from("data")
        };
        let _ = std::fs::create_dir_all(&base_dir);
        let _ = std::fs::create_dir_all(base_dir.join("games"));
        let _ = std::fs::create_dir_all(base_dir.join("pfx"));
        return base_dir;
    }

    let current = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if current.join("games").exists() || current.join("Touhou 12 - Undefined Fantastic Object").exists() {
        return current;
    }
    if let Some(parent) = current.parent() {
        if parent.join("games").exists() || parent.join("Touhou 12 - Undefined Fantastic Object").exists() {
            return parent.to_path_buf();
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            if exe_dir.join("games").exists() || exe_dir.join("Touhou 12 - Undefined Fantastic Object").exists() {
                return exe_dir.to_path_buf();
            }
        }
    }
    current
}

/// Estadísticas de un juego: score.dat verificado + sesiones del launcher.
fn game_stats_json(game_id: &str, games_dir: &Path, pfx_dir: &Path) -> serde_json::Value {
    use scoredata::{insights, th10_family};
    let Some(def) = find_game_def(game_id) else {
        return serde_json::json!({ "success": false, "error": format!("Juego desconocido: {}", game_id) });
    };

    // Sesiones del launcher (cualquier juego), últimas 8 semanas.
    let sessions: Vec<(String, i64)> = core::telemetry::TelemetryDatabase::open_default()
        .ok()
        .and_then(|db| db.get_recent_sessions(Some(def.id), 1000).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|s| (s.launched_at, s.play_time_seconds))
        .collect();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let weekly = insights::weekly(&sessions, now, 8);

    let mut out = serde_json::json!({
        "success": true,
        "game_id": def.id,
        "supported": false,
        "sessions_weekly": weekly,
        "sessions_total": sessions.len(),
    });
    if !scoredata::supports(def.id) {
        out["reason"] = "Las estadísticas de este juego aún no están disponibles.".into();
        return out;
    }
    let status = GameStatus::check(def, games_dir);
    let Some(dir) = status.path else {
        out["reason"] = "El juego no está instalado.".into();
        return out;
    };
    let files = score::score_file_candidates(def, &dir, pfx_dir);
    if files.is_empty() {
        out["reason"] = "Todavía no hay puntuaciones guardadas: juega una partida para empezar.".into();
        return out;
    }
    // El primero que se lea y valide; si ninguno, el último error.
    let mut parsed: Option<Result<th10_family::ScoreData, String>> = None;
    for bytes in files.iter().filter_map(|p| std::fs::read(p).ok()) {
        let r = scoredata::parse_for(def.id, &bytes);
        let ok = r.is_ok();
        parsed = Some(r);
        if ok {
            break;
        }
    }
    match parsed {
        Some(Ok(data)) => {
            out["supported"] = true.into();
            out["insights"] = serde_json::to_value(insights::insights(&data)).unwrap_or_default();
            out["data"] = serde_json::to_value(&data).unwrap_or_default();
        }
        Some(Err(e)) => out["reason"] = format!("No se pudo leer score.dat con seguridad: {}", e).into(),
        None => out["reason"] = "No se pudo leer score.dat.".into(),
    }
    out
}

fn print_import_error(value: serde_json::Value) -> ! {
    use std::io::Write;
    println!("{}", value);
    let _ = std::io::stdout().flush();
    std::process::exit(1);
}

fn run_cli(args: &[String]) -> Result<(), String> {
    let root = get_project_root();
    let games_dir = root.join("games");
    let pfx_dir = root.join("pfx");
    let settings_path = root.join("launcher_settings.json");
    let mut settings = LauncherSettings::load(&settings_path);

    let subcmd = args.get(0).map(|s| s.as_str()).unwrap_or("status");
    match subcmd {
        "status" => {
            let mut list = Vec::new();
            let mut settings_dirty = false;
            // Solo se abre si hace falta corregir algún tiempo.
            let mut telemetry: Option<Option<core::telemetry::TelemetryDatabase>> = None;
            for def in models::GAMES {
                let status = GameStatus::check(def, &games_dir);
                let cfg = settings.get_or_default(def.id);
                let mut stats = settings.get_stats(def.id);

                // Tiempo corrupto de versiones anteriores → total real de la telemetría.
                if stats.play_time_seconds > config::MAX_PLAUSIBLE_PLAY_SECONDS {
                    let real = telemetry
                        .get_or_insert_with(|| core::telemetry::TelemetryDatabase::open_default().ok())
                        .as_ref()
                        .and_then(|db| db.get_game_stats(def.id).ok().flatten())
                        .map(|g| g.total_play_time_seconds.max(0) as u64);
                    if let Some(fixed) = config::heal_play_time(stats.play_time_seconds, real) {
                        stats.play_time_seconds = fixed;
                        settings.set_stats(def.id, stats.clone());
                        settings_dirty = true;
                    }
                }

                if let Some(dir) = &status.path {
                    let file_score = score::scan_game_high_score(def, dir, &pfx_dir);
                    if file_score > stats.high_score {
                        stats.high_score = file_score;
                        settings.set_stats(def.id, stats.clone());
                        settings_dirty = true;
                    }
                }

                let mut entry = serde_json::json!({
                    "id": def.id,
                    "title": def.title,
                    "subtitle": def.subtitle,
                    "era": def.era,
                    "installed": status.installed,
                    "path": status.path.map(|p| p.to_string_lossy().to_string()),
                    "has_spanish": status.has_spanish,
                    "has_english": status.has_english,
                    "has_japanese": status.has_japanese,
                    "display_mode": cfg.display_mode,
                    "language": cfg.lang,
                    "color_32bit": cfg.color_32bit,
                    "fps_60": cfg.fps_60,
                    "bgm_volume": cfg.bgm_volume,
                    "se_volume": cfg.se_volume,
                    "pad_deadzone": cfg.pad_deadzone,
                    "play_time_seconds": stats.play_time_seconds,
                    "play_time_minutes": stats.play_time_seconds / 60,
                    "high_score": stats.high_score,
                    // ¿Hay lector verificado de puntuaciones? (si no, la GUI no muestra «Récord»)
                    "score_supported": scoredata::supports(def.id),
                    "last_played": stats.last_played,
                });
                // Additive field: older GUI builds simply ignore it. If a title
                // ever lacks a controls entry, the key is omitted entirely.
                if let (Some(controls), Some(obj)) =
                    (controls::controls_for(def.id), entry.as_object_mut())
                {
                    obj.insert(
                        "controls".to_string(),
                        serde_json::json!({
                            "movement": controls.movement,
                            "actions": controls
                                .actions
                                .iter()
                                .map(|(name, keys)| serde_json::json!({
                                    "name": name,
                                    "keys": keys,
                                }))
                                .collect::<Vec<_>>(),
                        }),
                    );
                }
                list.push(entry);
            }
            if settings_dirty {
                let _ = settings.save(&settings_path);
            }
            println!("{}", serde_json::to_string_pretty(&list).unwrap_or_default());
        }
        "game-stats" => {
            let Some(game_id) = args.get(1) else {
                print_import_error(serde_json::json!({ "success": false, "error": "Uso: cli game-stats <juego>" }));
            };
            println!("{}", serde_json::to_string_pretty(&game_stats_json(game_id, &games_dir, &pfx_dir)).unwrap_or_default());
        }
        "sysinfo" => {
            println!("{}", serde_json::to_string_pretty(&sysinfo::collect(&root)).unwrap_or_default());
        }
        "export-logs" => {
            let Some(dest) = args.get(1) else {
                print_import_error(serde_json::json!({
                    "success": false,
                    "error": "Uso: cli export-logs <archivo.zip>",
                }));
            };
            match export::export_logs(&root, std::path::Path::new(dest)) {
                Ok(result) => println!("{}", serde_json::to_string_pretty(&result).unwrap_or_default()),
                Err(e) => print_import_error(serde_json::json!({ "success": false, "error": e })),
            }
        }
        "doctor" => {
            match doctor::diagnose(&root) {
                Ok(report) => {
                    println!("{}", serde_json::to_string_pretty(&report).unwrap_or_default());
                }
                Err(e) => {
                    println!("{}", serde_json::json!({
                        "success": false,
                        "error": format!("Error ejecutando diagnóstico: {}", e),
                    }));
                    std::process::exit(1);
                }
            }
        }
        "repair" => {
            let apply = args.iter().skip(1).any(|arg| arg == "--apply");
            let outcome = if apply {
                repair::apply(&root)
            } else {
                repair::plan(&root)
            };
            match outcome {
                Ok(report) => {
                    let success = report
                        .get("success")
                        .and_then(|value| value.as_bool())
                        .unwrap_or(false);
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&report).unwrap_or_default()
                    );
                    if apply && !success {
                        std::process::exit(1);
                    }
                }
                Err(e) => {
                    println!("{}", serde_json::json!({
                        "success": false,
                        "error": format!("Error ejecutando reparación: {}", e),
                    }));
                    std::process::exit(1);
                }
            }
        }
        "launch" => {
            let game_id = args.get(1).map(|s| s.as_str()).unwrap_or("th12");
            let mode = args.get(2).map(|s| s.as_str()).unwrap_or("fullscreen_fsr");
            let lang = args.get(3).map(|s| s.as_str()).unwrap_or("es");

            if let Some(def) = find_game_def(game_id) {
                let status = GameStatus::check(def, &games_dir);
                if let Some(dir) = status.path {
                    let mut cfg = settings.get_or_default(game_id);
                    cfg.display_mode = mode.to_string();
                    cfg.lang = lang.to_string();
                    let _ = config::apply_game_config_in_prefix(&cfg, &dir, Some(&pfx_dir));
                    settings.set_config(cfg.clone());
                    let _ = settings.save(&settings_path);

                    // stderr: stdout queda reservado al JSON final que lee la GUI.
                    eprintln!("Launching {} in mode {} ({})", def.title, mode, lang);
                    match runner::launch_game(def, &dir, &pfx_dir, lang, &cfg) {
                        Ok(elapsed) => {
                            let file_score = score::scan_game_high_score(def, &dir, &pfx_dir);
                            settings.record_session(game_id, elapsed, Some(file_score));
                            let _ = settings.save(&settings_path);

                            if let Ok(db) = core::telemetry::TelemetryDatabase::open_default() {
                                let session = core::telemetry::PlaySession {
                                    game_id: game_id.to_string(),
                                    play_time_seconds: elapsed as i64,
                                    high_score: file_score as i64,
                                    difficulty: "Normal".to_string(),
                                    launched_at: None,
                                };
                                let _ = db.record_session(&session);
                            }

                            let stats = settings.get_stats(game_id);
                            println!("{}", serde_json::json!({
                                "success": true,
                                "session_seconds": elapsed,
                                "play_time_seconds": stats.play_time_seconds,
                                "play_time_minutes": stats.play_time_seconds / 60,
                                "high_score": stats.high_score,
                                "last_played": stats.last_played,
                            }));
                        }
                        Err(e) => {
                            let log_path = runner::launch_log_path(&pfx_dir, game_id);
                            launch_failure(&e, Some(&log_path));
                        }
                    }
                } else {
                    launch_failure(&format!("{} no está instalado.", def.title), None);
                }
            } else {
                launch_failure(&format!("Juego desconocido: {}", game_id), None);
            }
        }
        "install" => {
            if let Some(zip_path_str) = args.get(1) {
                let zip_path = PathBuf::from(zip_path_str);
                let password = args.get(2).map(|s| s.as_str());
                match installer::install_zip(&zip_path, &games_dir, password) {
                    Ok(result) => {
                        println!("{}", serde_json::json!({
                            "success": true,
                            "game_id": result.game_id,
                            "game_name": result.game_name,
                            "target_dir": result.target_dir.to_string_lossy(),
                            "files_extracted": result.files_extracted,
                        }));
                    }
                    Err(e) => {
                        println!("{}", serde_json::json!({
                            "success": false,
                            "error": e,
                        }));
                    }
                }
            } else {
                println!("{}", serde_json::json!({
                    "success": false,
                    "error": "Missing ZIP file path",
                }));
            }
        }
        "import-bundle" => {
            let mut force = false;
            let mut bundle_arg: Option<&String> = None;
            for arg in args.iter().skip(1) {
                if arg == "--force" {
                    force = true;
                } else if bundle_arg.is_none() {
                    bundle_arg = Some(arg);
                }
            }

            match bundle_arg {
                Some(bundle_path) => {
                    let path = PathBuf::from(bundle_path);
                    match bundle::import_bundle(&path, &root, force) {
                        Ok(summary) => println!("{}", summary.to_json()),
                        Err(failure) => print_import_error(failure.to_json(&path)),
                    }
                }
                None => print_import_error(serde_json::json!({
                    "success": false,
                    "error": "Falta la ruta del bundle (.tar.zst).",
                    "failed": [],
                })),
            }
        }
        "scan" => {
            let found = scanner::scan_for_zips(&games_dir);
            let mut out: Vec<_> = found.into_iter().map(|item| {
                serde_json::json!({
                    "kind": "archive",
                    "path": item.zip_path.to_string_lossy().to_string(),
                    "fileName": item.filename,
                    "gameId": item.game_id,
                    "gameTitle": item.game_title,
                })
            }).collect();
            // Paquetes de varias entregas: se importan con `import-bundle`.
            out.extend(scanner::scan_for_bundles(&games_dir).into_iter().map(|b| {
                serde_json::json!({
                    "kind": "bundle",
                    "path": b.path.to_string_lossy().to_string(),
                    "fileName": b.filename,
                    "gameId": null,
                    "gameTitle": null,
                    "sizeBytes": b.size_bytes,
                })
            }));
            println!("{}", serde_json::to_string(&out).unwrap_or_default());
        }
        "config" => {
            let game_id = args.get(1).map(|s| s.as_str()).unwrap_or("th12");
            let mut cfg = settings.get_or_default(game_id);
            if let Some(val) = args.get(2) { cfg.color_32bit = val == "true" || val == "1"; }
            if let Some(val) = args.get(3) { cfg.fps_60 = val == "true" || val == "1"; }
            if let Some(val) = args.get(4).and_then(|s| s.parse().ok()) { cfg.bgm_volume = val; }
            if let Some(val) = args.get(5).and_then(|s| s.parse().ok()) { cfg.se_volume = val; }
            if let Some(val) = args.get(6).and_then(|s| s.parse().ok()) { cfg.pad_deadzone = val; }
            if let Some(val) = args.get(7) { cfg.display_mode = val.to_string(); }
            if let Some(val) = args.get(8) { cfg.lang = val.to_string(); }

            // Un juego no instalado solo guarda el perfil (se aplica al lanzar);
            // un fallo al escribir el .cfg o el perfil se reporta a la GUI.
            let mut error: Option<String> = None;
            if let Some(def) = find_game_def(game_id) {
                let status = GameStatus::check(def, &games_dir);
                if let Some(dir) = status.path {
                    if let Err(e) = config::apply_game_config_in_prefix(&cfg, &dir, Some(&pfx_dir)) {
                        error = Some(e);
                    }
                }
            }
            settings.set_config(cfg);
            if let Err(e) = settings.save(&settings_path) {
                error.get_or_insert(format!("No se pudo guardar el perfil: {}", e));
            }
            match error {
                None => println!("{}", serde_json::json!({ "success": true })),
                Some(e) => {
                    println!("{}", serde_json::json!({ "success": false, "error": e }));
                    std::process::exit(1);
                }
            }
        }
        "uninstall" => {
            let game_id = args.get(1).map(|s| s.as_str()).unwrap_or("");
            let keep_saves = args.get(2).map(|s| s == "true" || s == "1").unwrap_or(true);
            // Misma lógica que la GUI Slint: respaldo en `backups/<id>` (de
            // donde la instalación restaura), con `replay/`, y sin tocar
            // carpetas fuera del launcher.
            let result = match find_game_def(game_id) {
                Some(def) => installer::uninstall_game(def, &games_dir, &root, keep_saves),
                None => Err(format!("Juego desconocido: {}", game_id)),
            };
            match result {
                Ok(bytes) => println!(
                    "{}",
                    serde_json::json!({
                        "success": true,
                        "bytes_freed": bytes,
                        "saves_backup": keep_saves.then(|| root.join("backups").join(game_id).display().to_string()),
                    })
                ),
                Err(e) => {
                    println!("{}", serde_json::json!({ "success": false, "error": e }));
                    std::process::exit(1);
                }
            }
        }
        "update-patches" => {
            let game_id = args.get(1).map(|s| s.as_str()).unwrap_or("");
            if let Some(def) = find_game_def(game_id) {
                let status = GameStatus::check(def, &games_dir);
                if let Some(dir) = status.path {
                    match patcher::patch_game(game_id, &dir) {
                        Ok(msg) => println!("{}", serde_json::json!({ "success": true, "message": msg })),
                        Err(e) => eprintln!("{}", serde_json::json!({ "success": false, "error": e })),
                    }
                }
            }
        }
        "record-session" => {
            let game_id = args.get(1).map(|s| s.as_str()).unwrap_or("");
            if game_id.is_empty() {
                println!("{}", serde_json::json!({
                    "success": false,
                    "error": "Parámetro 'game_id' requerido",
                }));
                return Ok(());
            }

            let play_time_seconds: i64 = args.get(2)
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let high_score: i64 = args.get(3)
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let difficulty = args.get(4)
                .map(|s| s.as_str())
                .unwrap_or("Normal")
                .to_string();
            let launched_at = args.get(5)
                .map(|s| s.to_string())
                .filter(|s| !s.is_empty());

            match core::telemetry::TelemetryDatabase::open_default() {
                Ok(db) => {
                    let session_input = core::telemetry::PlaySession {
                        game_id: game_id.to_string(),
                        play_time_seconds,
                        high_score,
                        difficulty,
                        launched_at,
                    };
                    match db.record_session(&session_input) {
                        Ok(record) => {
                            let stats = db.get_game_stats(game_id).unwrap_or(None);
                            println!("{}", serde_json::json!({
                                "success": true,
                                "session": record,
                                "stats": stats,
                            }));
                        }
                        Err(e) => {
                            println!("{}", serde_json::json!({
                                "success": false,
                                "error": format!("Error insertando sesión en SQLite: {}", e),
                            }));
                        }
                    }
                }
                Err(e) => {
                    println!("{}", serde_json::json!({
                        "success": false,
                        "error": format!("Error abriendo base de datos SQLite: {}", e),
                    }));
                }
            }
        }
        "telemetry-stats" => {
            let game_id = args.get(1).map(|s| s.as_str()).unwrap_or("");
            match core::telemetry::TelemetryDatabase::open_default() {
                Ok(db) => {
                    if game_id.is_empty() || game_id == "all" {
                        match db.get_overview() {
                            Ok(overview) => {
                                println!("{}", serde_json::json!({
                                    "success": true,
                                    "overview": overview,
                                }));
                            }
                            Err(e) => {
                                println!("{}", serde_json::json!({
                                    "success": false,
                                    "error": format!("Error consultando resumen de telemetría: {}", e),
                                }));
                            }
                        }
                    } else {
                        match db.get_game_stats(game_id) {
                            Ok(stats) => {
                                println!("{}", serde_json::json!({
                                    "success": true,
                                    "game_id": game_id,
                                    "stats": stats,
                                }));
                            }
                            Err(e) => {
                                println!("{}", serde_json::json!({
                                    "success": false,
                                    "error": format!("Error consultando estadísticas de {}: {}", game_id, e),
                                }));
                            }
                        }
                    }
                }
                Err(e) => {
                    println!("{}", serde_json::json!({
                        "success": false,
                        "error": format!("Error abriendo base de datos SQLite: {}", e),
                    }));
                }
            }
        }
        "telemetry-recent" => {
            let game_id = args.get(1).map(|s| s.as_str()).filter(|s| !s.is_empty() && *s != "all");
            let limit: usize = args.get(2)
                .and_then(|s| s.parse().ok())
                .unwrap_or(20);
            match core::telemetry::TelemetryDatabase::open_default() {
                Ok(db) => {
                    match db.get_recent_sessions(game_id, limit) {
                        Ok(sessions) => {
                            println!("{}", serde_json::json!({
                                "success": true,
                                "sessions": sessions,
                            }));
                        }
                        Err(e) => {
                            println!("{}", serde_json::json!({
                                "success": false,
                                "error": format!("Error consultando sesiones recientes: {}", e),
                            }));
                        }
                    }
                }
                Err(e) => {
                    println!("{}", serde_json::json!({
                        "success": false,
                        "error": format!("Error abriendo base de datos SQLite: {}", e),
                    }));
                }
            }
        }
        _ => {
            eprintln!("Unknown CLI command: {}", subcmd);
            std::process::exit(2);
        }
    }
    Ok(())
}

/// Fallo de `cli launch`: JSON en stdout (lo lee la GUI) y código 1.
fn launch_failure(error: &str, log_path: Option<&Path>) -> ! {
    eprintln!("Launch error: {}", error);
    let log_tail = log_path.map(|p| runner::log_tail(p, 15)).unwrap_or_default();
    println!(
        "{}",
        serde_json::json!({
            "success": false,
            "error": error,
            "log_path": log_path.map(|p| p.display().to_string()),
            "log_tail": log_tail,
        })
    );
    std::process::exit(1);
}

/// Comandos de `touhou-launcher cli ...` (los usa la GUI danmaku-launcher).
const CLI_USAGE: &str = "Uso: touhou-launcher cli <comando> [args]\n\
Comandos: status, game-stats, doctor, sysinfo, export-logs, repair, launch, install, import-bundle, scan, config,\n\
          uninstall, update-patches, record-session, telemetry-stats, telemetry-recent\n\
La interfaz gráfica es danmaku-launcher: ábrela con ./launch.sh o con el AppImage.";

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() > 1 && args[1] == "cli" {
        if let Err(e) = run_cli(&args[2..]) {
            eprintln!("{}", e);
            std::process::exit(1);
        }
        return;
    }
    // La antigua GUI Slint se retiró (2026-12-06): sin `cli` solo se muestra
    // la ayuda, nunca se abre una ventana.
    eprintln!("{}", CLI_USAGE);
    std::process::exit(2);
}
