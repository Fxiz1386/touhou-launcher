use std::fs::{self, File};
use std::io::{self};
use std::path::{Path, PathBuf};
use zip::ZipArchive;

use crate::models::{GAMES, GameDef};

#[allow(dead_code)]
pub struct InstallResult {
    pub game_id: String,
    pub game_name: String,
    pub target_dir: PathBuf,
    pub files_extracted: usize,
}

pub fn detect_game_in_zip(zip_path: &Path) -> Result<Option<&'static GameDef>, String> {
    detect_game_in_archive(zip_path)
}

pub fn detect_game_in_archive(path: &Path) -> Result<Option<&'static GameDef>, String> {
    let name_lower = path.file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();

    // Ignore backups or temporary files
    if name_lower.contains("backup") {
        return Ok(None);
    }

    fn matches_rule_pattern(text: &str, pat: &str) -> bool {
        let mut start = 0;
        while let Some(pos) = text[start..].find(pat) {
            let abs_pos = start + pos;
            let after_idx = abs_pos + pat.len();
            let ends_with_digit = pat.chars().last().map(|c| c.is_ascii_digit()).unwrap_or(false);
            let ok_after = if ends_with_digit && after_idx < text.len() {
                let next_char = text[after_idx..].chars().next().unwrap_or(' ');
                !next_char.is_ascii_digit() && next_char != '.'
            } else {
                true
            };

            if ok_after {
                return true;
            }
            start = abs_pos + 1;
        }
        false
    }

    let rules: &[(&[&str], &str)] = &[
        // Spin-offs first (to prevent th075 matching th07, etc.)
        (&["th185", "touhou 18.5", "100th black market", "black market"], "th185"),
        (&["th175", "touhou 17.5", "sunken fossil world", "gouyoku ibun"], "th175"),
        (&["th165", "touhou 16.5", "violet detector", "hifuu nightmare diary"], "th165"),
        (&["th155", "touhou 15.5", "antinomy of common flowers", "hyouibana"], "th155"),
        (&["th145", "touhou 14.5", "urban legend in limbo", "shinpiroku"], "th145"),
        (&["th143", "touhou 14.3", "impossible spell card", "danmaku amanojaku"], "th143"),
        (&["th135", "touhou 13.5", "hopeless masquerade", "shinkirou"], "th135"),
        (&["th128", "touhou 12.8", "fairy wars", "great fairy wars", "yousei daisensou"], "th128"),
        (&["th125", "touhou 12.5", "double spoiler"], "th125"),
        (&["th123", "touhou 12.3", "hisoutensoku"], "th123"),
        (&["th105", "touhou 10.5", "scarlet weather rhapsody", "hisouten"], "th105"),
        (&["th095", "touhou 9.5", "shoot the bullet", "bohemian"], "th095"),
        (&["th075", "touhou 7.5", "touhou 07.5", "immaterial and missing power", "suimusou"], "th075"),
        // Mainline series in reverse order (to prevent th2 matching th20, th1 matching th12, etc.)
        (&["th20", "touhou 20", "fossilized wonders", "musouroku"], "th20"),
        (&["th19", "touhou 19", "unfinished dream of all living ghost", "juuouen"], "th19"),
        (&["th18", "touhou 18", "unconnected marketeers", "kouryuudou"], "th18"),
        (&["th17", "touhou 17", "wily beast and weakest creature", "kikeijuu"], "th17"),
        (&["th16", "touhou 16", "hidden star in four seasons", "tenkuushou"], "th16"),
        (&["th15", "touhou 15", "legacy of lunatic kingdom", "kanjuden"], "th15"),
        (&["th14", "touhou 14", "double dealing character", "kishinjou"], "th14"),
        (&["th13", "touhou 13", "ten desires", "shinreibyou"], "th13"),
        (&["th12", "touhou 12", "fantastic object", "seirensen"], "th12"),
        (&["th11", "touhou 11", "subterranean animism", "chireiden"], "th11"),
        (&["th10", "touhou 10", "mountain of faith", "fuujinroku"], "th10"),
        (&["th09", "touhou 9", "touhou 09", "flower view", "kaeizuka"], "th09"),
        (&["th08", "touhou 8", "touhou 08", "imperishable night", "eiyashou"], "th08"),
        (&["th07", "touhou 7", "touhou 07", "cherry blossom", "youyoumu"], "th07"),
        (&["th06", "touhou 6", "touhou 06", "scarlet devil", "koumakyou"], "th06"),
        (&["th05", "touhou 5", "touhou 05", "mystic square", "kaikidan"], "th05"),
        (&["th04", "touhou 4", "touhou 04", "lotus land story", "gensokyo"], "th04"),
        (&["th03", "touhou 3", "touhou 03", "phantasmagoria of dim.dream", "yumejikuu"], "th03"),
        (&["th02", "touhou 2", "touhou 02", "story of eastern wonderland", "fuumaroku"], "th02"),
        (&["th01", "touhou 1", "touhou 01", "highly responsive to prayers", "reiiden"], "th01"),
    ];

    for (patterns, id) in rules {
        if patterns.iter().any(|pat| matches_rule_pattern(&name_lower, pat)) {
            if let Some(game) = GAMES.iter().find(|g| g.id == *id) {
                return Ok(Some(game));
            }
        }
    }

    // Only inspect ZIP interior if filename has any Touhou or TH hint
    let has_hint = name_lower.contains("th") || name_lower.contains("touhou") || name_lower.contains("東方");
    if has_hint {
        if let Ok(file) = File::open(path) {
            if let Ok(mut archive) = ZipArchive::new(file) {
                let limit = archive.len().min(100);
                let mut entry_names = Vec::new();
                for i in 0..limit {
                    if let Ok(file) = archive.by_index(i) {
                        entry_names.push(file.name().to_lowercase());
                    }
                }
                for game in GAMES {
                    for sig in game.signatures {
                        let sig_lower = sig.to_lowercase();
                        if entry_names.iter().any(|name| name.ends_with(&sig_lower) || name.contains(&sig_lower)) {
                            return Ok(Some(game));
                        }
                    }
                }
            }
        }
    }

    Ok(None)
}

