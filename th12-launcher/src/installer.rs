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

const DINPUT8_SHIM_DLL: &[u8] = include_bytes!("../assets/dinput8.dll");

/// Mapa de entrada `touhou_input_shim.ini` por título.
///
/// Devuelve el texto exacto que debe escribirse junto al `dinput8.dll`. Los
/// títulos que no usan el shim (incluido `th175`, que solo lee
/// `GetAsyncKeyState`) devuelven `None` y nunca reciben INI.
pub fn input_shim_map(game_id: &str) -> Option<&'static str> {
    const TH075_MAP: &str = "\
; generated by touhou-launcher
[map]
W=0xC8
A=0xCB
S=0xD0
D=0xCD
J=0x2C
K=0x2D
L=0x2E
U=0x2F
I=0x00
O=0x00
";
    const TH155_MAP: &str = "\
; generated by touhou-launcher
[map]
W=0xC8
A=0xCB
S=0xD0
D=0xCD
J=0x2C
K=0x2D
L=0x2E
U=0x1E
I=0x1F
O=0x00
";
    // TH09 has no THCrap, so `TouhouKeymap.ini` is never read; the shim maps
    // the modern keys onto its factory layout: J→Z shot, K→X bomb,
    // L→LShift focus, U→C charge. I/O are unused.
    const TH09_MAP: &str = "\
; generated by touhou-launcher
[map]
W=0xC8
A=0xCB
S=0xD0
D=0xCD
J=0x2C
K=0x2D
L=0x2A
U=0x2E
I=0x00
O=0x00
";
    const TASOFRO_DEFAULT_MAP: &str = "\
; generated by touhou-launcher
[map]
W=0xC8
A=0xCB
S=0xD0
D=0xCD
J=0x2C
K=0x2D
L=0x2E
U=0x1E
I=0x1F
O=0x20
";
    match game_id {
        "th09" => Some(TH09_MAP),
        "th075" => Some(TH075_MAP),
        "th155" => Some(TH155_MAP),
        "th105" | "th123" | "th135" | "th145" => Some(TASOFRO_DEFAULT_MAP),
        _ => None,
    }
}

/// Despliega el shim de `dinput8.dll` y su mapa INI por juego.
///
/// Orden intencional: primero el INI (si el título tiene mapa y el archivo aún
/// no existe) y solo después el DLL. Así, si el INI no se puede escribir, no
/// queda un DLL desplegado sin su mapa. Un INI existente (posible mapa del
/// usuario) nunca se sobrescribe.
///
/// Política conservadora para el DLL: solo se escribe cuando no existe ninguna
/// variante de `dinput8.dll` (sin distinguir mayúsculas/minúsculas). Si existe
/// y sus bytes no son exactamente el asset embebido, no se toca y se devuelve
/// `false`.
/// True for any build of the launcher's own `dinput8` proxy: they all export
/// `TouhouShimVersion`. A third-party `dinput8.dll` never matches and is
/// never overwritten.
fn is_launcher_input_shim(bytes: &[u8]) -> bool {
    const MARKER: &[u8] = b"TouhouShimVersion";
    bytes.windows(MARKER.len()).any(|w| w == MARKER)
}

pub fn ensure_input_shim_compatibility(game_dir: &Path, game_id: &str) -> bool {
    let map = input_shim_map(game_id);
    if let Some(map) = map {
        let ini_path = game_dir.join("touhou_input_shim.ini");
        if !ini_path.exists() {
            if let Err(e) = fs::write(&ini_path, map) {
                eprintln!("Aviso: no se pudo escribir {}: {}", ini_path.display(), e);
                return false;
            }
        }
    }

    let matching: Vec<PathBuf> = match fs::read_dir(game_dir) {
        Ok(entries) => entries
            .filter_map(|entry| entry.ok())
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case("dinput8.dll")
            })
            .map(|entry| entry.path())
            .collect(),
        Err(e) => {
            eprintln!("Aviso: no se pudo leer {}: {}", game_dir.display(), e);
            return false;
        }
    };

    if !matching.is_empty() {
        let mut all_are_asset = true;
        for dest in &matching {
            let current = match fs::read(dest) {
                Ok(bytes) => bytes,
                Err(e) => {
                    eprintln!("Aviso: no se pudo leer {}: {}", dest.display(), e);
                    return false;
                }
            };

            if current != DINPUT8_SHIM_DLL {
                if is_launcher_input_shim(&current) {
                    // An older build of our own shim (e.g. v1 without the COM
                    // entry point TH10.5/TH12.3 need): upgrade it in place.
                    if let Err(e) = fs::write(dest, DINPUT8_SHIM_DLL) {
                        eprintln!("Aviso: no se pudo actualizar {}: {}", dest.display(), e);
                        return false;
                    }
                    continue;
                }
                eprintln!(
                    "Aviso: {} ya existe y no es el shim de Touhou; no se sobrescribe",
                    dest.display()
                );
                all_are_asset = false;
            }
        }
        if !all_are_asset {
            return false;
        }
    } else {
        let dest = game_dir.join("dinput8.dll");
        if let Err(e) = fs::write(&dest, DINPUT8_SHIM_DLL) {
            eprintln!("Aviso: no se pudo escribir {}: {}", dest.display(), e);
            return false;
        }
    }

    true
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

/// THCrap plugin that gives TH17.5 WASD/JKL (input-shim/keystate_plugin.c).
/// TH17.5 reads the keyboard with GetAsyncKeyState, so neither
/// TouhouKeymap.dll nor the dinput8 shim reach it.
const KEYSTATE_PLUGIN_DLL: &[u8] = include_bytes!("../assets/touhou_keystate.dll");
const KEYSTATE_PLUGIN_NAME: &str = "touhou_keystate.dll";

/// Deploys the GetAsyncKeyState plugin into `thcrap/bin` for TH17.5. Missing
/// → written; an older build of ours (exports TouhouKeystateVersion) →
/// upgraded; anything else with that name → left alone. Returns true when
/// the current plugin is in place.
pub fn ensure_keystate_plugin(game_dir: &Path, game_id: &str) -> bool {
    if game_id != "th175" {
        return false;
    }
    let bin = game_dir.join("thcrap/bin");
    if !bin.is_dir() {
        return false;
    }
    let dest = bin.join(KEYSTATE_PLUGIN_NAME);
    match fs::read(&dest) {
        Ok(current) if current == KEYSTATE_PLUGIN_DLL => return true,
        Ok(current) => {
            const MARKER: &[u8] = b"TouhouKeystateVersion";
            if !current.windows(MARKER.len()).any(|w| w == MARKER) {
                eprintln!(
                    "Aviso: {} ya existe y no es el plugin del launcher; no se sobrescribe",
                    dest.display()
                );
                return false;
            }
        }
        Err(_) => {}
    }
    match fs::write(&dest, KEYSTATE_PLUGIN_DLL) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("Aviso: no se pudo escribir {}: {}", dest.display(), e);
            false
        }
    }
}

// ---------------------------------------------------------------------------
// Tasofro fighting games (TH12.3 / TH13.5 / TH15.5)
//
// These titles do not read `TouhouKeymap.ini`: they poll DirectInput and store
// their keyboard bindings as DirectInput scan codes (DIK_*) in native save
// files. Writing only the thcrap keymap left the legacy arrows+Z/X/C set in
// place because nothing ever touched those files.
// ---------------------------------------------------------------------------
const DIK_W: i32 = 0x11;
const DIK_U: i32 = 0x16;
const DIK_I: i32 = 0x17;
const DIK_O: i32 = 0x18;
const DIK_A: i32 = 0x1e;
const DIK_S: i32 = 0x1f;
const DIK_D: i32 = 0x20;
const DIK_J: i32 = 0x24;
const DIK_K: i32 = 0x25;
const DIK_L: i32 = 0x26;
// th075 config.ini DIK layout. Two native containers exist:
//   * 40 B legacy: one 10-u32 block.
//   * 90 B real:   two 10-u32 blocks (P1/P2) + 10 option bytes.
// Each block is:
// [0] marker=0xFF, [1] Up, [2] Down, [3] Left, [4] Right,
// [5] Shot, [6] Bomb, [7] Pause, [8] Menu, [9] Other
//
// The 90-byte layout is the one shipped by the real game; whether slot [7] is
// a dedicated pause button or a special action is still a QA hypothesis.
// QA 2026-12-04: the repack's config.ini is a dead map (identical to the ZIP
// original), and removing it lets the arrows work but not Z/X/C. The launcher
// must NEVER write this file again. The dormant constants/functions are kept
// for reference and for the Bloque B input-translation work.
#[allow(dead_code)]
const TH075_CFG_SIZE: usize = 40;
#[allow(dead_code)]
const TH075_CFG_SIZE_REAL: usize = 90;
#[allow(dead_code)]
const TH075_MARKER: u32 = 0xFF;
/// P1 block exactly as shipped by the real 90-byte config.ini.
#[allow(dead_code)]
const TH075_FACTORY_P1: [u32; 10] = [
    0xFF, 0x22, 0x24, 0x15, 0x31, 0x10, 0x11, 0x12, 0x20, 0x57,
];
/// P1 block after the historical launcher rewrite.
#[allow(dead_code)]
const TH075_MODERN_P1: [u32; 10] = [
    TH075_MARKER,
    DIK_W as u32,
    DIK_S as u32,
    DIK_A as u32,
    DIK_D as u32,
    DIK_J as u32,
    DIK_K as u32,
    DIK_L as u32,
    DIK_PAUSE as u32,
    0x57,
];
/// Modern DIK bindings for the dormant th075 writer.
#[allow(dead_code)]
const TH075_MODERN_KEYS: [(usize, i32); 8] = [
    (1, DIK_W),
    (2, DIK_S),
    (3, DIK_A),
    (4, DIK_D),
    (5, DIK_J),
    (6, DIK_K),
    (7, DIK_L),
    (8, DIK_PAUSE),
];

/// Dormant. QA 2026-12-04 proved that restoring the repack map is harmful:
/// the file is a dead map and the launcher must not touch `config.ini`.
#[allow(dead_code)]
fn patch_th075_config_ini(path: &Path) -> Result<bool, String> {
    let _ = path;
    Ok(false)
}

/// Permanent no-op: th075's control map is owned by the game/config_e.exe.
pub fn apply_th075_keyboard(game_dir: &Path) -> Result<(), String> {
    let _ = game_dir;
    Ok(())
}

const DIK_SHIFT: i32 = 0x2a;
const DIK_PAUSE: i32 = 0x19;

/// Modern fighting-game bindings for the `input/key@` tables:
/// `(action name, DIK scancode)`.
const TASOFRO_KEYS: [(&[u8], i32); 9] = [
    (b"right", DIK_D),
    (b"down", DIK_S),
    (b"left", DIK_A),
    (b"up", DIK_W),
    (b"b0", DIK_J),
    (b"b1", DIK_K),
    (b"b2", DIK_L),
    (b"b3", DIK_U),
    (b"b4", DIK_I),
];