fn count_extracted_files(dir: &Path) -> usize {
    let mut count = 0;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                count += 1;
            } else if path.is_dir() {
                count += count_extracted_files(&path);
            }
        }
    }
    count
}

fn try_extract_with_7z(
    archive_path: &Path,
    target_dir: &Path,
    custom_password: Option<&str>,
) -> Result<usize, String> {
    let mut passwords: Vec<&str> = Vec::new();
    if let Some(pwd) = custom_password {
        let trimmed = pwd.trim();
        if !trimmed.is_empty() {
            passwords.push(trimmed);
        }
    }
    // Automatically try known Touhou passwords (Moriya Shrine standard passwords)
    // and empty password for unencrypted archives
    for default_pwd in &["moriyashrine.org", "moriyashrine", ""] {
        if !passwords.contains(default_pwd) {
            passwords.push(default_pwd);
        }
    }

    let mut last_err = String::new();
    let mut password_needed = false;

    for pwd in &passwords {
        let mut cmd = std::process::Command::new("7z");
        cmd.arg("x")
            .arg("-y")
            .arg(format!("-p{}", pwd))
            .arg(format!("-o{}", target_dir.display()))
            .arg(archive_path);

        match cmd.output() {
            Ok(output) => {
                if output.status.success() {
                    let count = count_extracted_files(target_dir);
                    return Ok(count);
                } else {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    let combined = format!("{}\n{}", stderr, stdout);

                    if combined.contains("Wrong password")
                        || combined.contains("Data Error (password?)")
                        || combined.contains("Can not open encrypted")
                        || combined.contains("Enter password")
                    {
                        password_needed = true;
                    }
                    last_err = format!("Error 7z: {}", stderr.trim());
                }
            }
            Err(e) => {
                return Err(format!("NOT_FOUND: {}", e));
            }
        }
    }

    // Clean up partial failed extractions
    if let Ok(entries) = fs::read_dir(target_dir) {
        if entries.count() == 0 {
            let _ = fs::remove_dir(target_dir);
        }
    }

    if password_needed {
        Err("El archivo está protegido con contraseña. Por favor introduce la contraseña correcta para descomprimirlo.".to_string())
    } else {
        Err(if last_err.is_empty() {
            "Error desconocido al descomprimir con 7z.".to_string()
        } else {
            last_err
        })
    }
}

fn extract_with_zip_crate(zip_path: &Path, target_dir: &Path) -> Result<usize, String> {
    let file = File::open(zip_path).map_err(|e| format!("Error abriendo ZIP: {}", e))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Error leyendo ZIP: {}", e))?;

    // Determine if there is a common root directory in the zip
    let mut prefix_to_strip = None;
    if archive.len() > 0 {
        let first_name = archive.by_index(0).map(|f| f.name().to_string()).unwrap_or_default();
        if let Some(slash_idx) = first_name.find('/') {
            let candidate = &first_name[..=slash_idx];
            let all_have_prefix = (0..archive.len()).all(|i| {
                if let Ok(f) = archive.by_index(i) {
                    f.name().starts_with(candidate)
                } else {
                    false
                }
            });
            if all_have_prefix {
                prefix_to_strip = Some(candidate.to_string());
            }
        }
    }

    let mut count = 0;
    for i in 0..archive.len() {
        let mut entry = match archive.by_index(i) {
            Ok(e) => e,
            Err(zip::result::ZipError::UnsupportedArchive(msg)) if msg.contains("Password") => {
                return Err("El archivo ZIP está protegido con contraseña. Instala '7z' o proporciona la contraseña.".to_string());
            }
            Err(e) => return Err(format!("Error leyendo entrada ZIP: {}", e)),
        };

        let raw_name = entry.name().to_string();
        let rel_name = if let Some(ref prefix) = prefix_to_strip {
            raw_name.strip_prefix(prefix).unwrap_or(&raw_name)
        } else {
            &raw_name
        };

        if rel_name.is_empty() || rel_name.contains("..") {
            continue;
        }

        let outpath = target_dir.join(rel_name);

        if entry.is_dir() {
            fs::create_dir_all(&outpath).map_err(|e| format!("Error creando subdirectorio: {}", e))?;
        } else {
            if let Some(parent) = outpath.parent() {
                if !parent.exists() {
                    fs::create_dir_all(parent).map_err(|e| format!("Error creando directorio padre: {}", e))?;
                }
            }

            let mut outfile = File::create(&outpath).map_err(|e| format!("Error creando archivo {}: {}", outpath.display(), e))?;
            io::copy(&mut entry, &mut outfile).map_err(|e| format!("Error extrayendo {}: {}", outpath.display(), e))?;
            count += 1;
        }
    }

    Ok(count)
}

pub fn install_zip(
    zip_path: &Path,
    games_dir: &Path,
    custom_password: Option<&str>,
) -> Result<InstallResult, String> {
    let game = detect_game_in_archive(zip_path)?
        .ok_or_else(|| "No se reconoció qué juego de Touhou contiene este archivo.".to_string())?;

    let target_dir = games_dir.join(game.dir_name);
    fs::create_dir_all(&target_dir).map_err(|e| format!("Error creando carpeta de destino: {}", e))?;

    let ext = zip_path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();

    // Primary extraction with 7z (supports .zip, .7z, .rar, ZipCrypto, AES-256 and Moriya passwords)
    let count = match try_extract_with_7z(zip_path, &target_dir, custom_password) {
        Ok(c) => c,
        Err(err) if err.starts_with("NOT_FOUND:") && ext == "zip" => {
            extract_with_zip_crate(zip_path, &target_dir)?
        }
        Err(err) => return Err(err),
    };

    // Flatten any nested subdirectory created by archive extraction
    flatten_nested_directory(&target_dir);

    // Automatically purge unnecessary Windows installer bloatware (~50MB+)
    purge_unnecessary_bloat(&target_dir);

    // Restore any previously backed up save data (scores, replays)
    if let Some(parent) = games_dir.parent() {
        let backups_dir = parent.join("backups");
        let _ = restore_saves(game.id, &target_dir, &backups_dir);
    }

    if game.id == "th06" {
        setup_th06_compatibility(&target_dir);
    } else if game.id == "th07" {
        setup_th07_compatibility(&target_dir);
    } else if game.id == "th08" {
        setup_th08_compatibility(&target_dir);
    }
    if game.era.contains("DirectX 8") || game.id == "th06" || game.id == "th07" || game.id == "th08" || game.id == "th075" {
        ensure_dx8_compatibility(&target_dir);
    }
    ensure_thcrap_integrity(&target_dir, game.id);

    // Automatically apply Community Patches (Translations, 60 FPS, vpatch, DXVK)
    let _ = crate::patcher::patch_game(game.id, &target_dir);

    Ok(InstallResult {
        game_id: game.id.to_string(),
        game_name: game.title.to_string(),
        target_dir,
        files_extracted: count,
    })
}