/// TH12.3 profile keyboard table (12 i32): marker, up, down, left, right,
/// shot, bomb, special, then three extra attack keys and focus.
const TH123_MODERN_KEYS: [u32; 12] = [
    0xff,
    DIK_W as u32,
    DIK_S as u32,
    DIK_A as u32,
    DIK_D as u32,
    DIK_J as u32,
    DIK_K as u32,
    DIK_L as u32,
    DIK_U as u32,
    DIK_I as u32,
    DIK_O as u32,
    DIK_SHIFT as u32,
];

/// TH10.5 factory profile, measured from the real `Profile1P.dat` before the
/// Bloque A patch: arrows + Z/X/C + A/S/D + Shift.
const TH105_FACTORY_KEYS: [u32; 12] = [
    0xff, 0xc8, 0xd0, 0xcb, 0xcd, 0x2c, 0x2d, 0x2e, 0x1e, 0x1f, 0x20, 0x10,
];

/// TH15.5 factory `input/key@` values, measured from the original 7z
/// (`Official Games/Touhou 15.5 - Antinomy of Common Flowers.7z`): arrows +
/// Z/X/C + A/S. t0/t1/t2 and b10 are preserved separately.
const TH155_FACTORY_KEYS: [(&[u8], i32); 9] = [
    (b"right", 0xcd),
    (b"down", 0xd0),
    (b"left", 0xcb),
    (b"up", 0xc8),
    (b"b0", 0x2c),
    (b"b1", 0x2d),
    (b"b2", 0x2e),
    (b"b3", 0x1e),
    (b"b4", 0x1f),
];

/// Ready-to-write `system.dat` seed for TH13.5 (which ships without one): a
/// zlib-compressed TH13.5/TH15.5 `input` section with the modern DIK keys.
/// Dormant since QA 2026-12-04.
#[allow(dead_code)]
const TH135_INPUT_SEED: [u8; 196] = [
    0x78, 0x9c, 0xe5, 0x92, 0xcb, 0x0a, 0xc2, 0x30, 0x10, 0x45, 0x4f, 0x5a, 0x0b, 0xc5, 0x95, 0x6e,
    0x74, 0xa7, 0x5d, 0xa8, 0x6b, 0x5f, 0x1f, 0xe0, 0xaf, 0x28, 0xad, 0x0f, 0x14, 0x2d, 0x12, 0x11,
    0x7f, 0xde, 0xca, 0x0c, 0x46, 0x42, 0xb3, 0x29, 0x6e, 0xbb, 0x08, 0x24, 0x67, 0x6e, 0x66, 0xc2,
    0x21, 0x3d, 0x48, 0x13, 0xe0, 0x74, 0x2d, 0x1f, 0x36, 0x83, 0x6e, 0x0f, 0xd2, 0x18, 0x28, 0xb7,
    0xf9, 0x06, 0xd2, 0x08, 0x88, 0x40, 0x22, 0xb8, 0xb2, 0x1c, 0xee, 0xa7, 0xc3, 0xd1, 0x6a, 0x21,
    0x02, 0x81, 0x1d, 0x20, 0xbf, 0x3d, 0xaf, 0xc2, 0x8c, 0xc7, 0x2e, 0xc5, 0x5e, 0x73, 0xf1, 0x97,
    0x49, 0x43, 0xbb, 0x14, 0xf2, 0xae, 0xaa, 0xea, 0x47, 0x16, 0x75, 0xb2, 0x9b, 0xbb, 0xb1, 0x3f,
    0xa2, 0x19, 0xe3, 0x91, 0x47, 0x29, 0xa4, 0xe3, 0x75, 0xde, 0xad, 0x74, 0x96, 0x7f, 0x6b, 0xad,
    0x19, 0x8f, 0xd8, 0xb9, 0x3f, 0x2b, 0xd6, 0xce, 0x8a, 0x12, 0xff, 0x9a, 0x3e, 0x51, 0x76, 0x06,
    0x8c, 0x1b, 0xdc, 0x5e, 0x03, 0xb2, 0x5c, 0xf8, 0x5c, 0xbc, 0x1a, 0x7d, 0x8d, 0x8c, 0x50, 0xcc,
    0x98, 0x50, 0xcc, 0x88, 0x7f, 0xc4, 0x4c, 0x02, 0x31, 0xd3, 0x40, 0x4c, 0x9f, 0xba, 0x98, 0x41,
    0x20, 0x66, 0xd8, 0x44, 0x8c, 0x09, 0xc4, 0xcc, 0x9a, 0x7c, 0x8d, 0x56, 0x18, 0x70, 0xeb, 0x03,
    0xf9, 0x1f, 0x6f, 0x70,
];
#[allow(dead_code)]
const TH135_INPUT_SEED_RAW_LEN: u32 = 1099;

fn find_bytes(hay: &[u8], needle: &[u8], start: usize, end: usize) -> Option<usize> {
    if needle.is_empty() || end > hay.len() || start >= end {
        return None;
    }
    hay[start..end]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| start + p)
}

/// Rewrites every `input/key@` element in a decompressed Tasofro
/// `system.dat` with the modern TASOFRO_KEYS. Dormant since QA 2026-12-04;
/// kept for the future coexistence layer.
#[allow(dead_code)]
fn patch_tasofro_key_region(raw: &mut [u8]) -> bool {
    patch_tasofro_key_region_with(raw, &TASOFRO_KEYS)
}

fn tasofro_key_region(raw: &[u8]) -> Option<(usize, usize)> {
    let marker = b"\x03\x00\x00\x00key\x40\x00\x00\x08";
    let section = find_bytes(raw, marker, 0, raw.len())?;
    // The key@ array contains two maps (P1/P2) and is followed by the next
    // top-level section; this window comfortably covers both.
    let end = (section + 0x260).min(raw.len());
    Some((section, end))
}

/// True only when every occurrence of every key in the `key@` region matches
/// the expected value. A single custom slot makes the whole region "user".
fn tasofro_key_region_matches(raw: &[u8], keys: &[(&[u8], i32)]) -> bool {
    let Some((section, end)) = tasofro_key_region(raw) else {
        return false;
    };
    for (name, dik) in keys {
        let mut pos = section;
        let mut seen = false;
        while let Some(found) = find_bytes(raw, name, pos, end) {
            seen = true;
            let after = found + name.len();
            if after + 8 <= raw.len() && &raw[after..after + 4] == b"\x02\x00\x00\x05" {
                let current = i32::from_le_bytes([
                    raw[after + 4],
                    raw[after + 5],
                    raw[after + 6],
                    raw[after + 7],
                ]);
                if current != *dik {
                    return false;
                }
            }
            pos = after;
        }
        if !seen {
            return false;
        }
    }
    true
}

fn patch_tasofro_key_region_with(raw: &mut [u8], keys: &[(&[u8], i32)]) -> bool {
    let Some((section, end)) = tasofro_key_region(raw) else {
        return false;
    };
    let mut changed = false;
    for (name, dik) in keys {
        let mut pos = section;
        while let Some(found) = find_bytes(raw, name, pos, end) {
            let after = found + name.len();
            if after + 8 <= raw.len() && &raw[after..after + 4] == b"\x02\x00\x00\x05" {
                let current = i32::from_le_bytes([
                    raw[after + 4],
                    raw[after + 5],
                    raw[after + 6],
                    raw[after + 7],
                ]);
                if current != *dik {
                    raw[after + 4..after + 8].copy_from_slice(&dik.to_le_bytes());
                    changed = true;
                }
            }
            pos = after;
        }
    }
    changed
}

/// Forward writer, dormant since QA 2026-12-04.
#[allow(dead_code)]
fn patch_tasofro_system_dat(path: &Path) -> Result<bool, String> {
    let data = fs::read(path).map_err(|e| format!("Error leyendo {}: {}", path.display(), e))?;
    if data.len() < 5 {
        return Ok(false);
    }
    use std::io::{Read, Write};
    let mut decoder = flate2::read::ZlibDecoder::new(&data[4..]);
    let mut raw = Vec::new();
    decoder
        .read_to_end(&mut raw)
        .map_err(|e| format!("system.dat corrupto: {}", e))?;
    if !patch_tasofro_key_region(&mut raw) {
        return Ok(false);
    }
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder
        .write_all(&raw)
        .map_err(|e| format!("Error comprimiendo system.dat: {}", e))?;
    let compressed = encoder
        .finish()
        .map_err(|e| format!("Error comprimiendo system.dat: {}", e))?;
    let mut out = (raw.len() as u32).to_le_bytes().to_vec();
    out.extend_from_slice(&compressed);
    fs::write(path, out).map_err(|e| format!("Error guardando {}: {}", path.display(), e))?;
    Ok(true)
}

/// Restores a TH15.5 `system.dat` whose `key@` region is exactly the modern
/// launcher map. Any other content (factory or user) is left untouched.
fn restore_tasofro_system_dat(
    path: &Path,
    factory: &[(&[u8], i32)],
) -> Result<bool, String> {
    let data = fs::read(path).map_err(|e| format!("Error leyendo {}: {}", path.display(), e))?;
    if data.len() < 5 {
        return Ok(false);
    }
    use std::io::{Read, Write};
    let mut decoder = flate2::read::ZlibDecoder::new(&data[4..]);
    let mut raw = Vec::new();
    decoder
        .read_to_end(&mut raw)
        .map_err(|e| format!("system.dat corrupto: {}", e))?;
    if !tasofro_key_region_matches(&raw, &TASOFRO_KEYS) {
        return Ok(false);
    }
    if !patch_tasofro_key_region_with(&mut raw, factory) {
        return Ok(false);
    }
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder
        .write_all(&raw)
        .map_err(|e| format!("Error comprimiendo system.dat: {}", e))?;
    let compressed = encoder
        .finish()
        .map_err(|e| format!("Error comprimiendo system.dat: {}", e))?;
    let mut out = (raw.len() as u32).to_le_bytes().to_vec();
    out.extend_from_slice(&compressed);
    fs::write(path, out).map_err(|e| format!("Error guardando {}: {}", path.display(), e))?;
    Ok(true)
}

/// Restores a TH10.5 profile whose 12-i32 table is exactly the modern map
/// written by the launcher. Factory or user profiles are left untouched.
fn restore_th105_profile(path: &Path) -> Result<bool, String> {
    let mut data =
        fs::read(path).map_err(|e| format!("Error leyendo {}: {}", path.display(), e))?;
    if data.len() < 0x30 {
        return Ok(false);
    }
    let read = |data: &[u8], i: usize| {
        u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]])
    };
    for (index, value) in TH123_MODERN_KEYS.iter().enumerate() {
        if read(&data, index * 4) != *value {
            return Ok(false);
        }
    }
    for (index, value) in TH105_FACTORY_KEYS.iter().enumerate() {
        let offset = index * 4;
        data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    fs::write(path, data).map_err(|e| format!("Error guardando {}: {}", path.display(), e))?;
    Ok(true)
}