pub fn flatten_nested_directory(game_dir: &Path) {
    // Attempt up to 3 passes in case of multiple nested wrapper directories
    for _ in 0..3 {
        // If there is already an executable file at root, no need to flatten
        let has_exe_at_root = if let Ok(entries) = fs::read_dir(game_dir) {
            entries.flatten().any(|e| {
                e.path().is_file()
                    && e.path()
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .map(|s| s.eq_ignore_ascii_case("exe"))
                        .unwrap_or(false)
            })
        } else {
            false
        };

        if has_exe_at_root {
            break;
        }

        // Search for subdirectories (excluding hidden dirs, __MACOSX, and thcrap)
        let subdirs: Vec<PathBuf> = if let Ok(entries) = fs::read_dir(game_dir) {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    if !p.is_dir() {
                        return false;
                    }
                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    !name.starts_with('.') && name != "__MACOSX" && name != "thcrap"
                })
                .collect()
        } else {
            Vec::new()
        };

        if subdirs.is_empty() {
            break;
        }

        // Find candidate directory that contains an .exe or is the sole subfolder
        let candidate = if subdirs.len() == 1 {
            Some(subdirs[0].clone())
        } else {
            subdirs.into_iter().find(|dir| {
                if let Ok(sub_entries) = fs::read_dir(dir) {
                    sub_entries.flatten().any(|e| {
                        e.path().is_file()
                            && e.path()
                                .extension()
                                .and_then(|ext| ext.to_str())
                                .map(|s| s.eq_ignore_ascii_case("exe"))
                                .unwrap_or(false)
                    })
                } else {
                    false
                }
            })
        };

        if let Some(nested_dir) = candidate {
            if let Ok(nested_entries) = fs::read_dir(&nested_dir) {
                for item in nested_entries.flatten() {
                    let source = item.path();
                    if let Some(file_name) = source.file_name() {
                        let dest = game_dir.join(file_name);
                        if dest.exists() && dest.is_dir() && source.is_dir() {
                            if let Ok(inner) = fs::read_dir(&source) {
                                for inner_item in inner.flatten() {
                                    if let Some(inner_name) = inner_item.path().file_name() {
                                        let _ = fs::rename(inner_item.path(), dest.join(inner_name));
                                    }
                                }
                            }
                            let _ = fs::remove_dir_all(&source);
                        } else {
                            let _ = fs::rename(&source, &dest);
                        }
                    }
                }
            }
            let _ = fs::remove_dir_all(&nested_dir);
        } else {
            break;
        }
    }
}

pub fn purge_unnecessary_bloat(game_dir: &Path) {
    let thcrap_bin = game_dir.join("thcrap/bin");
    if thcrap_bin.exists() {
        if let Ok(entries) = fs::read_dir(&thcrap_bin) {
            let keep_set: &[&str] = &[
                "thcrap_loader.exe", "thcrap.dll", "thcrap_tsa.dll", "thcrap_tasofro.dll",
                "win32_utf8.dll", "jansson.dll", "zlib-ng.dll",
                "act_nut_lib.dll", "libpng16.dll", "libssl-1_1.dll", "libcrypto-1_1.dll",
                "update.json"
            ];
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
                    if !keep_set.iter().any(|k| k.to_lowercase() == name) {
                        let _ = fs::remove_file(&path);
                    }
                }
            }
        }
        let update_json = thcrap_bin.join("update.json");
        if !update_json.exists() {
            let _ = fs::write(update_json, "[]");
        }
    }
}

pub fn setup_th06_compatibility(game_dir: &Path) {
    let suffixes = ["CM", "ED", "IN", "MD", "ST", "TL"];
    let entries: Vec<PathBuf> = match fs::read_dir(game_dir) {
        Ok(read) => read.flatten().map(|e| e.path()).collect(),
        Err(_) => return,
    };

    for suffix in suffixes {
        let suffix_lower = suffix.to_lowercase();
        let source_file = entries.iter().find(|p| {
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                let lower = name.to_lowercase();
                (lower.contains(&suffix_lower) || lower.ends_with(&format!("{}.dat", suffix_lower)))
                    && lower.ends_with(".dat")
            } else {
                false
            }
        });

        if let Some(src) = source_file {
            if let Some(src_name) = src.file_name().and_then(|n| n.to_str()) {
                let targets = [
                    format!("紅魔郷{}.dat", suffix),
                    format!("紅魔郷{}.DAT", suffix),
                    format!("\u{008d}g\u{2013}\u{201a}\u{2039}\u{00bd}{}.dat", suffix),
                    format!("\u{008d}g\u{2013}\u{201a}\u{2039}\u{00bd}{}.DAT", suffix),
                    format!("th06{}.dat", suffix),
                    format!("th06{}.DAT", suffix),
                ];

                for target_name in &targets {
                    if target_name != src_name {
                        let target_path = game_dir.join(target_name);
                        if !target_path.exists() {
                            #[cfg(unix)]
                            let _ = std::os::unix::fs::symlink(src_name, &target_path);
                        }
                    }
                }
            }
        }
    }

    // Ensure vpatch_th06.dll symlink exists
    let vpatch_uni = game_dir.join("vpatch_th06_unicode.dll");
    let vpatch_std = game_dir.join("vpatch_th06.dll");
    if vpatch_uni.exists() && !vpatch_std.exists() {
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink("vpatch_th06_unicode.dll", &vpatch_std);
    }

    // Ensure th06.exe symlink exists
    let main_exe = game_dir.join("東方紅魔郷.exe");
    let th06_exe = game_dir.join("th06.exe");
    if main_exe.exists() && !th06_exe.exists() {
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink("東方紅魔郷.exe", &th06_exe);
    }

    // Ensure cfg compatibility
    let main_cfg = game_dir.join("東方紅魔郷.cfg");
    let moji_cfg = game_dir.join("“Œ•û\u{008d}g–‚‹½.cfg");
    if main_cfg.exists() && !moji_cfg.exists() {
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink("東方紅魔郷.cfg", &moji_cfg);
    } else if moji_cfg.exists() && !main_cfg.exists() {
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink("“Œ•û\u{008d}g–‚‹½.cfg", &main_cfg);
    }
}