/// Restores the launcher-written modern `key_assign@` table of a decompressed
/// th145 `Default.prf` back to factory. Indices 0–9 are:
/// `0=Up, 1=Down, 2=Left, 3=Right, 4=Z, 5=X, 6=C, 7=A, 8=S, 9=D`.
/// Entries 10+ and every other section are preserved byte for byte.
///
/// Forward patching is dormant (QA 2026-12-04): only the exact modern table is
/// restored. Factory or any user combination is left alone.
fn patch_th145_key_assign(raw: &mut [u8]) -> Result<bool, String> {
    const NAME: &[u8] = b"key_assign@";
    const FACTORY: [i32; 10] = [
        0xc8, 0xd0, 0xcb, 0xcd, 0x2c, 0x2d, 0x2e, 0x1e, 0x1f, 0x20,
    ];
    const MODERN: [i32; 10] = [
        DIK_W, DIK_S, DIK_A, DIK_D, DIK_J, DIK_K, DIK_L, DIK_U, DIK_I, DIK_O,
    ];
    let Some(name_pos) = find_bytes(raw, NAME, 0, raw.len()) else {
        return Err("Default.prf sin sección key_assign@".to_string());
    };
    let after = name_pos + NAME.len();
    if after + 7 > raw.len() {
        return Err("sección key_assign@ truncada".to_string());
    }
    // Layout after the name: 00 00 08 <count: u32 LE>, then `count` entries
    // of 16 bytes: tag 02 00 00 05, index i32, tag 02 00 00 05, value i32.
    let count = u32::from_le_bytes([
        raw[after + 3],
        raw[after + 4],
        raw[after + 5],
        raw[after + 6],
    ]);
    if count < 10 {
        return Err(format!(
            "key_assign@: se necesitan al menos 10 entradas y hay {}",
            count
        ));
    }
    if count > 64 {
        return Err(format!("recuento key_assign@ inválido: {}", count));
    }
    let entries = after + 7;
    let entries_len = (count as usize)
        .checked_mul(16)
        .ok_or_else(|| "recuento key_assign@ desbordado".to_string())?;
    if entries + entries_len > raw.len() {
        return Err("sección key_assign@ truncada".to_string());
    }
    let mut current = [0i32; 10];
    for (index, value) in current.iter_mut().enumerate() {
        let offset = entries + index * 16;
        if raw[offset..offset + 4] != [0x02, 0x00, 0x00, 0x05] {
            return Err(format!("key_assign@: entrada {} sin tag de índice", index));
        }
        let stored_index = i32::from_le_bytes([
            raw[offset + 4],
            raw[offset + 5],
            raw[offset + 6],
            raw[offset + 7],
        ]);
        if stored_index != index as i32 {
            return Err(format!(
                "key_assign@: se esperaba el índice {} y se encontró {}",
                index, stored_index
            ));
        }
        if raw[offset + 8..offset + 12] != [0x02, 0x00, 0x00, 0x05] {
            return Err(format!("key_assign@: entrada {} sin tag de valor", index));
        }
        *value = i32::from_le_bytes([
            raw[offset + 12],
            raw[offset + 13],
            raw[offset + 14],
            raw[offset + 15],
        ]);
    }
    if current == FACTORY {
        return Ok(false);
    }
    if current != MODERN {
        // User map (or already factory): do not write anything.
        return Ok(false);
    }
    let mut changed = false;
    for (index, dik) in FACTORY.iter().enumerate() {
        let offset = entries + index * 16 + 12;
        if raw[offset..offset + 4] != dik.to_le_bytes() {
            raw[offset..offset + 4].copy_from_slice(&dik.to_le_bytes());
            changed = true;
        }
    }
    Ok(changed)
}

/// Patches `profile/Default.prf` for th145 (4-byte header + zlib). The header
/// may carry either the compressed payload length or the raw length; the
/// convention is preserved. The file is never created: if it does not exist
/// the caller skips it.
fn patch_th145_profile(path: &Path) -> Result<bool, String> {
    let data = fs::read(path).map_err(|e| format!("Error leyendo {}: {}", path.display(), e))?;
    if data.len() < 5 {
        return Err(format!("{}: Default.prf demasiado corto", path.display()));
    }
    let original_header = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    let payload_len = (data.len() - 4) as u32;
    use std::io::{Read, Write};
    let mut decoder = flate2::read::ZlibDecoder::new(&data[4..]);
    let mut raw = Vec::new();
    decoder
        .read_to_end(&mut raw)
        .map_err(|e| format!("{}: Default.prf corrupto: {}", path.display(), e))?;
    let raw_len = raw.len() as u32;
    // The real .prf uses the compressed payload length in its 4-byte prefix,
    // while synthetic/system.dat containers use the raw length. Resolve the
    // convention explicitly; ambiguous or unknown headers are never written.
    let header_mode = if original_header == payload_len && original_header == raw_len {
        return Err(format!(
            "{}: header ambiguo ({} == payload {} == raw {}), no se parchea",
            path.display(),
            original_header,
            payload_len,
            raw_len
        ));
    } else if original_header == payload_len {
        HeaderMode::Compressed
    } else if original_header == raw_len {
        HeaderMode::Raw
    } else {
        return Err(format!(
            "{}: header inválido (header={}, payload={}, raw={}), no se parchea",
            path.display(),
            original_header,
            payload_len,
            raw_len
        ));
    };
    let changed =
        patch_th145_key_assign(&mut raw).map_err(|e| format!("{}: {}", path.display(), e))?;
    if !changed {
        return Ok(false);
    }
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder
        .write_all(&raw)
        .map_err(|e| format!("Error comprimiendo Default.prf: {}", e))?;
    let compressed = encoder
        .finish()
        .map_err(|e| format!("Error comprimiendo Default.prf: {}", e))?;
    let header_len = match header_mode {
        HeaderMode::Compressed => compressed.len() as u32,
        HeaderMode::Raw => raw.len() as u32,
    };
    let mut out = header_len.to_le_bytes().to_vec();
    out.extend_from_slice(&compressed);
    fs::write(path, out)
        .map_err(|e| format!("Error guardando {}: {}", path.display(), e))?;
    Ok(true)
}

#[derive(Clone, Copy)]
enum HeaderMode {
    Compressed,
    Raw,
}

/// Forward writer for TH12.3/TH10.5 profiles, dormant since QA 2026-12-04.
#[allow(dead_code)]
fn patch_th123_profile(path: &Path) -> Result<bool, String> {
    let mut data =
        fs::read(path).map_err(|e| format!("Error leyendo {}: {}", path.display(), e))?;
    if data.len() < 0x30 {
        return Ok(false);
    }
    let read = |data: &[u8], i: usize| {
        u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]])
    };
    // Only touch a native Hisoutensoku/SWR profile: marker 0xff and the
    // legacy arrow up scancode 0xC8 in slot 1.
    if read(&data, 0) != 0xff || read(&data, 1 * 4) != 0xc8 {
        return Ok(false);
    }
    let mut changed = false;
    for (index, value) in TH123_MODERN_KEYS.iter().enumerate() {
        let offset = index * 4;
        if read(&data, offset) != *value {
            data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            changed = true;
        }
    }
    if changed {
        fs::write(path, data)
            .map_err(|e| format!("Error guardando {}: {}", path.display(), e))?;
    }
    Ok(changed)
}