pub fn setup_th07_compatibility(game_dir: &Path) {
    let jp_exe = game_dir.join("東方妖々夢.exe");
    let en_exe = game_dir.join("th07.exe");
    if jp_exe.exists() && !en_exe.exists() {
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink("東方妖々夢.exe", &en_exe);
    }
    let jp_cfg = game_dir.join("東方妖々夢.cfg");
    let en_cfg = game_dir.join("th07.cfg");
    if jp_cfg.exists() && !en_cfg.exists() {
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink("東方妖々夢.cfg", &en_cfg);
    } else if en_cfg.exists() && !jp_cfg.exists() {
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink("th07.cfg", &jp_cfg);
    }
}

pub fn setup_th08_compatibility(game_dir: &Path) {
    let jp_exe = game_dir.join("東方永夜抄.exe");
    let en_exe = game_dir.join("th08.exe");
    if jp_exe.exists() && !en_exe.exists() {
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink("東方永夜抄.exe", &en_exe);
    }
    let jp_cfg = game_dir.join("東方永夜抄.cfg");
    let en_cfg = game_dir.join("th08.cfg");
    if jp_cfg.exists() && !en_cfg.exists() {
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink("東方永夜抄.cfg", &en_cfg);
    } else if en_cfg.exists() && !jp_cfg.exists() {
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink("th08.cfg", &jp_cfg);
    }
}

const D3D8_DLL: &[u8] = include_bytes!("../assets/d3d8.dll");

pub fn ensure_dx8_compatibility(game_dir: &Path) {
    let d3d8_path = game_dir.join("d3d8.dll");
    if !d3d8_path.exists() {
        let _ = fs::write(&d3d8_path, D3D8_DLL);
    }
    let dxvk_conf = game_dir.join("dxvk.conf");
    if !dxvk_conf.exists() {
        let _ = fs::write(
            &dxvk_conf,
            "d3d8.maxFrameRate = 60\nd3d9.maxFrameRate = 60\nd3d9.presentInterval = 1\n",
        );
    }
}

const TOUHOU_KEYMAP_DLL: &[u8] = include_bytes!("../assets/TouhouKeymap.dll");

/// Default `TouhouKeymap.ini` for a title.
///
/// `TouhouKeymap.dll` only remaps the actions each game's plugin case
/// declares. TH09.5 (Shoot the Bullet) declares `Photo` (mapped to the shot
/// key Z) and `Focus` (mapped to Shift); it has no `Shot` or `Bomb` actions,
/// so writing `Shot`/`Bomb` there does nothing and the `J`/`K` keys are lost.
pub(crate) fn default_keymap(game_id: &str) -> String {
    let mut content = String::from(
        "[TouhouKeymap]\n\
Enable Keymapper = 1\n\
\n\
[KeySettings]\n\
Up = 38, 87\n\
Down = 40, 83\n\
Left = 37, 65\n\
Right = 39, 68\n",
    );
    if game_id == "th095" {
        // TH09.5's shot/photo action is exposed by the plugin as `Photo`
        // (target VK 0x5A = Z). There is no bomb action in Shoot the Bullet.
        content.push_str("Photo = 90, 74\n");
    } else {
        content.push_str("Shot = 90, 74\nBomb = 88, 75\n");
    }
    content.push_str("Focus = 16, 76\n");
    if game_id == "th13" {
        content.push_str("Trance = 67, 85\n");
    }
    if game_id == "th09" || game_id == "th19" {
        content.push_str("Charge = 67, 85\n");
    }
    content
}