/// Applies factory restores to the native Tasofro input files. Forward
/// patching is dormant since QA 2026-12-04: the fighting games must ship with
/// their original keys until the Bloque B input-translation layer exists.
pub fn apply_tasofro_keyboard(game_dir: &Path, game_id: &str) -> Result<(), String> {
    match game_id {
        "th105" => {
            for name in ["profile1p.pf", "profile2p.pf", "Profile1P.dat", "Profile2P.dat"] {
                let path = game_dir.join("profile").join(name);
                if path.exists() {
                    let _ = restore_th105_profile(&path)?;
                }
            }
        }
        "th123" => {
            // The official 12.3 zip ships without profiles and the packaged
            // ones carry the old modern map, which made combat ignore arrows
            // and Z/X while menus ignored WASD. With the shim loading through
            // COM (QA 2026-12-06) WASD/JKL arrive translated, so the profile
            // goes back to the SWR-engine factory map (same 12-slot layout as
            // TH10.5). Only the exact launcher map is restored; user maps stay.
            for name in ["profile1p.pf", "profile2p.pf"] {
                let path = game_dir.join("profile").join(name);
                if path.exists() {
                    let _ = restore_th105_profile(&path)?;
                }
            }
        }
        "th135" => {
            // Pending factory bytes: the official 13.5 zip has no system.dat.
            // Leave the current file untouched instead of inventing a map.
        }
        "th155" => {
            let path = game_dir.join("system.dat");
            if path.exists() {
                let _ = restore_tasofro_system_dat(&path, &TH155_FACTORY_KEYS)?;
            }
        }
        "th145" => {
            // ULiL stores its keyboard table in the profile, not in system.dat.
            let path = game_dir.join("profile").join("Default.prf");
            if path.exists() {
                let _ = patch_th145_profile(&path)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Default `TouhouKeymap.ini` for a title.
///
/// `TouhouKeymap.dll` only remaps the actions each game's plugin case
/// declares. Writing an action the plugin does not register silently drops
/// that binding, which is why the action name has to match the title:
///
/// * TH09.5 (Shoot the Bullet) declares `Photo` (Z) and `Focus`; it has no
///   `Shot` or `Bomb` actions.
/// * TH16.5 (Violet Detector) declares `Shot` (Z), `Photo` (X) and `Focus`.
///   The photo/action trigger is `Photo`, so K must map to it, not to the
///   non-existent `Bomb`.
/// * TH14.3 (Impossible Spell Card) declares `Shot` (Z), `Item` (X) and
///   `Focus`. The bomb/item slot is `Item`, so K must map to it.
/// * TH18.5 (100th Black Market) declares `Shot` (Z), `Magic Circle` (X) and
///   `Focus`. The ability/bomb slot is `Magic Circle`, not `Bomb`.
/// * TH19 (Unfinished Dream of All Living Ghost) declares `Shot` (Z),
///   `Charge` (X), `Bomb` (C) and `Focus`. The plugin's `Bomb` is the C
///   ability, so it must be the action mapped to L; `Charge` stays on X/K.
/// * TH10.5 (Scarlet Weather Rhapsody) declares `Shot` (Z), `Bomb` (X),
///   `Charge` (C), and `Focus`. The plugin uses the standard `Bomb` name for
///   the X action and `Charge` for the C action.
/// * TH07.5 (Immaterial and Missing Power) uses its own `config.ini` with
///   DirectInput scancodes. The game does not use `TouhouKeymap.dll`; we
///   patch `config.ini` directly with WASD/JKL DIK codes.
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
    match game_id {
        // TH09.5's shot/photo action is exposed by the plugin as `Photo`
        // (target VK 0x5A = Z). There is no bomb action in Shoot the Bullet.
        "th095" => content.push_str("Photo = 90, 74\n"),
        // TH16.5 keeps the normal shot on Z and exposes the photo/action
        // trigger as `Photo`; K (VK 0x4B = 75) drives it.
        "th165" => content.push_str("Shot = 90, 74\nPhoto = 88, 75\n"),
        // TH14.3 keeps the normal shot on Z and exposes the bomb/item slot as
        // `Item`; K (VK 0x4B = 75) drives it.
        "th143" => content.push_str("Shot = 90, 74\nItem = 88, 75\n"),
        // TH18.5's ability/bomb slot is exposed as `Magic Circle`; K drives it.
        "th185" => content.push_str("Shot = 90, 74\nMagic Circle = 88, 75\n"),
        // TH19 declares Charge (X) and Bomb (C). The C ability is the plugin's
        // `Bomb`, so it gets C as primary and L (VK 0x4C = 76) as secondary;
        // Charge keeps X and K so J/K/WASD behaviour is preserved.
        "th19" => content.push_str(
            "Shot = 90, 74\nCharge = 88, 75\nBomb = 67, 76\n",
        ),
        // TH10.5 declares `Shot` (Z), `Bomb` (X), `Charge` (C) and `Focus`.
        // The plugin uses standard `Bomb` for X and `Charge` for C.
        "th105" => content.push_str("Shot = 90, 74\nBomb = 88, 75\nCharge = 67, 76\n"),
        _ => content.push_str("Shot = 90, 74\nBomb = 88, 75\n"),
    }
    // TH19 reuses L for the C ability and TH10.5 uses L for Charge, so their
    // focus stays on Shift only.
    if game_id == "th19" || game_id == "th105" {
        content.push_str("Focus = 16\n");
    } else {
        content.push_str("Focus = 16, 76\n");
    }
    if game_id == "th13" {
        content.push_str("Trance = 67, 85\n");
    }
    if game_id == "th09" {
        content.push_str("Charge = 67, 85\n");
    }
    content
}

/// True for a launcher-generated keymap that binds an action the title's
/// plugin does not register, so it must be rewritten with the correct name.
///
/// TH09.5 and TH16.5 read the shot/photo button from `Photo`; TH14.3 reads the
/// bomb/item button from `Item`; TH18.5 reads it from `Magic Circle`; TH19 has
/// a separate `Charge`/`Bomb` pair. Older builds always wrote `Bomb`, so those
/// maps must be repaired while user-customised maps are left alone.
fn is_legacy_action_keymap(content: &str, game_id: &str) -> bool {
    let launcher_default = content.contains("Shot = 90, 74")
        && content.contains("Bomb = 88, 75");
    match game_id {
        "th095" | "th165" => launcher_default && !content.contains("Photo"),
        "th143" => launcher_default && !content.contains("Item"),
        "th185" => launcher_default && !content.contains("Magic Circle"),
        // The old TH19 default swapped Charge/Bomb and reused L for focus.
        "th19" => {
            launcher_default
                && content.contains("Charge = 67, 85")
                && content.contains("Focus = 16, 76")
        }
        // Old TH10.5 launcher defaults: Charge on U/Focus on L, or the broken
        // intermediate default with Charge on L *and* Focus on L. The current
        // staging file is an even older default with no `Charge` line at all.
        // Require the complete launcher block (Enable Keymapper + the four
        // movement defaults) so a user edit that changes one of them is kept.
        // Residual risk: a user who only *adds* lines without changing any
        // default is still indistinguishable from a launcher-generated map.
        "th105" => {
            let default_movement = content.contains("Enable Keymapper = 1")
                && content.contains("Up = 38, 87")
                && content.contains("Down = 40, 83")
                && content.contains("Left = 37, 65")
                && content.contains("Right = 39, 68");
            launcher_default
                && default_movement
                && content.contains("Focus = 16, 76")
                && (content.contains("Charge = 67, 85")
                    || content.contains("Charge = 67, 76")
                    || !content.contains("Charge"))
        }
        _ => false,
    }
}

/// Neutralizes thcrap's updater without deleting it. The README recommends
/// removing `thcrap_update.dll` to "stay offline forever"; renaming to `.off`
/// is reversible and is re-enforced on every launch.
fn neutralize_thcrap_updater(bin_dir: &Path) {
    for name in ["thcrap_update.dll", "thcrap_update_64.dll"] {
        let dll = bin_dir.join(name);
        if !dll.exists() {
            continue;
        }
        let off = bin_dir.join(format!("{}.off", name));
        // If thcrap restored the DLL while a previous .off exists, replace the
        // old backup so the new updater is neutralized too.
        let _ = fs::remove_file(&off);
        let _ = fs::rename(&dll, &off);
    }
}

const GENERIC_KEYMAP_JS: &str = "{\n  \"console\": false,\n  \"dat_dump\": false,\n  \"patches\": [\n    {\n      \"archive\": \"repos/nmlgc/base_tsa/\"\n    }\n  ]\n}\n";

/// The thcrap keymap plugin is not used by every title. th175's own log says
/// `TouhouKeymap.dll: not used for this game`; th075 does not even ship the
/// plugin. Do not create a generic INI/keymap.js for them.
fn should_write_touhou_keymap(game_id: &str) -> bool {
    !matches!(game_id, "th175" | "th075")
}

fn choose_games_exe(game_dir: &Path, game_id: &str) -> Option<String> {
    if game_id == "th06" {
        for candidate in ["vpatch.exe", "東方紅魔郷.exe", "th06.exe"] {
            if game_dir.join(candidate).exists() {
                return Some(candidate.to_string());
            }
        }
    }
    if let Some(def) = GAMES.iter().find(|game| game.id == game_id) {
        let mut candidates: Vec<String> = vec![format!("{}.exe", game_id), "game.exe".to_string()];
        candidates.extend(def.main_exes.iter().map(|exe| exe.to_string()));
        candidates.extend(def.signatures.iter().map(|exe| exe.to_string()));
        for candidate in candidates {
            if candidate.ends_with(".exe") && game_dir.join(&candidate).exists() {
                return Some(candidate);
            }
        }
    }
    None
}

fn games_js_target_exists(config_dir: &Path, game_id: &str, content: &str) -> bool {
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str(content) else {
        return false;
    };
    let Some(target) = map.get(game_id).and_then(|value| value.as_str()) else {
        return false;
    };
    let base = config_dir.parent().unwrap_or(config_dir);
    base.join(target).exists()
}

fn write_games_js_entry(
    config_dir: &Path,
    game_id: &str,
    exe: &str,
) -> Result<(), String> {
    let games_js = config_dir.join("games.js");
    let mut map = fs::read_to_string(&games_js)
        .ok()
        .and_then(|content| serde_json::from_str::<serde_json::Value>(&content).ok())
        .and_then(|value| match value {
            serde_json::Value::Object(map) => Some(map),
            _ => None,
        })
        .unwrap_or_default();
    map.insert(
        game_id.to_string(),
        serde_json::Value::String(format!("../{}", exe)),
    );
    let content = serde_json::to_string_pretty(&serde_json::Value::Object(map))
        .map_err(|e| format!("Error serializando games.js: {}", e))?;
    fs::write(games_js, format!("{}\n", content))
        .map_err(|e| format!("Error guardando games.js: {}", e))?;
    Ok(())
}

pub fn ensure_thcrap_integrity(game_dir: &Path, game_id: &str) {
    let thcrap_bin = game_dir.join("thcrap/bin");
    if thcrap_bin.exists() {
        let update_json = thcrap_bin.join("update.json");
        let _ = fs::write(&update_json, "[]");

        neutralize_thcrap_updater(&thcrap_bin);

        let keymap_dll = thcrap_bin.join("TouhouKeymap.dll");
        if !keymap_dll.exists() {
            let _ = fs::write(&keymap_dll, TOUHOU_KEYMAP_DLL);
        }
    }

    let config_dir = game_dir.join("thcrap/config");
    let keymap_ini = game_dir.join("TouhouKeymap.ini");

    // Undo only our own previous generic writes for th175. Anything else is
    // pack content or a user map and must be preserved.
    if game_id == "th175" {
        if let Ok(existing) = fs::read_to_string(&keymap_ini) {
            if existing == default_keymap(game_id) {
                let _ = fs::remove_file(&keymap_ini);
            }
        }
        let keymap_js = config_dir.join("keymap.js");
        if let Ok(existing) = fs::read_to_string(&keymap_js) {
            if existing == GENERIC_KEYMAP_JS {
                let _ = fs::remove_file(&keymap_js);
            }
        }
    }

    let rewrite_keymap = should_write_touhou_keymap(game_id)
        && match fs::read_to_string(&keymap_ini) {
            // TH09.5/TH16.5 use `Photo` and TH14.3 uses `Item`, but older
            // launcher builds wrote `Bomb` for every non-TH09.5 title. Repair
            // only that known default; leave user-customised maps untouched.
            Ok(existing) => is_legacy_action_keymap(&existing, game_id),
            Err(_) => !keymap_ini.exists(),
        };
    if rewrite_keymap {
        let _ = fs::write(&keymap_ini, default_keymap(game_id));
    }

    // TH17.5: WASD/JKL through the GetAsyncKeyState plugin.
    let _ = ensure_keystate_plugin(game_dir, game_id);

    // Tasofro titles ignore TouhouKeymap.ini; their native input tables must be
    // patched separately so WASD/JKL actually reach DirectInput.
    let _ = apply_tasofro_keyboard(game_dir, game_id);

    // th075 uses its own config.ini with DirectInput scancodes; patch it
    // directly for modern WASD/JKL.
    if game_id == "th075" {
        let _ = apply_th075_keyboard(game_dir);
    }

    let config_dir = game_dir.join("thcrap/config");
    if config_dir.exists() {
        freeze_thcrap_config(&config_dir);

        let games_js = config_dir.join("games.js");
        let existing = fs::read_to_string(&games_js).ok();
        let needs_repair = match existing.as_deref() {
            Some(content) => !games_js_target_exists(&config_dir, game_id, content),
            None => true,
        };
        if needs_repair {
            if let Some(exe) = choose_games_exe(game_dir, game_id) {
                let _ = write_games_js_entry(&config_dir, game_id, &exe);
            }
        }

        if should_write_touhou_keymap(game_id) {
            let keymap_js = config_dir.join("keymap.js");
            let needs_keymap = match fs::read_to_string(&keymap_js) {
                Ok(content) => !content.contains("base_tsa"),
                Err(_) => true,
            };
            if needs_keymap {
                let _ = fs::write(&keymap_js, GENERIC_KEYMAP_JS);
            }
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

    // Nunca borrar fuera de la carpeta de datos del launcher: GameStatus
    // también detecta instalaciones ajenas (p. ej. TH06 de Steam).
    let root_real = fs::canonicalize(root_dir).unwrap_or_else(|_| root_dir.to_path_buf());
    if !real_path.starts_with(&root_real) || real_path == root_real {
        return Err(format!(
            "{} está instalado fuera del launcher ({}); no se borra automáticamente.",
            game.title,
            real_path.display()
        ));
    }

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

    #[test]
    fn test_thcrap_updater_is_neutralized_and_enforced() {
        let dir = temp_game_dir("updater_freeze");
        let bin = dir.join("thcrap/bin");
        let dll = bin.join("thcrap_update.dll");
        let off = bin.join("thcrap_update.dll.off");
        std::fs::write(&dll, b"updater-v1").unwrap();

        ensure_thcrap_integrity(&dir, "th06");
        assert!(!dll.exists(), "updater dll must be renamed");
        assert_eq!(std::fs::read(&off).unwrap(), b"updater-v1");

        // Idempotent: no dll, the existing .off is left alone.
        ensure_thcrap_integrity(&dir, "th06");
        assert_eq!(std::fs::read(&off).unwrap(), b"updater-v1");

        // Reappearance: thcrap recreated it, enforce again.
        std::fs::write(&dll, b"updater-v2").unwrap();
        ensure_thcrap_integrity(&dir, "th06");
        assert!(!dll.exists());
        assert_eq!(std::fs::read(&off).unwrap(), b"updater-v2");

        let dll64 = bin.join("thcrap_update_64.dll");
        let off64 = bin.join("thcrap_update_64.dll.off");
        std::fs::write(&dll64, b"updater-64").unwrap();
        ensure_thcrap_integrity(&dir, "th06");
        assert!(!dll64.exists());
        assert_eq!(std::fs::read(&off64).unwrap(), b"updater-64");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th175_generic_writes_are_removed_and_not_recreated() {
        let dir = temp_game_dir("th175_clean");
        std::fs::write(dir.join("game.exe"), b"game").unwrap();
        let config = dir.join("thcrap/config");
        let keymap_ini = dir.join("TouhouKeymap.ini");
        let keymap_js = config.join("keymap.js");
        let games_js = config.join("games.js");
        let pack_profile = config.join("thpatch_en.js");
        let pack_games = "{\n  \"th175\": \"../game.exe\",\n  \"th175_custom\": \"../custom.exe\"\n}";
        let pack_profile_content = "{\n  \"console\": false,\n  \"patches\": [\n    { \"archive\": \"repos/thpatch/lang_en/\" }\n  ]\n}\n";
        std::fs::write(&keymap_ini, default_keymap("th175")).unwrap();
        std::fs::write(&keymap_js, GENERIC_KEYMAP_JS).unwrap();
        std::fs::write(&games_js, pack_games).unwrap();
        std::fs::write(&pack_profile, pack_profile_content).unwrap();

        ensure_thcrap_integrity(&dir, "th175");

        assert!(!keymap_ini.exists(), "generic th175 keymap INI must be removed");
        assert!(!keymap_js.exists(), "generic th175 keymap.js must be removed");
        assert_eq!(std::fs::read_to_string(&games_js).unwrap(), pack_games);
        assert_eq!(std::fs::read_to_string(&pack_profile).unwrap(), pack_profile_content);

        // A second launch must not recreate our generic files.
        ensure_thcrap_integrity(&dir, "th175");
        assert!(!keymap_ini.exists());
        assert!(!keymap_js.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th175_custom_keymap_and_keymap_js_are_preserved() {
        let dir = temp_game_dir("th175_custom");
        let config = dir.join("thcrap/config");
        let custom_ini = "[TouhouKeymap]\nEnable Keymapper = 1\n\n[KeySettings]\nUp = 38, 87\n";
        let custom_js = "{\n  \"console\": false,\n  \"patches\": []\n}\n";
        std::fs::write(dir.join("TouhouKeymap.ini"), custom_ini).unwrap();
        std::fs::write(config.join("keymap.js"), custom_js).unwrap();

        ensure_thcrap_integrity(&dir, "th175");

        assert_eq!(std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap(), custom_ini);
        assert_eq!(std::fs::read_to_string(config.join("keymap.js")).unwrap(), custom_js);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_games_js_repairs_missing_target_with_real_exe() {
        let dir = temp_game_dir("games_js_repair");
        std::fs::write(dir.join("game.exe"), b"game").unwrap();
        let games_js = dir.join("thcrap/config/games.js");
        std::fs::write(
            &games_js,
            "{\n  \"th175\": \"../th175.exe\",\n  \"th175_custom\": \"../custom.exe\"\n}\n",
        )
        .unwrap();

        ensure_thcrap_integrity(&dir, "th175");

        let content = std::fs::read_to_string(&games_js).unwrap();
        assert!(content.contains("../game.exe"), "expected real exe: {content}");
        assert!(!content.contains("../th175.exe"), "missing exe was not repaired: {content}");
        assert!(content.contains("th175_custom"), "other entries must be preserved: {content}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_games_js_pack_target_is_preserved() {
        let dir = temp_game_dir("games_js_pack");
        std::fs::write(dir.join("game.exe"), b"game").unwrap();
        let games_js = dir.join("thcrap/config/games.js");
        let pack = "{\n  \"th175\": \"../game.exe\",\n  \"th175_custom\": \"../custom.exe\"\n}";
        std::fs::write(&games_js, pack).unwrap();

        ensure_thcrap_integrity(&dir, "th175");

        assert_eq!(std::fs::read_to_string(&games_js).unwrap(), pack);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_games_js_new_file_uses_game_exe() {
        let dir = temp_game_dir("games_js_new");
        std::fs::write(dir.join("game.exe"), b"game").unwrap();
        let games_js = dir.join("thcrap/config/games.js");

        ensure_thcrap_integrity(&dir, "th175");

        let content = std::fs::read_to_string(&games_js).unwrap();
        assert!(content.contains("\"th175\": \"../game.exe\""), "unexpected games.js: {content}");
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

    #[test]
    fn test_th143_keymap_uses_item_action() {
        let dir = temp_game_dir("th143_new");
        ensure_thcrap_integrity(&dir, "th143");
        let keymap = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();

        // TH14.3 registers `Shot` + `Item` + `Focus`, not `Bomb`.
        assert!(keymap.contains("Shot = 90, 74"), "TH14.3 shot: {keymap}");
        assert!(keymap.contains("Item = 88, 75"), "TH14.3 item/bomb on K: {keymap}");
        assert!(!keymap.contains("Bomb ="), "TH14.3 has no Bomb action: {keymap}");
        assert!(keymap.contains("Focus = 16, 76"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th165_keymap_uses_photo_action() {
        let dir = temp_game_dir("th165_new");
        ensure_thcrap_integrity(&dir, "th165");
        let keymap = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();

        // TH16.5 registers `Shot` + `Photo` + `Focus`; K must hit `Photo`.
        assert!(keymap.contains("Shot = 90, 74"), "TH16.5 shot: {keymap}");
        assert!(keymap.contains("Photo = 88, 75"), "TH16.5 photo on K: {keymap}");
        assert!(!keymap.contains("Bomb ="), "TH16.5 has no Bomb action: {keymap}");
        assert!(keymap.contains("Focus = 16, 76"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th143_and_th165_repair_legacy_bomb_keymap() {
        for game_id in ["th143", "th165"] {
            let dir = temp_game_dir(&format!("{}_legacy", game_id));
            let legacy = "[TouhouKeymap]\nEnable Keymapper = 1\n\n[KeySettings]\n\
Up = 38, 87\nDown = 40, 83\nLeft = 37, 65\nRight = 39, 68\n\
Shot = 90, 74\nBomb = 88, 75\nFocus = 16, 76\n";
            std::fs::write(dir.join("TouhouKeymap.ini"), legacy).unwrap();

            ensure_thcrap_integrity(&dir, game_id);
            let keymap = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();
            assert!(!keymap.contains("Bomb ="), "{game_id} still has Bomb: {keymap}");
            if game_id == "th143" {
                assert!(keymap.contains("Item = 88, 75"), "{game_id}: {keymap}");
            } else {
                assert!(keymap.contains("Photo = 88, 75"), "{game_id}: {keymap}");
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn test_th185_keymap_uses_magic_circle_action() {
        let dir = temp_game_dir("th185_new");
        ensure_thcrap_integrity(&dir, "th185");
        let keymap = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();

        // TH18.5 registers `Shot` + `Magic Circle` + `Focus`; K must hit
        // `Magic Circle`, not the non-existent `Bomb`.
        assert!(keymap.contains("Shot = 90, 74"), "TH18.5 shot: {keymap}");
        assert!(
            keymap.contains("Magic Circle = 88, 75"),
            "TH18.5 ability on X/K: {keymap}"
        );
        assert!(!keymap.contains("Bomb ="), "TH18.5 has no Bomb action: {keymap}");
        assert!(keymap.contains("Focus = 16, 76"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th19_keymap_maps_l_to_c_ability() {
        let dir = temp_game_dir("th19_new");
        ensure_thcrap_integrity(&dir, "th19");
        let keymap = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();

        // TH19: Charge = X/K and Bomb (the C ability) = C/L.
        assert!(keymap.contains("Shot = 90, 74"), "TH19 shot/J: {keymap}");
        assert!(keymap.contains("Charge = 88, 75"), "TH19 charge on X/K: {keymap}");
        assert!(keymap.contains("Bomb = 67, 76"), "TH19 C ability on C/L: {keymap}");
        assert!(!keymap.contains("Charge = 67, 85"), "TH19 old charge: {keymap}");
        assert!(!keymap.contains("Focus = 16, 76"), "L must be free for Bomb: {keymap}");
        assert!(keymap.contains("Focus = 16\n"), "TH19 focus stays on Shift: {keymap}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn tasofro_test_raw() -> Vec<u8> {
        let mut raw = b"\x03\x00\x00\x00key\x40\x00\x00\x08".to_vec();
        for _ in 0..2 {
            raw.extend_from_slice(b"\x40\x00\x00\x08\x02\x00\x00\x00\x02\x00\x00\x05\x00\x00\x00\x00");
            for (name, value) in [
                ("right", 0xcdu32),
                ("down", 0xd0),
                ("left", 0xcb),
                ("up", 0xc8),
                ("b0", 0x2c),
                ("b1", 0x2d),
                ("b2", 0x2e),
                ("b3", 0x1e),
                ("b4", 0x1f),
                ("b10", 0x01),
            ] {
                raw.extend_from_slice(name.as_bytes());
                raw.extend_from_slice(&[0x02, 0x00, 0x00, 0x05]);
                raw.extend_from_slice(&(value as i32).to_le_bytes());
            }
        }
        raw.resize(0x300, 0);
        raw
    }

    fn write_system_dat(path: &Path, raw: &[u8]) {
        use std::io::Write;
        let mut encoder =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(raw).unwrap();
        let compressed = encoder.finish().unwrap();
        let mut out = (raw.len() as u32).to_le_bytes().to_vec();
        out.extend_from_slice(&compressed);
        std::fs::write(path, out).unwrap();
    }

    fn read_system_dat(path: &Path) -> Vec<u8> {
        use std::io::Read;
        let data = std::fs::read(path).unwrap();
        let mut decoder = flate2::read::ZlibDecoder::new(&data[4..]);
        let mut raw = Vec::new();
        decoder.read_to_end(&mut raw).unwrap();
        raw
    }

    /// Real th075 P1/P2 blocks plus the 10-byte option tail, as documented in
    /// the contract (90 B total).
    fn th075_real_config() -> Vec<u8> {
        let p1 = [0xffu32, 0x22, 0x24, 0x15, 0x31, 0x10, 0x11, 0x12, 0x20, 0x57];
        let p2 = [0xffu32, 0xcb, 0xcd, 0xc8, 0xd0, 0x19, 0x91, 0x1a, 0x1b, 0x58];
        let mut data = Vec::with_capacity(TH075_CFG_SIZE_REAL);
        for value in p1.iter().chain(p2.iter()) {
            data.extend_from_slice(&value.to_le_bytes());
        }
        data.extend_from_slice(&[0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x64, 0x64]);
        assert_eq!(data.len(), TH075_CFG_SIZE_REAL);
        data
    }

    fn th075_modern_config() -> Vec<u8> {
        let p2 = [0xffu32, 0xcb, 0xcd, 0xc8, 0xd0, 0x19, 0x91, 0x1a, 0x1b, 0x58];
        let mut data = Vec::with_capacity(TH075_CFG_SIZE_REAL);
        for value in TH075_MODERN_P1.iter().chain(p2.iter()) {
            data.extend_from_slice(&value.to_le_bytes());
        }
        data.extend_from_slice(&[0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x64, 0x64]);
        assert_eq!(data.len(), TH075_CFG_SIZE_REAL);
        data
    }

    fn th145_test_raw() -> Vec<u8> {
        let mut raw = b"BEFORE-SECTION\x00\x01\x02\x03".to_vec();
        raw.extend_from_slice(
            b"\x10\x00\x00\x08\x0a\x00\x00\x00key_assign@\x00\x00\x08\x0f\x00\x00\x00",
        );
        let legacy: [i32; 15] = [
            0xc8, 0xd0, 0xcb, 0xcd, 0x2c, 0x2d, 0x2e, 0x1e, 0x1f, 0x20, 0x01, -1, -1, -1, -1,
        ];
        for (index, value) in legacy.iter().enumerate() {
            raw.extend_from_slice(&[0x02, 0x00, 0x00, 0x05]);
            raw.extend_from_slice(&(index as i32).to_le_bytes());
            raw.extend_from_slice(&[0x02, 0x00, 0x00, 0x05]);
            raw.extend_from_slice(&value.to_le_bytes());
        }
        raw.extend_from_slice(b"AFTER-SECTION");
        raw.resize(raw.len() + 32, 0xaa);
        raw
    }

    fn th145_modern_raw() -> Vec<u8> {
        let mut raw = th145_test_raw();
        for (index, value) in [
            DIK_W, DIK_S, DIK_A, DIK_D, DIK_J, DIK_K, DIK_L, DIK_U, DIK_I, DIK_O,
        ]
        .iter()
        .enumerate()
        {
            th145_set_value(&mut raw, index, *value);
        }
        raw
    }

    /// Modern (launcher-written) key@ map, used to exercise the self-heal.
    fn tasofro_modern_raw() -> Vec<u8> {
        let mut raw = tasofro_test_raw();
        for (name, dik) in TASOFRO_KEYS {
            let mut pos = 0;
            while let Some(found) = find_bytes(&raw, name, pos, raw.len()) {
                let after = found + name.len();
                if raw[after..after + 4] == [0x02, 0x00, 0x00, 0x05] {
                    raw[after + 4..after + 8].copy_from_slice(&dik.to_le_bytes());
                }
                pos = after;
            }
        }
        raw
    }

    fn th145_key_assign_value(raw: &[u8], index: usize) -> i32 {
        let name = find_bytes(raw, b"key_assign@", 0, raw.len()).unwrap();
        let entries = name + b"key_assign@".len() + 7;
        let offset = entries + index * 16;
        i32::from_le_bytes(raw[offset + 12..offset + 16].try_into().unwrap())
    }

    fn th145_set_value(raw: &mut [u8], index: usize, value: i32) {
        let name = find_bytes(raw, b"key_assign@", 0, raw.len()).unwrap();
        let entries = name + b"key_assign@".len() + 7;
        let offset = entries + index * 16 + 12;
        raw[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn write_container_with_header(path: &Path, raw: &[u8], header: u32) {
        use std::io::Write;
        let mut encoder =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(raw).unwrap();
        let compressed = encoder.finish().unwrap();
        let mut out = header.to_le_bytes().to_vec();
        out.extend_from_slice(&compressed);
        std::fs::write(path, out).unwrap();
    }

    #[test]
    fn test_th123_modern_profile_is_restored_and_user_map_kept() {
        let dir = temp_game_dir("th123_restore");
        std::fs::create_dir_all(dir.join("profile")).unwrap();
        let mut pf = vec![0x5au8; 0x80];
        for (i, v) in TH123_MODERN_KEYS.iter().enumerate() {
            pf[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        std::fs::write(dir.join("profile/profile1p.pf"), &pf).unwrap();
        // A user-customised map (one slot changed) must stay untouched.
        let mut user = pf.clone();
        user[4..8].copy_from_slice(&0x13u32.to_le_bytes());
        std::fs::write(dir.join("profile/profile2p.pf"), &user).unwrap();

        apply_tasofro_keyboard(&dir, "th123").unwrap();

        let patched = std::fs::read(dir.join("profile/profile1p.pf")).unwrap();
        for (index, expected) in TH105_FACTORY_KEYS.iter().enumerate() {
            let got = u32::from_le_bytes(patched[index * 4..index * 4 + 4].try_into().unwrap());
            assert_eq!(got, *expected, "factory slot {}", index);
        }
        assert_eq!(&patched[48..], &pf[48..], "decks and stats after the table stay");
        assert_eq!(std::fs::read(dir.join("profile/profile2p.pf")).unwrap(), user);

        // Idempotent: a second pass leaves the factory profile alone.
        apply_tasofro_keyboard(&dir, "th123").unwrap();
        assert_eq!(std::fs::read(dir.join("profile/profile1p.pf")).unwrap(), patched);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th135_is_untouched_pending_factory_bytes() {
        let dir = temp_game_dir("th135_pending");
        apply_tasofro_keyboard(&dir, "th135").unwrap();
        assert!(
            !dir.join("system.dat").exists(),
            "th135 must not seed a system.dat while factory bytes are pending"
        );

        let raw = tasofro_modern_raw();
        write_system_dat(&dir.join("system.dat"), &raw);
        apply_tasofro_keyboard(&dir, "th135").unwrap();
        assert_eq!(read_system_dat(&dir.join("system.dat")), raw);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th155_modern_system_dat_is_restored_to_factory() {
        let dir = temp_game_dir("th155_restore");
        let raw = tasofro_modern_raw();
        write_system_dat(&dir.join("system.dat"), &raw);

        apply_tasofro_keyboard(&dir, "th155").unwrap();

        let patched = read_system_dat(&dir.join("system.dat"));
        assert_eq!(patched.len(), raw.len(), "system.dat must keep its size");
        for (name, expected) in TH155_FACTORY_KEYS {
            let found = find_bytes(&patched, name, 0, patched.len()).unwrap();
            let after = found + name.len();
            let value = i32::from_le_bytes(patched[after + 4..after + 8].try_into().unwrap());
            assert_eq!(value, expected, "{}", String::from_utf8_lossy(name));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th155_factory_system_dat_is_noop() {
        let dir = temp_game_dir("th155_factory_noop");
        let raw = tasofro_test_raw();
        write_system_dat(&dir.join("system.dat"), &raw);

        apply_tasofro_keyboard(&dir, "th155").unwrap();

        assert_eq!(read_system_dat(&dir.join("system.dat")), raw);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th185_and_th19_repair_legacy_keymaps() {
        // TH18.5: old launcher default had Bomb instead of Magic Circle.
        let dir = temp_game_dir("th185_legacy");
        let legacy = "[TouhouKeymap]\nEnable Keymapper = 1\n\n[KeySettings]\n\
Up = 38, 87\nDown = 40, 83\nLeft = 37, 65\nRight = 39, 68\n\
Shot = 90, 74\nBomb = 88, 75\nFocus = 16, 76\n";
        std::fs::write(dir.join("TouhouKeymap.ini"), legacy).unwrap();
        ensure_thcrap_integrity(&dir, "th185");
        let keymap = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();
        assert!(!keymap.contains("Bomb ="), "th185 still has Bomb: {keymap}");
        assert!(keymap.contains("Magic Circle = 88, 75"), "th185: {keymap}");
        let _ = std::fs::remove_dir_all(&dir);

        // TH19: old launcher default swapped Charge/Bomb and used L for focus.
        let dir = temp_game_dir("th19_legacy");
        let legacy = "[TouhouKeymap]\nEnable Keymapper = 1\n\n[KeySettings]\n\
Up = 38, 87\nDown = 40, 83\nLeft = 37, 65\nRight = 39, 68\n\
Shot = 90, 74\nBomb = 88, 75\nFocus = 16, 76\nCharge = 67, 85\n";
        std::fs::write(dir.join("TouhouKeymap.ini"), legacy).unwrap();
        ensure_thcrap_integrity(&dir, "th19");
        let keymap = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();
        assert!(keymap.contains("Charge = 88, 75"), "th19 charge: {keymap}");
        assert!(keymap.contains("Bomb = 67, 76"), "th19 C/L ability: {keymap}");
        assert!(!keymap.contains("Charge = 67, 85"), "th19 old charge: {keymap}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th105_modern_profile_is_restored_to_factory() {
        let dir = temp_game_dir("th105_restore");
        std::fs::create_dir_all(dir.join("profile")).unwrap();
        let mut pf = vec![0xa5u8; 0x30];
        for (i, v) in TH123_MODERN_KEYS.iter().enumerate() {
            pf[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        std::fs::write(dir.join("profile/Profile1P.dat"), &pf).unwrap();

        apply_tasofro_keyboard(&dir, "th105").unwrap();

        let patched = std::fs::read(dir.join("profile/Profile1P.dat")).unwrap();
        let read = |i: usize| {
            u32::from_le_bytes(patched[i * 4..i * 4 + 4].try_into().unwrap())
        };
        for (index, expected) in TH105_FACTORY_KEYS.iter().enumerate() {
            assert_eq!(read(index), *expected, "factory slot {}", index);
        }
        assert_eq!(&patched[48..], &pf[48..], "bytes after the 12-i32 table stay");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th105_factory_profile_is_noop() {
        let dir = temp_game_dir("th105_factory_noop");
        std::fs::create_dir_all(dir.join("profile")).unwrap();
        let mut pf = vec![0u8; 0x30];
        for (i, v) in TH105_FACTORY_KEYS.iter().enumerate() {
            pf[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        std::fs::write(dir.join("profile/Profile1P.dat"), &pf).unwrap();

        apply_tasofro_keyboard(&dir, "th105").unwrap();

        assert_eq!(std::fs::read(dir.join("profile/Profile1P.dat")).unwrap(), pf);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th075_config_is_never_touched() {
        let dir = temp_game_dir("th075_never_touch");
        let mut legacy_40 = vec![0u8; TH075_CFG_SIZE];
        for (i, v) in [
            TH075_MARKER, 0xc8, 0xd0, 0xcb, 0xcd, 0x2c, 0x2d, 0x2e, 0x19, 0x57,
        ]
        .iter()
        .enumerate()
        {
            legacy_40[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        let mut custom = th075_real_config();
        custom[4 * 4..4 * 4 + 4].copy_from_slice(&0x32u32.to_le_bytes());
        let fixtures = [
            ("factory_90", th075_real_config()),
            ("modern_90", th075_modern_config()),
            ("custom_90", custom),
            ("legacy_40", legacy_40),
            ("zeros_90", vec![0u8; TH075_CFG_SIZE_REAL]),
        ];
        for (tag, original) in fixtures {
            let path = dir.join(format!("config_{}.ini", tag));
            std::fs::write(&path, &original).unwrap();
            apply_th075_keyboard(&dir).unwrap();
            assert_eq!(
                std::fs::read(&path).unwrap(),
                original,
                "{} must remain byte-identical",
                tag
            );
            assert!(!patch_th075_config_ini(&path).unwrap(), "{} must be a no-op", tag);
            let _ = std::fs::remove_file(&path);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th105_keymap_uses_charge_action() {
        let dir = temp_game_dir("th105_new");
        ensure_thcrap_integrity(&dir, "th105");
        let keymap = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();

        // TH10.5 declares `Shot`, `Bomb`, `Charge`, `Focus`.
        assert!(keymap.contains("Shot = 90, 74"), "TH10.5 shot: {keymap}");
        assert!(keymap.contains("Bomb = 88, 75"), "TH10.5 bomb on X: {keymap}");
        assert!(keymap.contains("Charge = 67, 76"), "TH10.5 charge on C/L: {keymap}");
        assert!(!keymap.contains("Focus = 16, 76"), "L must be free for Charge: {keymap}");
        assert!(keymap.contains("Focus = 16\n"), "TH10.5 focus stays on Shift: {keymap}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th105_repair_legacy_keymap() {
        let dir = temp_game_dir("th105_legacy");
        let legacy = "[TouhouKeymap]\nEnable Keymapper = 1\n\n[KeySettings]\n\
Up = 38, 87\nDown = 40, 83\nLeft = 37, 65\nRight = 39, 68\n\
Shot = 90, 74\nBomb = 88, 75\nFocus = 16, 76\nCharge = 67, 85\n";
        std::fs::write(dir.join("TouhouKeymap.ini"), legacy).unwrap();
        ensure_thcrap_integrity(&dir, "th105");
        let keymap = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();
        assert!(keymap.contains("Bomb = 88, 75"), "th105 bomb: {keymap}");
        assert!(keymap.contains("Charge = 67, 76"), "th105 charge: {keymap}");
        assert!(!keymap.contains("Charge = 67, 85"), "th105 old charge: {keymap}");
        assert!(!keymap.contains("Focus = 16, 76"), "th105 L collision: {keymap}");
        assert!(keymap.contains("Focus = 16\n"), "th105 focus on Shift: {keymap}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th145_profile_factory_is_noop() {
        let dir = temp_game_dir("th145_profile_factory");
        std::fs::create_dir_all(dir.join("profile")).unwrap();
        let original = th145_test_raw();
        write_system_dat(&dir.join("profile/Default.prf"), &original);

        apply_tasofro_keyboard(&dir, "th145").unwrap();

        assert_eq!(read_system_dat(&dir.join("profile/Default.prf")), original);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th145_profile_modern_is_restored_to_factory() {
        let dir = temp_game_dir("th145_profile_restore");
        std::fs::create_dir_all(dir.join("profile")).unwrap();
        let factory = th145_test_raw();
        let modern = th145_modern_raw();
        write_system_dat(&dir.join("profile/Default.prf"), &modern);

        apply_tasofro_keyboard(&dir, "th145").unwrap();

        let patched = read_system_dat(&dir.join("profile/Default.prf"));
        assert_eq!(patched, factory, "modern key_assign@ must be restored");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th145_profile_custom_key_is_preserved() {
        let dir = temp_game_dir("th145_profile_custom");
        std::fs::create_dir_all(dir.join("profile")).unwrap();
        let path = dir.join("profile/Default.prf");
        let mut custom = th145_test_raw();
        // index 4 = 0x2A instead of the factory 0x2C.
        th145_set_value(&mut custom, 4, 0x2a);
        write_system_dat(&path, &custom);
        let before = std::fs::read(&path).unwrap();

        let changed = patch_th145_profile(&path).unwrap();

        assert!(!changed, "custom key_assign@ must not be rewritten");
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(read_system_dat(&path), custom);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th145_profile_preserves_compressed_length_header() {
        use std::io::Write;
        let dir = temp_game_dir("th145_profile_compressed_header");
        std::fs::create_dir_all(dir.join("profile")).unwrap();
        let path = dir.join("profile/Default.prf");
        let raw = th145_modern_raw();
        let mut encoder =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(&raw).unwrap();
        let compressed = encoder.finish().unwrap();
        let mut data = (compressed.len() as u32).to_le_bytes().to_vec();
        data.extend_from_slice(&compressed);
        std::fs::write(&path, data).unwrap();

        apply_tasofro_keyboard(&dir, "th145").unwrap();

        let patched_file = std::fs::read(&path).unwrap();
        let header = u32::from_le_bytes(patched_file[0..4].try_into().unwrap());
        assert_eq!(
            header,
            (patched_file.len() - 4) as u32,
            "compressed-length header convention must be preserved"
        );
        let patched_raw = read_system_dat(&path);
        for (index, value) in [
            0xc8, 0xd0, 0xcb, 0xcd, 0x2c, 0x2d, 0x2e, 0x1e, 0x1f, 0x20,
        ]
        .iter()
        .enumerate()
        {
            assert_eq!(th145_key_assign_value(&patched_raw, index), *value);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th145_profile_preserves_raw_length_header() {
        let dir = temp_game_dir("th145_profile_raw_header");
        std::fs::create_dir_all(dir.join("profile")).unwrap();
        let path = dir.join("profile/Default.prf");
        let raw = th145_modern_raw();
        write_system_dat(&path, &raw);

        apply_tasofro_keyboard(&dir, "th145").unwrap();

        let patched_file = std::fs::read(&path).unwrap();
        let header = u32::from_le_bytes(patched_file[0..4].try_into().unwrap());
        assert_eq!(
            header,
            raw.len() as u32,
            "raw-length header convention must be preserved"
        );
        let patched_raw = read_system_dat(&path);
        assert_eq!(th145_key_assign_value(&patched_raw, 0), 0xc8);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th145_profile_ambiguous_header_is_rejected() {
        use std::io::Write;
        let dir = temp_game_dir("th145_profile_ambiguous_header");
        std::fs::create_dir_all(dir.join("profile")).unwrap();
        let path = dir.join("profile/Default.prf");
        let raw = th145_test_raw();
        let mut encoder =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(&raw).unwrap();
        let compressed = encoder.finish().unwrap();
        let raw_len = raw.len() as u32;
        assert!(raw_len as usize > compressed.len());
        let mut file = raw_len.to_le_bytes().to_vec();
        file.extend_from_slice(&compressed);
        // Pad the payload so payload_len == raw_len == header.
        file.resize(4 + raw_len as usize, 0);
        std::fs::write(&path, &file).unwrap();
        let before = std::fs::read(&path).unwrap();

        let error = patch_th145_profile(&path).unwrap_err();

        assert!(error.contains("ambiguo"), "unexpected error: {error}");
        assert_eq!(std::fs::read(&path).unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th145_profile_invalid_header_is_rejected() {
        let dir = temp_game_dir("th145_profile_invalid_header");
        std::fs::create_dir_all(dir.join("profile")).unwrap();
        let path = dir.join("profile/Default.prf");
        let raw = th145_test_raw();
        write_container_with_header(&path, &raw, 0xdead_beef);
        let before = std::fs::read(&path).unwrap();

        let error = patch_th145_profile(&path).unwrap_err();

        assert!(error.contains("inválido"), "unexpected error: {error}");
        assert_eq!(std::fs::read(&path).unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th145_profile_is_idempotent() {
        let dir = temp_game_dir("th145_profile_idempotent");
        std::fs::create_dir_all(dir.join("profile")).unwrap();
        let path = dir.join("profile/Default.prf");
        write_system_dat(&path, &th145_modern_raw());

        apply_tasofro_keyboard(&dir, "th145").unwrap();
        let first = std::fs::read(&path).unwrap();
        let changed_again = patch_th145_profile(&path).unwrap();
        let second = std::fs::read(&path).unwrap();

        assert!(!changed_again, "second pass must not report a change");
        assert_eq!(first, second, "second pass must not rewrite bytes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th145_profile_without_key_assign_errors() {
        let dir = temp_game_dir("th145_profile_no_key_assign");
        std::fs::create_dir_all(dir.join("profile")).unwrap();
        let path = dir.join("profile/Default.prf");
        let original = b"NO-KEY-ASSIGN-SECTION\x00\x01\x02\x03".repeat(4);
        write_system_dat(&path, &original);

        let error = patch_th145_profile(&path).unwrap_err();

        assert!(
            error.contains("key_assign@"),
            "error must mention key_assign@: {error}"
        );
        assert_eq!(read_system_dat(&path), original);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th145_profile_with_fewer_than_ten_entries_is_rejected() {
        let dir = temp_game_dir("th145_profile_short_count");
        std::fs::create_dir_all(dir.join("profile")).unwrap();
        let path = dir.join("profile/Default.prf");
        let mut raw = th145_test_raw();
        let name = find_bytes(&raw, b"key_assign@", 0, raw.len()).unwrap();
        let after = name + b"key_assign@".len();
        raw[after + 3..after + 7].copy_from_slice(&5u32.to_le_bytes());
        write_system_dat(&path, &raw);
        let before = std::fs::read(&path).unwrap();

        let error = patch_th145_profile(&path).unwrap_err();

        assert!(error.contains("al menos 10"), "unexpected error: {error}");
        assert_eq!(std::fs::read(&path).unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th105_keymap_without_charge_is_repaired() {
        let dir = temp_game_dir("th105_no_charge");
        let legacy = "[TouhouKeymap]\nEnable Keymapper = 1\n\n[KeySettings]\n\
Up = 38, 87\nDown = 40, 83\nLeft = 37, 65\nRight = 39, 68\n\
Shot = 90, 74\nBomb = 88, 75\nFocus = 16, 76\n";
        std::fs::write(dir.join("TouhouKeymap.ini"), legacy).unwrap();

        ensure_thcrap_integrity(&dir, "th105");

        let keymap = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();
        assert!(keymap.contains("Charge = 67, 76"), "th105 charge: {keymap}");
        assert!(keymap.contains("Focus = 16\n"), "th105 focus: {keymap}");
        assert!(
            !keymap.contains("Focus = 16, 76"),
            "th105 L collision must be gone: {keymap}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th105_keymap_with_enable_off_is_preserved() {
        let dir = temp_game_dir("th105_enable_off");
        let custom = "[TouhouKeymap]\nEnable Keymapper = 0\n\n[KeySettings]\n\
Up = 38, 87\nDown = 40, 83\nLeft = 37, 65\nRight = 39, 68\n\
Shot = 90, 74\nBomb = 88, 75\nFocus = 16, 76\n";
        std::fs::write(dir.join("TouhouKeymap.ini"), custom).unwrap();

        ensure_thcrap_integrity(&dir, "th105");

        let keymap = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();
        assert_eq!(keymap, custom, "Enable Keymapper = 0 must be treated as user");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th105_intermediate_default_is_repaired() {
        let dir = temp_game_dir("th105_intermediate");
        let intermediate = "[TouhouKeymap]\nEnable Keymapper = 1\n\n[KeySettings]\n\
Up = 38, 87\nDown = 40, 83\nLeft = 37, 65\nRight = 39, 68\n\
Shot = 90, 74\nBomb = 88, 75\nCharge = 67, 76\nFocus = 16, 76\n";
        std::fs::write(dir.join("TouhouKeymap.ini"), intermediate).unwrap();

        ensure_thcrap_integrity(&dir, "th105");

        let keymap = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();
        assert!(keymap.contains("Charge = 67, 76"), "th105 charge: {keymap}");
        assert!(keymap.contains("Focus = 16\n"), "th105 focus: {keymap}");
        assert!(
            !keymap.contains("Focus = 16, 76"),
            "intermediate L collision must be repaired: {keymap}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th105_custom_keymap_is_preserved() {
        let dir = temp_game_dir("th105_custom");
        let custom = "[TouhouKeymap]\nEnable Keymapper = 1\n\n[KeySettings]\n\
Up = 38, 87\nDown = 40, 83\nLeft = 37, 65\nRight = 39, 68\n\
Shot = 90, 84\nBomb = 88, 75\nFocus = 16, 76\n";
        std::fs::write(dir.join("TouhouKeymap.ini"), custom).unwrap();

        ensure_thcrap_integrity(&dir, "th105");

        let keymap = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();
        assert_eq!(keymap, custom, "user keymap must not be touched");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th105_keymap_is_idempotent() {
        let dir = temp_game_dir("th105_idempotent");
        ensure_thcrap_integrity(&dir, "th105");
        let first = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();
        ensure_thcrap_integrity(&dir, "th105");
        let second = std::fs::read_to_string(dir.join("TouhouKeymap.ini")).unwrap();
        assert_eq!(first, second, "second launch must not rewrite the keymap");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_input_shim_is_deployed_with_asset_bytes() {
        let dir = temp_game_dir("input_shim_new");
        assert!(ensure_input_shim_compatibility(&dir, "th175"));
        let installed = std::fs::read(dir.join("dinput8.dll")).unwrap();
        assert_eq!(installed, DINPUT8_SHIM_DLL);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_input_shim_is_idempotent() {
        let dir = temp_game_dir("input_shim_idempotent");
        assert!(ensure_input_shim_compatibility(&dir, "th175"));
        let first = std::fs::read(dir.join("dinput8.dll")).unwrap();
        assert!(
            ensure_input_shim_compatibility(&dir, "th175"),
            "second call must succeed"
        );
        assert_eq!(std::fs::read(dir.join("dinput8.dll")).unwrap(), first);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_foreign_input_shim_is_never_overwritten() {
        let dir = temp_game_dir("input_shim_foreign");
        let foreign = b"not our dinput8 shim";
        std::fs::write(dir.join("dinput8.dll"), foreign).unwrap();

        assert!(!ensure_input_shim_compatibility(&dir, "th175"));
        assert_eq!(std::fs::read(dir.join("dinput8.dll")).unwrap(), foreign);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_keystate_plugin_only_for_th175() {
        let dir = temp_game_dir("keystate_th175");
        assert!(ensure_keystate_plugin(&dir, "th175"));
        let dest = dir.join("thcrap/bin/touhou_keystate.dll");
        assert_eq!(std::fs::read(&dest).unwrap(), KEYSTATE_PLUGIN_DLL);
        // Idempotent.
        assert!(ensure_keystate_plugin(&dir, "th175"));

        // An older build of ours is upgraded.
        std::fs::write(&dest, b"MZ old TouhouKeystateVersion\x00").unwrap();
        assert!(ensure_keystate_plugin(&dir, "th175"));
        assert_eq!(std::fs::read(&dest).unwrap(), KEYSTATE_PLUGIN_DLL);

        // A foreign file with the same name is never overwritten.
        std::fs::write(&dest, b"foreign").unwrap();
        assert!(!ensure_keystate_plugin(&dir, "th175"));
        assert_eq!(std::fs::read(&dest).unwrap(), b"foreign");

        // Other titles never get it.
        let other = temp_game_dir("keystate_th15");
        assert!(!ensure_keystate_plugin(&other, "th15"));
        assert!(!other.join("thcrap/bin/touhou_keystate.dll").exists());

        // Without thcrap/bin nothing is created.
        let bare = std::env::temp_dir().join(format!("keystate_bare_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&bare);
        std::fs::create_dir_all(&bare).unwrap();
        assert!(!ensure_keystate_plugin(&bare, "th175"));
        for d in [dir, other, bare] {
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    #[test]
    fn test_older_launcher_shim_is_upgraded() {
        let dir = temp_game_dir("input_shim_upgrade");
        // Any build of our own proxy exports TouhouShimVersion. Older builds
        // (v1 lacked the COM entry point TH10.5/TH12.3 need) are upgraded.
        let previous = b"MZ old build TouhouShimVersion\x00";
        std::fs::write(dir.join("dinput8.dll"), previous).unwrap();

        assert!(ensure_input_shim_compatibility(&dir, "th105"));
        assert_eq!(std::fs::read(dir.join("dinput8.dll")).unwrap(), DINPUT8_SHIM_DLL);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_uppercase_foreign_input_shim_is_never_overwritten() {
        let dir = temp_game_dir("input_shim_uppercase_foreign");
        let foreign = b"foreign uppercase dinput8";
        std::fs::write(dir.join("DINPUT8.DLL"), foreign).unwrap();

        assert!(!ensure_input_shim_compatibility(&dir, "th175"));
        assert_eq!(std::fs::read(dir.join("DINPUT8.DLL")).unwrap(), foreign);
        assert!(
            !dir.join("dinput8.dll").exists(),
            "must not create a lowercase dinput8.dll next to the foreign one"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_uppercase_asset_is_idempotent() {
        let dir = temp_game_dir("input_shim_uppercase_asset");
        std::fs::write(dir.join("DINPUT8.DLL"), DINPUT8_SHIM_DLL).unwrap();

        assert!(ensure_input_shim_compatibility(&dir, "th175"));
        assert_eq!(
            std::fs::read(dir.join("DINPUT8.DLL")).unwrap(),
            DINPUT8_SHIM_DLL
        );
        assert!(
            !dir.join("dinput8.dll").exists(),
            "must not write a lowercase dinput8.dll when the asset already exists"
        );
        let matching_count = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case("dinput8.dll")
            })
            .count();
        assert_eq!(matching_count, 1, "uppercase asset must not be duplicated");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_one_foreign_variant_blocks_identical_variant() {
        let dir = temp_game_dir("input_shim_mixed_variants");
        let foreign = b"foreign uppercase dinput8";
        std::fs::write(dir.join("dinput8.dll"), DINPUT8_SHIM_DLL).unwrap();
        std::fs::write(dir.join("DINPUT8.DLL"), foreign).unwrap();

        assert!(!ensure_input_shim_compatibility(&dir, "th175"));
        assert_eq!(
            std::fs::read(dir.join("dinput8.dll")).unwrap(),
            DINPUT8_SHIM_DLL
        );
        assert_eq!(std::fs::read(dir.join("DINPUT8.DLL")).unwrap(), foreign);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_input_shim_map_titles() {
        let default_map = input_shim_map("th135").unwrap();
        assert_eq!(input_shim_map("th105"), Some(default_map));
        assert_eq!(input_shim_map("th123"), Some(default_map));
        assert_eq!(input_shim_map("th145"), Some(default_map));

        let th075 = input_shim_map("th075").unwrap();
        assert!(th075.contains("U=0x2F"));
        assert!(!th075.contains("U=0x1E"));

        let th155 = input_shim_map("th155").unwrap();
        assert!(th155.contains("U=0x1E"));
        assert!(th155.contains("I=0x1F"));
        assert!(th155.contains("O=0x00"));

        let th09 = input_shim_map("th09").unwrap();
        for entry in ["W=0xC8", "J=0x2C", "K=0x2D", "L=0x2A", "U=0x2E", "I=0x00", "O=0x00"] {
            assert!(th09.contains(entry), "th09 INI sin {entry}: {th09}");
        }

        assert_eq!(input_shim_map("th175"), None);
        assert_eq!(input_shim_map("th06"), None);
        assert_eq!(input_shim_map("th12"), None);
    }

    #[test]
    fn test_th135_writes_default_input_shim_ini() {
        let dir = temp_game_dir("input_shim_ini_th135");
        assert!(ensure_input_shim_compatibility(&dir, "th135"));

        assert!(
            dir.join("dinput8.dll").exists(),
            "a fresh INI must be accompanied by the shim DLL"
        );
        let ini = std::fs::read_to_string(dir.join("touhou_input_shim.ini")).unwrap();
        assert!(ini.starts_with("; generated by touhou-launcher\n[map]\n"));
        for line in [
            "W=0xC8", "A=0xCB", "S=0xD0", "D=0xCD", "J=0x2C", "K=0x2D",
            "L=0x2E", "U=0x1E", "I=0x1F", "O=0x20",
        ] {
            assert!(ini.contains(line), "th135 INI missing {line}: {ini}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th075_writes_its_input_shim_ini() {
        let dir = temp_game_dir("input_shim_ini_th075");
        assert!(ensure_input_shim_compatibility(&dir, "th075"));

        let ini = std::fs::read_to_string(dir.join("touhou_input_shim.ini")).unwrap();
        assert!(ini.starts_with("; generated by touhou-launcher\n[map]\n"));
        for line in ["D=0xCD", "U=0x2F", "I=0x00", "O=0x00"] {
            assert!(ini.contains(line), "th075 INI missing {line}: {ini}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th155_writes_o_disabled_input_shim_ini() {
        let dir = temp_game_dir("input_shim_ini_th155");
        assert!(ensure_input_shim_compatibility(&dir, "th155"));

        let ini = std::fs::read_to_string(dir.join("touhou_input_shim.ini")).unwrap();
        assert!(ini.starts_with("; generated by touhou-launcher\n[map]\n"));
        assert!(ini.contains("O=0x00"), "th155 INI: {ini}");
        assert!(ini.contains("U=0x1E"), "th155 INI: {ini}");
        assert!(ini.contains("I=0x1F"), "th155 INI: {ini}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_th175_does_not_write_input_shim_ini() {
        let dir = temp_game_dir("input_shim_ini_th175");
        assert!(ensure_input_shim_compatibility(&dir, "th175"));
        assert!(dir.join("dinput8.dll").exists());
        assert!(
            !dir.join("touhou_input_shim.ini").exists(),
            "th175 must never receive the input shim INI"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_existing_input_shim_ini_is_never_overwritten() {
        let dir = temp_game_dir("input_shim_ini_custom");
        let custom = "; user map\n[map]\nW=0x2F\n";
        std::fs::write(dir.join("touhou_input_shim.ini"), custom).unwrap();

        assert!(ensure_input_shim_compatibility(&dir, "th135"));

        assert_eq!(
            std::fs::read_to_string(dir.join("touhou_input_shim.ini")).unwrap(),
            custom,
            "a user-customised INI must be preserved"
        );
        assert!(
            dir.join("dinput8.dll").exists(),
            "the DLL must still be deployed when a custom INI is preserved"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn test_input_shim_ini_failure_blocks_dll_deployment() {
        use std::os::unix::fs::symlink;

        let dir = temp_game_dir("input_shim_ini_failure");
        // Symlink colgante: `exists()` devuelve false, pero `fs::write` falla
        // porque el directorio destino no existe. Simula un fallo de escritura
        // del INI sin impedir que se pudiera escribir el DLL.
        symlink(
            dir.join("missing-dir").join("touhou_input_shim.ini"),
            dir.join("touhou_input_shim.ini"),
        )
        .unwrap();

        assert!(!ensure_input_shim_compatibility(&dir, "th135"));
        assert!(
            !dir.join("dinput8.dll").exists(),
            "a failed INI write must not leave the shim DLL deployed"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