/// True only for the old launcher-generated TH09.5 keymap: it has
/// `Shot`/`Bomb` but no `Photo`, so it predates the TH09.5 action fix.
fn is_legacy_th095_keymap(content: &str) -> bool {
    !content.contains("Photo")
        && content.contains("Shot = 90, 74")
        && content.contains("Bomb = 88, 75")
}

pub fn ensure_thcrap_integrity(game_dir: &Path, game_id: &str) {
    let thcrap_bin = game_dir.join("thcrap/bin");
    if thcrap_bin.exists() {
        let update_json = thcrap_bin.join("update.json");
        let _ = fs::write(&update_json, "[]");

        let keymap_dll = thcrap_bin.join("TouhouKeymap.dll");
        if !keymap_dll.exists() {
            let _ = fs::write(&keymap_dll, TOUHOU_KEYMAP_DLL);
        }
    }

    let keymap_ini = game_dir.join("TouhouKeymap.ini");
    let rewrite_keymap = match fs::read_to_string(&keymap_ini) {
        // TH09.5's TouhouKeymap case registers the shot action as `Photo`
        // (mapped to Z) instead of `Shot`, so an INI generated by older
        // launcher builds silently drops the J/K shot bindings. Repair only
        // that known launcher default; leave user-customised maps untouched.
        Ok(existing) => game_id == "th095" && is_legacy_th095_keymap(&existing),
        Err(_) => !keymap_ini.exists(),
    };
    if rewrite_keymap {
        let _ = fs::write(&keymap_ini, default_keymap(game_id));
    }

    let config_dir = game_dir.join("thcrap/config");
    if config_dir.exists() {
        freeze_thcrap_config(&config_dir);

        let games_js = config_dir.join("games.js");
        let needs_write = match fs::read_to_string(&games_js) {
            Ok(content) => !content.contains(game_id),
            Err(_) => true,
        };

        if needs_write {
            if game_id == "th06" {
                let target_exe = if game_dir.join("vpatch.exe").exists() {
                    "../vpatch.exe"
                } else if game_dir.join("東方紅魔郷.exe").exists() {
                    "../東方紅魔郷.exe"
                } else {
                    "../th06.exe"
                };
                let content = format!(
                    "{{\n  \"th06\": \"{}\",\n  \"th06_custom\": \"../custom.exe\"\n}}\n",
                    target_exe
                );
                let _ = fs::write(games_js, content);
            } else {
                let content = format!(
                    "{{\n  \"{}\": \"../{}.exe\",\n  \"{}_custom\": \"../custom.exe\"\n}}\n",
                    game_id, game_id, game_id
                );
                let _ = fs::write(games_js, content);
            }
        }

        let keymap_js = config_dir.join("keymap.js");
        let needs_keymap = match fs::read_to_string(&keymap_js) {
            Ok(content) => !content.contains("base_tsa"),
            Err(_) => true,
        };
        if needs_keymap {
            let _ = fs::write(
                &keymap_js,
                "{\n  \"console\": false,\n  \"dat_dump\": false,\n  \"patches\": [\n    {\n      \"archive\": \"repos/nmlgc/base_tsa/\"\n    }\n  ]\n}\n",
            );
        }
    }
}

/// Congela THCrap sin tocar los parches ya descargados: desactiva updates y
/// fuerza `"console": false` en todos los perfiles `.js` existentes.
pub fn freeze_thcrap_config(config_dir: &Path) {
    const NO_UPDATE_CFG: &str = r#"{
  "background_updates": false,
  "skip_check_mbox": true,
  "time_between_updates": 0,
  "update_at_exit": false,
  "update_others": false
}
"#;
    let _ = fs::write(config_dir.join("config.js"), NO_UPDATE_CFG);

    let Ok(entries) = fs::read_dir(config_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("js") {
            continue;
        }
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if filename == "config.js" || filename == "games.js" {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        let frozen = set_profile_console_false(&content);
        if frozen != content {
            let _ = fs::write(&path, frozen);
        }
    }
}

fn set_profile_console_false(content: &str) -> String {
    if let Some(key_pos) = content.find("\"console\"") {
        let after_key = &content[key_pos + "\"console\"".len()..];
        let Some(colon_pos) = after_key.find(':') else {
            return content.to_string();
        };
        let after_colon = &after_key[colon_pos + 1..];
        let value = after_colon.trim_start();
        if value.starts_with("true") {
            let value_offset = content.len() - value.len();
            let mut frozen = String::with_capacity(content.len() + 1);
            frozen.push_str(&content[..value_offset]);
            frozen.push_str("false");
            frozen.push_str(&content[value_offset + "true".len()..]);
            return frozen;
        }
        return content.to_string();
    }

    if let Some(brace_pos) = content.find('{') {
        let mut frozen = String::with_capacity(content.len() + 24);
        frozen.push_str(&content[..=brace_pos]);
        frozen.push_str("\n  \"console\": false,");
        frozen.push_str(&content[brace_pos + 1..]);
        return frozen;
    }

    content.to_string()
}

pub fn dir_size(path: &Path) -> u64 {
    let mut total = 0;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                total += entry.metadata().map(|m| m.len()).unwrap_or(0);
            } else if p.is_dir() {
                total += dir_size(&p);
            }
        }
    }
    total
}

pub fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.1} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.0} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

pub fn get_game_dir_size(game: &GameDef, games_dir: &Path) -> (u64, String) {
    let status = crate::models::GameStatus::check(game, games_dir);
    if let Some(dir) = status.path {
        let real_path = fs::canonicalize(&dir).unwrap_or(dir);
        let bytes = dir_size(&real_path);
        (bytes, format_size(bytes))
    } else {
        (0, "0 MB".to_string())
    }
}

pub fn backup_saves(game: &GameDef, game_dir: &Path, backups_dir: &Path) -> Result<usize, String> {
    let dest_dir = backups_dir.join(game.id);
    fs::create_dir_all(&dest_dir).map_err(|e| format!("Error creando carpeta backup: {}", e))?;

    let mut saved_count = 0;
    if let Ok(entries) = fs::read_dir(game_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let name_lower = name.to_lowercase();
            if (name_lower.starts_with("score") && name_lower.ends_with(".dat")) || name_lower == "score.dat" {
                if fs::copy(entry.path(), dest_dir.join(&name)).is_ok() {
                    saved_count += 1;
                }
            }
        }
    }

    let replay_dir = game_dir.join("replay");
    if replay_dir.exists() && replay_dir.is_dir() {
        let dest_replay = dest_dir.join("replay");
        let _ = fs::create_dir_all(&dest_replay);
        if let Ok(entries) = fs::read_dir(&replay_dir) {
            for entry in entries.flatten() {
                if fs::copy(entry.path(), dest_replay.join(entry.file_name())).is_ok() {
                    saved_count += 1;
                }
            }
        }
    }

    Ok(saved_count)
}

pub fn restore_saves(game_id: &str, target_dir: &Path, backups_dir: &Path) -> usize {
    let backup_game = backups_dir.join(game_id);
    let mut restored = 0;
    if backup_game.exists() && backup_game.is_dir() {
        if let Ok(entries) = fs::read_dir(&backup_game) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name();
                if path.is_file() {
                    if fs::copy(&path, target_dir.join(&name)).is_ok() {
                        restored += 1;
                    }
                } else if path.is_dir() && name.to_string_lossy().eq_ignore_ascii_case("replay") {
                    let target_replay = target_dir.join("replay");
                    let _ = fs::create_dir_all(&target_replay);
                    if let Ok(replays) = fs::read_dir(&path) {
                        for rep in replays.flatten() {
                            if fs::copy(rep.path(), target_replay.join(rep.file_name())).is_ok() {
                                restored += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    restored
}

pub fn uninstall_game(game: &GameDef, games_dir: &Path, root_dir: &Path, keep_saves: bool) -> Result<u64, String> {
    let status = crate::models::GameStatus::check(game, games_dir);
    let dir = status.path.ok_or_else(|| format!("{} no está instalado.", game.title))?;

    let real_path = fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
    let bytes_freed = dir_size(&real_path);

    if keep_saves {
        let backups_dir = root_dir.join("backups");
        let _ = backup_saves(game, &real_path, &backups_dir);
    }

    // 1. If symlink in games_dir (e.g. games/th12), remove symlink
    let symlink_path = games_dir.join(game.dir_name);
    if symlink_path.exists() {
        if let Ok(meta) = fs::symlink_metadata(&symlink_path) {
            if meta.file_type().is_symlink() {
                let _ = fs::remove_file(&symlink_path);
            } else if symlink_path == real_path {
                let _ = fs::remove_dir_all(&symlink_path);
            }
        }
    }

    // 2. Remove real directory if it still exists
    if real_path.exists() {
        fs::remove_dir_all(&real_path).map_err(|e| format!("Error eliminando carpeta del juego: {}", e))?;
    }

    // 3. For legacy folders like "Touhou 12 - Undefined Fantastic Object"
    if game.id == "th12" {
        let legacy = root_dir.join("Touhou 12 - Undefined Fantastic Object");
        if legacy.exists() {
            let _ = fs::remove_dir_all(&legacy);
        }
    }

    Ok(bytes_freed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_ensure_thcrap_integrity_disables_updates() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("thcrap_cfg_test_{}", nanos));
        std::fs::create_dir_all(dir.join("thcrap/bin")).unwrap();
        std::fs::create_dir_all(dir.join("thcrap/config")).unwrap();

        let profile = dir.join("thcrap/config/thpatch-en.js");
        std::fs::write(
            &profile,
            "{\n  \"console\": true,\n  \"patches\": [\n    { \"archive\": \"repos/thpatch/lang_en/\" }\n  ]\n}\n",
        )
        .unwrap();
        let keymap = dir.join("thcrap/config/keymap.js");
        std::fs::write(&keymap, "{\n  \"dat_dump\": false\n}\n").unwrap();

        ensure_thcrap_integrity(&dir, "th06");

        let cfg = std::fs::read_to_string(dir.join("thcrap/config/config.js")).unwrap();
        assert!(cfg.contains("\"background_updates\": false"));
        assert!(cfg.contains("\"update_others\": false"));
        assert!(cfg.contains("\"skip_check_mbox\": true"));
        assert!(cfg.contains("\"time_between_updates\": 0"));
        assert!(cfg.contains("\"update_at_exit\": false"));

        let frozen_profile = std::fs::read_to_string(&profile).unwrap();
        assert!(frozen_profile.contains("\"console\": false"));
        assert!(frozen_profile.contains("repos/thpatch/lang_en/"));
        assert!(!frozen_profile.contains("\"console\": true"));

        let frozen_keymap = std::fs::read_to_string(&keymap).unwrap();
        assert!(frozen_keymap.contains("\"console\": false"));
        assert!(frozen_keymap.contains("\"dat_dump\": false"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn temp_game_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("thcrap_keymap_{tag}_{nanos}"));
        std::fs::create_dir_all(dir.join("thcrap/bin")).unwrap();
        std::fs::create_dir_all(dir.join("thcrap/config")).unwrap();
        dir
    }

    #[test]
    fn test_th095_keymap_uses_photo_action() {
        let dir = temp_game_dir("th095_new");
        ensure_thcrap_integrity(&dir, "th095");
        let keymap = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();

        // TH09.5 shot/photo + focus must be present with the modern keys.
        assert!(keymap.contains("Photo = 90, 74"), "TH09.5 needs a Photo binding: {keymap}");
        assert!(keymap.contains("Focus = 16, 76"));
        // The plugin does not register Shot/Bomb for TH09.5.
        assert!(!keymap.contains("Shot = 90, 74"));
        assert!(!keymap.contains("Bomb = 88, 75"));
        // Movement keys still map WASD to the arrows.
        assert!(keymap.contains("Up = 38, 87"));
        assert!(keymap.contains("Left = 37, 65"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th095_keymap_repairs_legacy_default() {
        let dir = temp_game_dir("th095_legacy");
        let legacy = "[TouhouKeymap]\nEnable Keymapper = 1\n\n[KeySettings]\n\
Up = 38, 87\nDown = 40, 83\nLeft = 37, 65\nRight = 39, 68\n\
Shot = 90, 74\nBomb = 88, 75\nFocus = 16, 76\n";
        std::fs::write(dir.join("TouhouKeymap.ini"), legacy).unwrap();

        ensure_thcrap_integrity(&dir, "th095");
        let keymap = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();
        assert!(keymap.contains("Photo = 90, 74"));
        assert!(!keymap.contains("Shot = 90, 74"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th095_keymap_preserves_user_custom_map() {
        let dir = temp_game_dir("th095_custom");
        let custom = "[TouhouKeymap]\nEnable Keymapper = 1\n\n[KeySettings]\n\
Up = 38, 87\nDown = 40, 83\nLeft = 37, 65\nRight = 39, 68\n\
Photo = 90, 88\nFocus = 16, 76\n";
        std::fs::write(dir.join("TouhouKeymap.ini"), custom).unwrap();

        ensure_thcrap_integrity(&dir, "th095");
        let keymap = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();
        assert_eq!(keymap, custom);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_non_th095_keymap_keeps_shot_and_bomb() {
        for game in ["th06", "th09", "th12", "th13"] {
            let dir = temp_game_dir(game);
            ensure_thcrap_integrity(&dir, game);
            let keymap = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();
            assert!(keymap.contains("Shot = 90, 74"), "{game}: {keymap}");
            assert!(keymap.contains("Bomb = 88, 75"), "{game}: {keymap}");
            assert!(!keymap.contains("Photo ="), "{game} must not get Photo");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
