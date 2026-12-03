use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameConfig {
    pub game_id: String,
    pub display_mode: String, // "fullscreen_fsr", "fullscreen_int", "window_1280", "window_960", "window_640"
    #[serde(default = "default_lang")]
    pub lang: String,         // "es", "en", "ja"
    pub color_32bit: bool,
    pub fps_60: bool,
    pub bgm_volume: u8, // 0..100
    pub se_volume: u8,  // 0..100
    pub pad_deadzone: u16, // 400, 600, 800
}

fn default_lang() -> String {
    "es".to_string()
}

impl GameConfig {
    pub fn default_for(game_id: &str) -> Self {
        Self {
            game_id: game_id.to_string(),
            display_mode: "fullscreen_fsr".to_string(),
            lang: "es".to_string(),
            color_32bit: true,
            fps_60: true,
            bgm_volume: 100,
            se_volume: 100,
            pad_deadzone: 600,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GameStats {
    #[serde(default)]
    pub play_time_seconds: u64,
    #[serde(default)]
    pub high_score: u64,
    #[serde(default)]
    pub last_played: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LauncherSettings {
    pub configs: HashMap<String, GameConfig>,
    #[serde(default)]
    pub stats: HashMap<String, GameStats>,
}

pub fn current_timestamp_iso() -> String {
    std::process::Command::new("date")
        .arg("+%Y-%m-%dT%H:%M:%SZ")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|_| {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            format!("{}", secs)
        })
}

impl LauncherSettings {
    pub fn load(path: &Path) -> Self {
        if path.exists() {
            if let Ok(content) = fs::read_to_string(path) {
                if let Ok(settings) = serde_json::from_str::<LauncherSettings>(&content) {
                    return settings;
                }
            }
        }
        Self::default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Error serializando configuraciones: {}", e))?;
        fs::write(path, json)
            .map_err(|e| format!("Error guardando configuraciones: {}", e))?;
        Ok(())
    }

    pub fn get_or_default(&self, game_id: &str) -> GameConfig {
        self.configs.get(game_id).cloned().unwrap_or_else(|| GameConfig::default_for(game_id))
    }

    pub fn set_config(&mut self, config: GameConfig) {
        self.configs.insert(config.game_id.clone(), config);
    }

    pub fn get_stats(&self, game_id: &str) -> GameStats {
        self.stats.get(game_id).cloned().unwrap_or_default()
    }

    pub fn set_stats(&mut self, game_id: &str, stats: GameStats) {
        self.stats.insert(game_id.to_string(), stats);
    }

    pub fn record_session(&mut self, game_id: &str, elapsed_seconds: u64, file_score: Option<u64>, file_playtime: Option<u64>) {
        let mut entry = self.get_stats(game_id);
        entry.play_time_seconds += elapsed_seconds;
        if let Some(f_play) = file_playtime {
            if f_play > entry.play_time_seconds {
                entry.play_time_seconds = f_play;
            }
        }
        if let Some(f_score) = file_score {
            if f_score > entry.high_score {
                entry.high_score = f_score;
            }
        }
        entry.last_played = Some(current_timestamp_iso());
        self.stats.insert(game_id.to_string(), entry);
    }
}

// Default 60-byte binary template for Touhou 10 config.
// Header 0x00100003 is the version the game validates; it MUST NOT be replaced
// with the TH12 header (doing so is what made TH10 show the startup window-mode
// selector and render in a corner).
const DEFAULT_TH10_CFG: [u8; 60] = [
    0x03, 0x00, 0x10, 0x00, 0x00, 0x00, 0x01, 0x00,
    0x02, 0x00, 0x03, 0x00, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0x04, 0x00, 0x58, 0x02,
    0x58, 0x02, 0x00, 0x01, 0x01, 0x00, 0x00, 0x02,
    0x64, 0x50, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00,
];

// Default 60-byte binary template for Touhou 11 config (header 0x00110003).
const DEFAULT_TH11_CFG: [u8; 60] = [
    0x03, 0x00, 0x11, 0x00, 0x00, 0x00, 0x01, 0x00,
    0x02, 0x00, 0x04, 0x00, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0x03, 0x00, 0x58, 0x02,
    0x58, 0x02, 0x00, 0x01, 0x01, 0x00, 0x00, 0x02,
    0x64, 0x50, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x80, 0x00, 0x00, 0x00, 0x80,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x01, 0x00, 0x00,
];

// Default 60-byte binary template for Touhou 12 config
const DEFAULT_TH12_CFG: [u8; 60] = [
    0x01, 0x00, 0x12, 0x00, 0x00, 0x00, 0x01, 0x00,
    0x02, 0x00, 0x04, 0x00, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0x03, 0x00, 0x58, 0x02,
    0x58, 0x02, 0x00, 0x01, 0x01, 0x03, 0x00, 0x02,
    0x64, 0x64, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00,
    0x2b, 0x01, 0x00, 0x00, 0x38, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00,
];

// Default 60-byte binary template for Touhou 13 config
const DEFAULT_TH13_CFG: [u8; 60] = [
    0x01, 0x00, 0x13, 0x00, 0x00, 0x00, 0x01, 0x00,
    0x02, 0x00, 0x04, 0x00, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0x03, 0x00, 0x00, 0x00,
    0x58, 0x02, 0x58, 0x02, 0x00, 0x01, 0x01, 0x03,
    0x00, 0x02, 0x64, 0x64, 0x00, 0x00, 0x00, 0x00,
    0x2b, 0x01, 0x00, 0x00, 0x38, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00,
];

// Default 56-byte binary template for Touhou 6 config
const DEFAULT_TH06_CFG: [u8; 56] = [
    0x00, 0x00, 0x01, 0x00, 0x02, 0x00, 0x04, 0x00, // 0x00..0x07 keys
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, // 0x08..0x0f keys
    0x03, 0x00, 0x00, 0x00,                         // 0x10..0x13 keys
    0x02, 0x01, 0x00, 0x00,                         // 0x14..0x17 CONSTANT MAGIC 0x00000102!
    0x02, 0x03,                                     // 0x18..0x19
    0x00,                                           // 0x1a Color depth (0x00 = 32-bit, 0x01 = 16-bit)
    0x01, 0x01, 0x01,                               // 0x1b..0x1d
    0x01,                                           // 0x1e Window mode (0x01 = Windowed, 0x00 = Fullscreen)
    0x00,                                           // 0x1f Frameskip (0x00 = 60fps, 0x01 = 30fps)
    0x58, 0x02,                                     // 0x20..0x21 Pad X deadzone (600)
    0x58, 0x02,                                     // 0x22..0x23 Pad Y deadzone (600)
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // 0x24..0x2b
    0x00, 0x00, 0x00, 0x00,                         // 0x2c..0x2f
    0x00, 0x00, 0x00, 0x00,                         // 0x30..0x33
    0x01, 0x00, 0x00, 0x00,                         // 0x34..0x37 bitflags
];

// TH09.5 does NOT use the 60-byte TH10+ layout. Its config is a fixed
// 200-byte (0xC8) structure whose version DWORD lives at 0xA4, not at 0x00.
// The bytes at 0x00..0x6C are controller/key bindings, so stamping a TH12
// header here corrupts the config and makes the game fall back to its
// window-mode selection prompt. This template is the game's own default.
const TH095_CFG_SIZE: usize = 200;
const TH095_VERSION: u32 = 0x0009_5001;
const DEFAULT_TH095_CFG: [u8; TH095_CFG_SIZE] = [
    0x01, 0x00, 0x12, 0x00, 0x09, 0x00, 0x02, 0x00,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0x01, 0x00, 0x5a, 0x00, 0x58, 0x00, 0x58, 0x02,
    0x58, 0x02, 0x00, 0x01, 0x01, 0x03, 0x00, 0x02,
    0x64, 0x64, 0x11, 0x00, 0x2c, 0x00, 0x2d, 0x00,
    0x2a, 0x00, 0x01, 0x00, 0xc8, 0x00, 0xd0, 0x00,
    0xcb, 0x00, 0xcd, 0x00, 0x1d, 0x00, 0x01, 0x00,
    0x00, 0x00, 0x09, 0x00, 0x02, 0x00, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01, 0x00,
    0x5a, 0x00, 0x58, 0x00, 0x10, 0x00, 0x1b, 0x00,
    0x26, 0x00, 0x28, 0x00, 0x25, 0x00, 0x27, 0x00,
    0x11, 0x00, 0x2c, 0x00, 0x2d, 0x00, 0x2a, 0x00,
    0x01, 0x00, 0xc8, 0x00, 0xd0, 0x00, 0xcb, 0x00,
    0xcd, 0x00, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x01, 0x50, 0x09, 0x00,
    0x58, 0x02, 0x58, 0x02, 0x00, 0x01, 0x01, 0x00,
    0x00, 0x02, 0x00, 0x01, 0x02, 0x64, 0x50, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

const LEGACY_CFG_SIZE: usize = 60;

#[derive(Clone, Copy)]
struct LegacySpec {
    /// Version DWORD the game validates at offset 0x00.
    header: [u8; 4],
    template: &'static [u8; LEGACY_CFG_SIZE],
    /// Exact config size the title validates on load. TH10 reads and writes
    /// 0x34 (52) bytes; TH11/TH12 and the TH12 spin-offs use 0x3c (60).
    cfg_size: usize,
    /// Highest screen-mode value the title accepts (TH10 only knows 0 and 1).
    max_window_mode: u8,
    /// Byte whose bit 0 is the "Always ask at startup" flag. TH10 keeps it at
    /// 0x31; TH11/TH12 and the TH12-engine spin-offs keep it at 0x39.
    always_ask_offset: usize,
    /// Mainline titles must always get their real header, even when a broken
    /// config (for example one stamped with the TH12 magic) already exists.
    enforce_header: bool,
}

fn legacy_spec(game_id: &str) -> Option<LegacySpec> {
    match game_id {
        "th10" => Some(LegacySpec {
            header: [0x03, 0x00, 0x10, 0x00],
            template: &DEFAULT_TH10_CFG,
            cfg_size: 0x34,
            max_window_mode: 1,
            always_ask_offset: 0x31,
            enforce_header: true,
        }),
        "th11" => Some(LegacySpec {
            header: [0x03, 0x00, 0x11, 0x00],
            template: &DEFAULT_TH11_CFG,
            cfg_size: LEGACY_CFG_SIZE,
            max_window_mode: 3,
            always_ask_offset: 0x39,
            enforce_header: true,
        }),
        "th12" => Some(LegacySpec {
            header: [0x01, 0x00, 0x12, 0x00],
            template: &DEFAULT_TH12_CFG,
            cfg_size: LEGACY_CFG_SIZE,
            max_window_mode: 3,
            always_ask_offset: 0x39,
            enforce_header: true,
        }),
        // TH12.5 / TH12.8 are built on the TH12 engine. Keep whatever version
        // DWORD the shipped config already has instead of inventing one.
        "th125" | "th128" => Some(LegacySpec {
            header: [0x01, 0x00, 0x12, 0x00],
            template: &DEFAULT_TH12_CFG,
            cfg_size: LEGACY_CFG_SIZE,
            max_window_mode: 3,
            always_ask_offset: 0x39,
            enforce_header: false,
        }),
        _ => None,
    }
}

/// TH10/TH11/TH12 encode fullscreen and window size in a single byte:
/// 0 = fullscreen, 1 = 640x480, 2 = 960x720, 3 = 1280x960 (windowed).
fn legacy_screen_mode(display_mode: &str, max_window_mode: u8) -> u8 {
    match display_mode {
        "window_640" => 1.min(max_window_mode),
        "window_960" => 2.min(max_window_mode),
        "window_1280" => 3.min(max_window_mode),
        _ => 0, // fullscreen_fsr / fullscreen_int / unknown
    }
}

#[derive(Clone, Copy)]
struct ModernSpec {
    /// Version DWORD the game validates at offset 0x00.
    magic: u32,
    /// Exact file size required by the game's config validator.
    size: usize,
    /// Resolution index used for the 1280x960 window (TH13/TH14 use 3,
    /// TH15+ expose 1280x960 at index 4).
    wide_resolution: u8,
}

fn modern_spec(game_id: &str) -> Option<ModernSpec> {
    match game_id {
        "th13" => Some(ModernSpec { magic: 0x0013_0001, size: 60, wide_resolution: 3 }),
        "th14" => Some(ModernSpec { magic: 0x0014_0002, size: 92, wide_resolution: 3 }),
        "th15" => Some(ModernSpec { magic: 0x0015_0002, size: 108, wide_resolution: 4 }),
        "th16" => Some(ModernSpec { magic: 0x0016_0002, size: 100, wide_resolution: 4 }),
        "th17" => Some(ModernSpec { magic: 0x0017_0002, size: 100, wide_resolution: 4 }),
        "th18" => Some(ModernSpec { magic: 0x0018_0002, size: 100, wide_resolution: 4 }),
        "th19" => Some(ModernSpec { magic: 0x0019_0002, size: 100, wide_resolution: 4 }),
        _ => None,
    }
}

/// TH13+ store the display mode and the resolution index in separate fields:
/// 0x1c window mode (0 = fullscreen, 1 = windowed) and 0x1f resolution.
///
/// Fullscreen still needs a *real* resolution index. Writing 0 here selected
/// the 640x480 slot, so TH13 rendered a tiny 640x480 image in the corner of
/// the Gamescope output instead of filling the 1280x960 nested surface.
fn modern_window_settings(display_mode: &str, spec: ModernSpec) -> (u8, u8) {
    match display_mode {
        "window_640" => (1, 0),
        "window_960" => (1, 1),
        "window_1280" => (1, spec.wide_resolution),
        _ => (0, spec.wide_resolution), // fullscreen_fsr / fullscreen_int / unknown
    }
}

fn default_modern_cfg(spec: ModernSpec) -> Vec<u8> {
    let mut data = vec![0u8; spec.size];
    data[0x00..0x04].copy_from_slice(&spec.magic.to_le_bytes());

    // Ten pad bindings (i16 little endian) at 0x04..0x17. -1 = unbound.
    let bindings: [i16; 10] = [0, 1, 2, 4, -1, -1, -1, -1, 3, 0];
    for (index, value) in bindings.iter().enumerate() {
        let bytes = value.to_le_bytes();
        let offset = 0x04 + index * 2;
        data[offset] = bytes[0];
        data[offset + 1] = bytes[1];
    }

    data[0x18..0x1a].copy_from_slice(&600u16.to_le_bytes());
    data[0x1a..0x1c].copy_from_slice(&600u16.to_le_bytes());
    data[0x1c] = 0; // fullscreen
    data[0x1d] = 1; // BGM enabled
    data[0x1e] = 1; // SE enabled
    data[0x1f] = 0; // resolution
    data[0x20] = 0; // 60 fps
    data[0x21] = 2;
    data[0x22] = 100; // BGM volume
    data[0x23] = 80;  // SE volume
    data[0x25] = 2;
    data[0x28..0x2c].copy_from_slice(&0x0000_0100u32.to_le_bytes());
    data[0x2c..0x30].copy_from_slice(&0x8000_0000u32.to_le_bytes());
    data[0x30..0x34].copy_from_slice(&0x8000_0000u32.to_le_bytes());
    data
}

/// Every per-user Windows profile inside a Wine prefix. TH13+ read their
/// config from `%APPDATA%\ShanghaiAlice\<id>\<id>.cfg`, not from the game dir.
fn wine_user_dirs(pfx_dir: &Path) -> Vec<PathBuf> {
    let users_dir = pfx_dir.join("drive_c/users");
    let mut dirs = Vec::new();

    if let Ok(entries) = fs::read_dir(&users_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if matches!(name.as_str(), "Public" | "Default" | "Default User" | "All Users") {
                continue;
            }
            if entry.path().is_dir() {
                dirs.push(entry.path());
            }
        }
    }

    if dirs.is_empty() {
        let user = std::env::var("USER")
            .or_else(|_| std::env::var("LOGNAME"))
            .unwrap_or_else(|_| "user".to_string());
        dirs.push(users_dir.join(user));
    }

    dirs.sort();
    dirs
}

fn appdata_cfg_paths(game_id: &str, pfx_dir: &Path) -> Vec<PathBuf> {
    wine_user_dirs(pfx_dir)
        .into_iter()
        .map(|user| {
            user.join("AppData/Roaming/ShanghaiAlice")
                .join(game_id)
                .join(format!("{}.cfg", game_id))
        })
        .collect()
}

/// Applies the game configuration directly to the respective game's configuration files.
///
/// Kept for callers that only know the game directory (and for unit tests).
pub fn apply_game_config(config: &GameConfig, game_dir: &Path) -> Result<(), String> {
    apply_game_config_in_prefix(config, game_dir, None)
}

/// Applies the game configuration, also updating the config inside the Wine
/// prefix when the title stores it under `%APPDATA%` (TH13+).
pub fn apply_game_config_in_prefix(
    config: &GameConfig,
    game_dir: &Path,
    pfx_dir: Option<&Path>,
) -> Result<(), String> {
    match config.game_id.as_str() {
        "th06" => apply_th06_config(config, game_dir),
        "th07" | "th08" => apply_th07_config(config, game_dir),
        // TH09.5 has its own 200-byte layout; it must never go through the
        // 60-byte TH10+ writer.
        "th095" => apply_th095_config(config, game_dir),
        "th10" => apply_th10_config(config, game_dir),
        "th11" | "th12" | "th125" | "th128" => {
            let spec = legacy_spec(&config.game_id)
                .ok_or_else(|| format!("No hay perfil .cfg para {}", config.game_id))?;
            apply_legacy_config(config, game_dir, pfx_dir, spec)
        }
        "th13" | "th14" | "th15" | "th16" | "th17" | "th18" | "th19" => {
            let spec = modern_spec(&config.game_id)
                .ok_or_else(|| format!("No hay perfil .cfg para {}", config.game_id))?;
            apply_modern_config(config, game_dir, pfx_dir, spec)
        }
        "th20" => apply_th20_config(config, game_dir, pfx_dir),
        // Fighting games and titles with a different config layout are left
        // untouched; writing the TH12 header into them was the root cause of
        // the invalid-config dialog on several deliveries.
        _ => Ok(()),
    }
}

fn apply_legacy_config(
    config: &GameConfig,
    game_dir: &Path,
    pfx_dir: Option<&Path>,
    spec: LegacySpec,
) -> Result<(), String> {
    let cfg_name = format!("{}.cfg", config.game_id);
    let mut paths = vec![game_dir.join(&cfg_name)];

    // TH12.5 / TH12.8 read their config from %APPDATA%\ShanghaiAlice\<id>,
    // not from the game directory. Writing only the game-dir copy left the
    // real AppData config untouched, so the "Always ask" prompt reappeared.
    if let Some(pfx) = pfx_dir {
        if matches!(config.game_id.as_str(), "th125" | "th128") {
            paths.extend(appdata_cfg_paths(&config.game_id, pfx));
        }
    }

    for cfg_path in paths {
        write_legacy_cfg(config, &cfg_path, spec)?;
    }

    Ok(())
}

fn write_legacy_cfg(
    config: &GameConfig,
    cfg_path: &Path,
    spec: LegacySpec,
) -> Result<(), String> {
    let existed = cfg_path.exists();
    let mut data = if existed {
        fs::read(cfg_path).unwrap_or_else(|_| spec.template.to_vec())
    } else {
        spec.template.to_vec()
    };

    if data.len() != spec.cfg_size {
        data.resize(spec.cfg_size, 0);
    }

    // Never reuse the TH12 magic for another title. The game validates this
    // DWORD and falls back to the startup "select window mode" dialog when it
    // does not match.
    if spec.enforce_header || !existed {
        data[0x00..0x04].copy_from_slice(&spec.header);
    }

    // Bytes 0x16-0x17 & 0x18-0x19: Pad deadzone (u16 LE)
    let dz_bytes = config.pad_deadzone.to_le_bytes();
    data[0x16] = dz_bytes[0];
    data[0x17] = dz_bytes[1];
    data[0x18] = dz_bytes[0];
    data[0x19] = dz_bytes[1];

    // Byte 0x1a: Color depth (0 = 32-bit, 1 = 16-bit)
    data[0x1a] = if config.color_32bit { 0x00 } else { 0x01 };

    // Byte 0x1b: BGM enabled (1 = on, 0 = off)
    data[0x1b] = if config.bgm_volume > 0 { 0x01 } else { 0x00 };

    // Byte 0x1c: Sound Effects (SE) enabled (1 = on, 0 = off)
    data[0x1c] = if config.se_volume > 0 { 0x01 } else { 0x00 };

    // Byte 0x1d: Screen mode. Fullscreen is 0, never 3 (3 is a 1280x960
    // *window*, which is what produced the small cornered/black window).
    data[0x1d] = legacy_screen_mode(&config.display_mode, spec.max_window_mode);

    // Byte 0x1e: Frameskip (0 = every frame / 60fps, 1 = 1/2 / 30fps)
    data[0x1e] = if config.fps_60 { 0x00 } else { 0x01 };

    // Byte 0x1f: Input sensitivity (default 0x02)
    if data[0x1f] == 0 {
        data[0x1f] = 0x02;
    }

    // Bytes 0x20 & 0x21: Audio volume (0-100)
    data[0x20] = config.bgm_volume.min(100);
    data[0x21] = config.se_volume.min(100);

    // Bit 0 of the title's always-ask byte (0x31 on TH10, 0x39 on TH11/TH12
    // and the TH12-engine spin-offs) is the "always ask for a window mode"
    // flag, which is exactly the prompt the launcher must suppress.
    data[spec.always_ask_offset] &= !0x01;

    if let Some(parent) = cfg_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Error creando {}: {}", parent.display(), e))?;
    }

    fs::write(cfg_path, &data)
        .map_err(|e| format!("Error guardando {}: {}", cfg_path.display(), e))?;

    Ok(())
}

fn apply_modern_config(
    config: &GameConfig,
    game_dir: &Path,
    pfx_dir: Option<&Path>,
    spec: ModernSpec,
) -> Result<(), String> {
    let cfg_name = format!("{}.cfg", config.game_id);
    let mut paths = vec![game_dir.join(&cfg_name)];
    if let Some(pfx) = pfx_dir {
        paths.extend(appdata_cfg_paths(&config.game_id, pfx));
    }

    let seed = if config.game_id == "th13" {
        DEFAULT_TH13_CFG.to_vec()
    } else {
        default_modern_cfg(spec)
    };

    let (window_mode, resolution) = modern_window_settings(&config.display_mode, spec);
    let dz_bytes = config.pad_deadzone.to_le_bytes();

    for path in paths {
        let mut data = if path.exists() {
            fs::read(&path).unwrap_or_else(|_| seed.clone())
        } else {
            seed.clone()
        };

        // TH13+ validators compare the exact file length, so normalise it.
        if data.len() != spec.size {
            data.resize(spec.size, 0);
        }

        data[0x00..0x04].copy_from_slice(&spec.magic.to_le_bytes());

        // Bytes 0x18-0x19 & 0x1a-0x1b: Pad deadzone (u16 LE)
        data[0x18] = dz_bytes[0];
        data[0x19] = dz_bytes[1];
        data[0x1a] = dz_bytes[0];
        data[0x1b] = dz_bytes[1];

        data[0x1c] = window_mode;
        data[0x1d] = if config.bgm_volume > 0 { 0x01 } else { 0x00 };
        data[0x1e] = if config.se_volume > 0 { 0x01 } else { 0x00 };
        data[0x1f] = resolution;
        data[0x20] = if config.fps_60 { 0x00 } else { 0x01 };
        if data[0x21] == 0 || data[0x21] >= 3 {
            data[0x21] = 2;
        }
        data[0x22] = config.bgm_volume.min(100);
        data[0x23] = config.se_volume.min(100);

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Error creando {}: {}", parent.display(), e))?;
        }
        fs::write(&path, &data)
            .map_err(|e| format!("Error guardando {}: {}", path.display(), e))?;
    }

    Ok(())
}

// TH20 uses a 176-byte config with its own layout. The key bytes are:
// 0x74 pixel format, 0x75/0x76 BGM/SE, 0x78 saved display mode (i32),
// 0x7c frame skip, 0x7e/0x7f volumes, 0x82 scale choice and 0x84 flags.
const DEFAULT_TH20_CFG: [u8; 176] = [
    0x02, 0x00, 0x20, 0x00, 0xb0, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x00, 0x02, 0x00, 0x03, 0x00,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0x00, 0x00, 0x01, 0x00, 0x05, 0x00, 0x0a, 0x00,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0x5a, 0x00, 0x58, 0x00, 0x10, 0x00, 0x1b, 0x00,
    0x26, 0x00, 0x28, 0x00, 0x25, 0x00, 0x27, 0x00,
    0x00, 0x00, 0x01, 0x00, 0x02, 0x00, 0x03, 0x00,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0x00, 0x00, 0x01, 0x00, 0x05, 0x00, 0x0a, 0x00,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0x5a, 0x00, 0x58, 0x00, 0x10, 0x00, 0x1b, 0x00,
    0x26, 0x00, 0x28, 0x00, 0x25, 0x00, 0x27, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x58, 0x02, 0x58, 0x02, 0x00, 0x01, 0x01, 0x00,
    0x08, 0x00, 0x00, 0x00, 0x00, 0x02, 0x64, 0x50,
    0x00, 0x02, 0x00, 0x00, 0x80, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x80, 0x00, 0x00, 0x00, 0x80,
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

/// TH20 display modes: 0-2 are fullscreen, 3-7 are windowed, 8-9 borderless.
/// `scale_choice` selects the window size index (0 = 640x480 ... 4 = 1280x960).
fn th20_display(display_mode: &str) -> (i32, u8) {
    match display_mode {
        "window_640" => (3, 0),
        "window_960" => (4, 1),
        "window_1280" => (7, 4),
        _ => (0, 0), // fullscreen_fsr / fullscreen_int / unknown
    }
}

fn apply_th20_config(
    config: &GameConfig,
    game_dir: &Path,
    pfx_dir: Option<&Path>,
) -> Result<(), String> {
    let mut paths = vec![game_dir.join("th20.cfg")];
    if let Some(pfx) = pfx_dir {
        paths.extend(appdata_cfg_paths("th20", pfx));
    }

    let (display_mode, scale_choice) = th20_display(&config.display_mode);

    for path in paths {
        let mut data = if path.exists() {
            fs::read(&path).unwrap_or_else(|_| DEFAULT_TH20_CFG.to_vec())
        } else {
            DEFAULT_TH20_CFG.to_vec()
        };

        if data.len() != 176 {
            data.resize(176, 0);
        }

        data[0x00..0x04].copy_from_slice(&0x0020_0002u32.to_le_bytes());
        data[0x04..0x08].copy_from_slice(&176u32.to_le_bytes());

        data[0x74] = if config.color_32bit { 0x00 } else { 0x01 };
        data[0x75] = if config.bgm_volume > 0 { 0x01 } else { 0x00 };
        data[0x76] = if config.se_volume > 0 { 0x01 } else { 0x00 };
        data[0x78..0x7c].copy_from_slice(&display_mode.to_le_bytes());
        data[0x7c] = if config.fps_60 { 0x00 } else { 0x01 };
        if data[0x7d] == 0 || data[0x7d] >= 3 {
            data[0x7d] = 2;
        }
        data[0x7e] = config.bgm_volume.min(100);
        data[0x7f] = config.se_volume.min(100);
        data[0x82] = scale_choice;

        let mut flags = u32::from_le_bytes([
            data[0x84], data[0x85], data[0x86], data[0x87],
        ]);
        flags = (flags & !0x1ff) | 0x80;
        data[0x84..0x88].copy_from_slice(&flags.to_le_bytes());

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Error creando {}: {}", parent.display(), e))?;
        }
        fs::write(&path, &data)
            .map_err(|e| format!("Error guardando {}: {}", path.display(), e))?;
    }

    Ok(())
}

/// Writes a vpatch.ini that never asks for a window mode and matches the
/// launcher's chosen resolution. Fullscreen is a borderless 640x480 surface at
/// (0,0) so Gamescope can upscale it instead of parking a small window in a
/// corner over the desktop.
fn write_vpatch_ini(config: &GameConfig, game_dir: &Path) -> Result<(), String> {
    let (width, height, titlebar, x, y) = match config.display_mode.as_str() {
        "window_1280" => (1280, 960, 1, 0, 0),
        "window_960" => (960, 720, 1, 0, 0),
        "window_640" => (640, 480, 1, 0, 0),
        _ => (640, 480, 0, 0, 0), // fullscreen_fsr / fullscreen_int
    };
    let fps = if config.fps_60 { 60 } else { 30 };

    let vpatch_content = format!(
        r#"[Window]
AskWindowMode = 0
enabled = 1
X = {}
Y = {}
Width = {}
Height = {}
TitleBar = {}
AlwaysOnTop = 0

[Option]
Vsync = 0
SleepType = 1
BltPrepareTime = 4
AutoBltPrepareTime = 1
GameFPS = {}
ReplaySkipFPS = 240
ReplaySlowFPS = 30
CalcFPS = 1
AlwaysBlt = 0
BugFixCherry = 1
BugFixTh10Power3 = 1
"#,
        x, y, width, height, titlebar, fps
    );

    let vpatch_path = game_dir.join("vpatch.ini");
    fs::write(&vpatch_path, vpatch_content)
        .map_err(|e| format!("Error guardando vpatch.ini: {}", e))?;
    Ok(())
}

fn apply_th10_config(config: &GameConfig, game_dir: &Path) -> Result<(), String> {
    write_vpatch_ini(config, game_dir)?;
    let spec = legacy_spec("th10").ok_or_else(|| "No hay perfil .cfg para th10".to_string())?;
    // TH10 keeps its config in the game directory, so no AppData copy.
    apply_legacy_config(config, game_dir, None, spec)
}

fn apply_th06_config(config: &GameConfig, game_dir: &Path) -> Result<(), String> {
    // 1. Update or create vpatch.ini (no window-mode prompt, no corner offset)
    write_vpatch_ini(config, game_dir)?;

    // 2. Ensure both 東方紅魔郷.cfg and mojibake version exist with proper windowed flag
    // In 東方紅魔郷.cfg (56 bytes):
    // - 0x14..0x18: MUST ALWAYS BE 0x02, 0x01, 0x00, 0x00 (magic version 0x102)
    // - 0x18: 0x02
    // - 0x19: 0x03
    // - 0x1a: Color depth (0x00 = 32-bit, 0x01 = 16-bit)
    // - 0x1b: 0x01
    // - 0x1c: 0x01
    // - 0x1d: 0x01
    // - 0x1e: Window mode (0x01 = Windowed, 0x00 = Fullscreen). Always keep 0x01 so VPatch handles scaling and Wine doesn't crash into a black corner!
    // - 0x1f: Refresh rate (0x00 = 60fps, 0x01 = 30fps)
    // - 0x20..0x23: Pad deadzone (u16 LE for X and Y)
    let cfg_names = ["東方紅魔郷.cfg", "“Œ•û\u{008d}g–‚‹½.cfg"];
    for name in &cfg_names {
        let p = game_dir.join(name);
        let mut data = if p.exists() && fs::metadata(&p).map(|m| m.len() >= 56).unwrap_or(false) {
            fs::read(&p).unwrap_or_else(|_| DEFAULT_TH06_CFG.to_vec())
        } else {
            DEFAULT_TH06_CFG.to_vec()
        };

        if data.len() < 56 {
            data.resize(56, 0);
        }

        // Magic 0x00000102 at 0x14..0x18
        data[0x14] = 0x02;
        data[0x15] = 0x01;
        data[0x16] = 0x00;
        data[0x17] = 0x00;
        data[0x18] = 0x02;
        data[0x19] = 0x03;

        // Byte 0x1a: Color depth (0x00 = 32-bit, 0x01 = 16-bit)
        data[0x1a] = if config.color_32bit { 0x00 } else { 0x01 };

        data[0x1b] = 0x01;
        data[0x1c] = 0x01;
        data[0x1d] = 0x01;

        // Byte 0x1e: Window mode (0x01 = Windowed, 0x00 = Fullscreen)
        // Keep it windowed (0x01) so VPatch handles scaling and Wine doesn't crash into a black corner!
        data[0x1e] = 0x01;

        // Byte 0x1f: Frameskip (0x00 = 60fps, 0x01 = 30fps)
        data[0x1f] = if config.fps_60 { 0x00 } else { 0x01 };

        // Bytes 0x20-0x23: Pad sensitivity
        let dz_bytes = config.pad_deadzone.to_le_bytes();
        data[0x20] = dz_bytes[0];
        data[0x21] = dz_bytes[1];
        data[0x22] = dz_bytes[0];
        data[0x23] = dz_bytes[1];

        let _ = fs::write(&p, &data);
    }

    Ok(())
}

fn apply_th07_config(config: &GameConfig, game_dir: &Path) -> Result<(), String> {
    // 1. Sync vpatch.ini if present to ensure 640x480 at (0, 0) without
    // titlebar in fullscreen and no "ask window mode" prompt.
    if game_dir.join("vpatch.ini").exists() {
        write_vpatch_ini(config, game_dir)?;
    }

    // 2. Ensure th07.cfg / th08.cfg and Japanese equivalents have proper Window mode (0x01) and pad deadzone
    let cfg_name = format!("{}.cfg", config.game_id);
    let jp_cfg_name = match config.game_id.as_str() {
        "th07" => "東方妖々夢.cfg",
        "th08" => "東方永夜抄.cfg",
        _ => "",
    };

    let mut target_names = vec![cfg_name.as_str()];
    if !jp_cfg_name.is_empty() {
        target_names.push(jp_cfg_name);
    }

    for name in target_names {
        let p = game_dir.join(name);
        if p.exists() {
            if let Ok(mut data) = fs::read(&p) {
                if data.len() >= 40 {
                    let dz_bytes = config.pad_deadzone.to_le_bytes();
                    data[0x18] = dz_bytes[0];
                    data[0x19] = dz_bytes[1];
                    data[0x1a] = dz_bytes[0];
                    data[0x1b] = dz_bytes[1];

                    // Byte 0x26: Window mode (0x01 = Windowed so Gamescope handles fullscreen scaling)
                    data[0x26] = 0x01;

                    let _ = fs::write(&p, &data);
                }
            }
        }
    }

    Ok(())
}

/// TH09.5 is launched through thcrap -> `vpatch.exe`. The game's own
/// 200-byte `th095.cfg` is valid as shipped, but the bundled `vpatch.ini`
/// asks for a 1280x960 titlebar window at (300,20). Inside the 640x480
/// Gamescope surface that produced the oversized/cornered window with black
/// borders and scrollbars, so the launcher rewrites `vpatch.ini` and leaves
/// the binary config in its native layout.
fn apply_th095_config(config: &GameConfig, game_dir: &Path) -> Result<(), String> {
    write_vpatch_ini(config, game_dir)?;

    let cfg_path = game_dir.join("th095.cfg");
    let mut data = if cfg_path.exists() {
        fs::read(&cfg_path).unwrap_or_else(|_| DEFAULT_TH095_CFG.to_vec())
    } else {
        DEFAULT_TH095_CFG.to_vec()
    };

    // TH095's LoadConfig rejects anything that is not exactly 200 bytes with
    // version 0x00095001 at 0xA4. A 60-byte TH12/TH10 template (the old
    // launcher bug) must be replaced wholesale, never "patched" in place.
    let valid_size = data.len() == TH095_CFG_SIZE;
    let valid_version = valid_size
        && u32::from_le_bytes([data[0xa4], data[0xa5], data[0xa6], data[0xa7]]) == TH095_VERSION;
    if !valid_size || !valid_version {
        data = DEFAULT_TH095_CFG.to_vec();
    }

    // 0xAC: color depth (0 = 32-bit, 1 = 16-bit)
    data[0xac] = if config.color_32bit { 0x00 } else { 0x01 };

    // 0xAF: windowed (0 = fullscreen, 1 = 640x480 window). TH095 rejects
    // values >= 2, which is another route into its startup prompt.
    data[0xaf] = if config.display_mode.starts_with("window_") { 0x01 } else { 0x00 };

    // 0xB0: frameskip (0 = 60 fps, 1 = 30 fps; values >= 3 are rejected).
    data[0xb0] = if config.fps_60 { 0x00 } else { 0x01 };

    // 0xB5/0xB6: music and SFX volume.
    data[0xb5] = config.bgm_volume.min(100);
    data[0xb6] = config.se_volume.min(100);

    // The loader also validates these ranges. Clamp them so a config edited
    // by an older/broken launcher cannot fall back to the startup prompt.
    if data[0xb1] >= 3 {
        data[0xb1] = 2; // effect quality
    }
    if data[0xad] >= 3 {
        data[0xad] = 1; // music mode
    }
    if data[0xae] >= 2 {
        data[0xae] = 1; // play sounds
    }

    fs::write(&cfg_path, &data)
        .map_err(|e| format!("Error guardando th095.cfg: {}", e))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_th12_config_apply() {
        let temp_dir = std::env::temp_dir().join("test_th12_cfg");
        let _ = fs::create_dir_all(&temp_dir);

        let config = GameConfig {
            game_id: "th12".into(),
            display_mode: "fullscreen_fsr".into(),
            lang: "es".into(),
            color_32bit: true,
            fps_60: true,
            bgm_volume: 85,
            se_volume: 90,
            pad_deadzone: 400,
        };

        apply_game_config(&config, &temp_dir).expect("Failed to apply th12 config");

        let data = fs::read(temp_dir.join("th12.cfg")).expect("Failed to read th12.cfg");
        assert_eq!(data.len(), 60);
        assert_eq!(data[0x00..0x04], [0x01, 0x00, 0x12, 0x00], "Magic header 0x120001");
        assert_eq!(data[0x1b], 0x01, "BGM enabled");
        assert_eq!(data[0x1c], 0x01, "SE enabled");
        assert_eq!(data[0x1d], 0x00, "Fullscreen mode (not the 1280x960 window)");
        assert_eq!(data[0x1a], 0x00, "32-bit color");
        assert_eq!(data[0x1e], 0x00, "60 FPS");
        assert_eq!(data[0x20], 85, "BGM volume");
        assert_eq!(data[0x21], 90, "SE volume");
        assert_eq!(data[0x39] & 0x01, 0x00, "Always ask prompt disabled");
        let dz = u16::from_le_bytes([data[0x16], data[0x17]]);
        assert_eq!(dz, 400, "Deadzone");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_th13_config_apply() {
        let temp_dir = std::env::temp_dir().join("test_th13_cfg");
        let _ = fs::create_dir_all(&temp_dir);

        let config = GameConfig {
            game_id: "th13".into(),
            display_mode: "fullscreen_int".into(),
            lang: "es".into(),
            color_32bit: true,
            fps_60: true,
            bgm_volume: 70,
            se_volume: 80,
            pad_deadzone: 600,
        };

        apply_game_config(&config, &temp_dir).expect("Failed to apply th13 config");

        let data = fs::read(temp_dir.join("th13.cfg")).expect("Failed to read th13.cfg");
        assert_eq!(data.len(), 60);
        assert_eq!(data[0x00..0x04], [0x01, 0x00, 0x13, 0x00], "Magic header 0x130001");
        assert_eq!(data[0x1c], 0x00, "Fullscreen window mode");
        assert_eq!(data[0x1d], 0x01, "BGM enabled");
        assert_eq!(data[0x1e], 0x01, "SE enabled");
        assert_eq!(data[0x1f], 0x03, "Fullscreen uses the 1280x960 slot");
        assert_eq!(data[0x20], 0x00, "60 FPS");
        assert_eq!(data[0x22], 70, "BGM volume");
        assert_eq!(data[0x23], 80, "SE volume");
        let dz = u16::from_le_bytes([data[0x18], data[0x19]]);
        assert_eq!(dz, 600, "Deadzone");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_th10_config_repairs_header_and_forces_fullscreen() {
        let temp_dir = std::env::temp_dir().join("test_th10_cfg");
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        // Simulate a th10.cfg previously stamped with the hardcoded TH12 magic.
        let mut broken = DEFAULT_TH10_CFG.to_vec();
        broken[0x00..0x04].copy_from_slice(&[0x01, 0x00, 0x12, 0x00]);
        fs::write(temp_dir.join("th10.cfg"), &broken).expect("write broken th10.cfg");

        let config = GameConfig {
            game_id: "th10".into(),
            display_mode: "fullscreen_fsr".into(),
            lang: "es".into(),
            color_32bit: true,
            fps_60: true,
            bgm_volume: 90,
            se_volume: 80,
            pad_deadzone: 500,
        };

        apply_game_config(&config, &temp_dir).expect("Failed to apply th10 config");

        let data = fs::read(temp_dir.join("th10.cfg")).expect("Failed to read th10.cfg");
        assert_eq!(data.len(), 0x34, "TH10 config must match its 52-byte validator");
        assert_eq!(data[0x00..0x04], [0x03, 0x00, 0x10, 0x00], "TH10 magic restored");
        assert_eq!(data[0x1d], 0x00, "TH10 fullscreen screen mode");
        assert_eq!(data[0x31] & 0x01, 0x00, "TH10 always-ask prompt disabled");
        assert_eq!(u16::from_le_bytes([data[0x16], data[0x17]]), 500);

        let vpatch = fs::read_to_string(temp_dir.join("vpatch.ini")).expect("vpatch.ini");
        assert!(vpatch.contains("AskWindowMode = 0"));
        assert!(vpatch.contains("Width = 640"));
        assert!(vpatch.contains("Height = 480"));
        assert!(vpatch.contains("TitleBar = 0"));
        assert!(vpatch.contains("X = 0"));
        assert!(vpatch.contains("Y = 0"));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_th10_window_mode_is_clamped_to_supported_value() {
        let temp_dir = std::env::temp_dir().join("test_th10_window_cfg");
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        let config = GameConfig {
            game_id: "th10".into(),
            display_mode: "window_1280".into(),
            lang: "es".into(),
            color_32bit: true,
            fps_60: true,
            bgm_volume: 100,
            se_volume: 100,
            pad_deadzone: 600,
        };

        apply_game_config(&config, &temp_dir).expect("Failed to apply th10 window config");

        let data = fs::read(temp_dir.join("th10.cfg")).expect("Failed to read th10.cfg");
        assert_eq!(data.len(), 0x34, "TH10 config stays 52 bytes in windowed mode");
        assert_eq!(data[0x1d], 0x01, "TH10 only supports 640x480 windowed");
        assert_eq!(data[0x00..0x04], [0x03, 0x00, 0x10, 0x00]);

        // vpatch still exposes the requested 1280x960 window on top of the
        // game's 640x480 surface.
        let vpatch = fs::read_to_string(temp_dir.join("vpatch.ini")).expect("vpatch.ini");
        assert!(vpatch.contains("Width = 1280"));
        assert!(vpatch.contains("Height = 960"));
        assert!(vpatch.contains("TitleBar = 1"));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_th10_preserves_native_52_byte_config() {
        let temp_dir = std::env::temp_dir().join("test_th10_native_size");
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        // TH10 saves exactly 52 bytes (0x34). A config of that size is valid
        // and must not be padded back to 60, which the game would reject.
        let native = DEFAULT_TH10_CFG[..0x34].to_vec();
        fs::write(temp_dir.join("th10.cfg"), &native).unwrap();

        let config = GameConfig {
            game_id: "th10".into(),
            display_mode: "fullscreen_fsr".into(),
            lang: "es".into(),
            color_32bit: true,
            fps_60: true,
            bgm_volume: 100,
            se_volume: 80,
            pad_deadzone: 600,
        };

        apply_game_config(&config, &temp_dir).expect("Failed to apply th10 config");

        let data = fs::read(temp_dir.join("th10.cfg")).unwrap();
        assert_eq!(data.len(), 0x34, "must not pad TH10 config back to 60 bytes");
        assert_eq!(data[0x1d], 0x00, "TH10 fullscreen");
        assert_eq!(data[0x31] & 0x01, 0x00, "TH10 always-ask disabled");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_th125_and_th128_clear_always_ask_in_appdata() {
        for game_id in ["th125", "th128"] {
            let root = std::env::temp_dir().join(format!("test_{}_appdata_cfg", game_id));
            let _ = fs::remove_dir_all(&root);
            let game_dir = root.join("game");
            let appdata_dir = root
                .join("pfx/drive_c/users/tester/AppData/Roaming/ShanghaiAlice")
                .join(game_id);
            fs::create_dir_all(&game_dir).unwrap();
            fs::create_dir_all(&appdata_dir).unwrap();

            // The game creates this copy on first run with "Always ask" on.
            // The launcher must clear it in AppData, not only in the game dir.
            let mut appdata_cfg = DEFAULT_TH12_CFG.to_vec();
            appdata_cfg[0x39] = 0x01;
            fs::write(appdata_dir.join(format!("{}.cfg", game_id)), &appdata_cfg).unwrap();

            let config = GameConfig {
                game_id: game_id.into(),
                display_mode: "fullscreen_fsr".into(),
                lang: "es".into(),
                color_32bit: true,
                fps_60: true,
                bgm_volume: 100,
                se_volume: 80,
                pad_deadzone: 600,
            };

            apply_game_config_in_prefix(&config, &game_dir, Some(&root.join("pfx")))
                .expect("Failed to apply legacy config");

            let data =
                fs::read(appdata_dir.join(format!("{}.cfg", game_id))).expect("AppData cfg");
            assert_eq!(data.len(), 60);
            assert_eq!(data[0x1d], 0x00, "{} fullscreen", game_id);
            assert_eq!(data[0x39] & 0x01, 0x00, "{} always-ask disabled", game_id);

            let _ = fs::remove_dir_all(&root);
        }
    }

    #[test]
    fn test_th13_config_is_written_inside_wine_appdata() {
        let root = std::env::temp_dir().join("test_th13_appdata_cfg");
        let _ = fs::remove_dir_all(&root);
        let game_dir = root.join("game");
        let user_dir = root.join("pfx/drive_c/users/tester");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(&user_dir).unwrap();

        let config = GameConfig {
            game_id: "th13".into(),
            display_mode: "window_1280".into(),
            lang: "es".into(),
            color_32bit: true,
            fps_60: true,
            bgm_volume: 100,
            se_volume: 80,
            pad_deadzone: 600,
        };

        apply_game_config_in_prefix(&config, &game_dir, Some(&root.join("pfx")))
            .expect("Failed to apply th13 config");

        let appdata = user_dir.join("AppData/Roaming/ShanghaiAlice/th13/th13.cfg");
        let data = fs::read(&appdata).expect("AppData th13.cfg");
        assert_eq!(data.len(), 60);
        assert_eq!(data[0x00..0x04], [0x01, 0x00, 0x13, 0x00]);
        assert_eq!(data[0x1c], 0x01, "windowed mode");
        assert_eq!(data[0x1f], 0x03, "1280x960 resolution slot");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_th095_repairs_broken_cfg_and_writes_fullscreen_vpatch() {
        let temp_dir = std::env::temp_dir().join("test_th095_broken_cfg");
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        // Simulate the old launcher stamping the 60-byte TH12 layout into
        // TH09.5's 200-byte config.
        fs::write(temp_dir.join("th095.cfg"), DEFAULT_TH12_CFG).expect("write broken th095.cfg");

        let config = GameConfig {
            game_id: "th095".into(),
            display_mode: "fullscreen_fsr".into(),
            lang: "es".into(),
            color_32bit: true,
            fps_60: true,
            bgm_volume: 100,
            se_volume: 80,
            pad_deadzone: 600,
        };

        apply_game_config(&config, &temp_dir).expect("Failed to apply th095 config");

        let data = fs::read(temp_dir.join("th095.cfg")).expect("Failed to read th095.cfg");
        assert_eq!(data.len(), 200, "TH095 requires its native 200-byte layout");
        assert_eq!(
            u32::from_le_bytes([data[0xa4], data[0xa5], data[0xa6], data[0xa7]]),
            0x0009_5001,
            "TH095 version DWORD restored at 0xA4"
        );
        assert_eq!(data[0xaf], 0x00, "TH095 fullscreen windowed flag");
        assert_eq!(data[0xb0], 0x00, "60 FPS frameskip");
        assert_eq!(data[0xb5], 100, "music volume");
        assert_eq!(data[0xb6], 80, "SFX volume");

        let vpatch = fs::read_to_string(temp_dir.join("vpatch.ini")).expect("vpatch.ini");
        assert!(vpatch.contains("AskWindowMode = 0"));
        assert!(vpatch.contains("Width = 640"));
        assert!(vpatch.contains("Height = 480"));
        assert!(vpatch.contains("TitleBar = 0"));
        assert!(vpatch.contains("X = 0"));
        assert!(vpatch.contains("Y = 0"));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_th095_preserves_valid_cfg_and_supports_windowed_mode() {
        let temp_dir = std::env::temp_dir().join("test_th095_valid_cfg");
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        // Keep a distinctive controller binding so we can prove the valid
        // 200-byte config is edited in place instead of being replaced.
        let mut original = DEFAULT_TH095_CFG.to_vec();
        original[0x00] = 0xaa;
        original[0xaf] = 0x01;
        fs::write(temp_dir.join("th095.cfg"), &original).expect("write th095.cfg");

        let config = GameConfig {
            game_id: "th095".into(),
            display_mode: "window_1280".into(),
            lang: "es".into(),
            color_32bit: true,
            fps_60: false,
            bgm_volume: 70,
            se_volume: 60,
            pad_deadzone: 600,
        };

        apply_game_config(&config, &temp_dir).expect("Failed to apply th095 window config");

        let data = fs::read(temp_dir.join("th095.cfg")).expect("Failed to read th095.cfg");
        assert_eq!(data.len(), 200);
        assert_eq!(data[0x00], 0xaa, "controller mapping preserved");
        assert_eq!(data[0xaf], 0x01, "windowed mode");
        assert_eq!(data[0xb0], 0x01, "30 FPS frameskip");
        assert_eq!(data[0xb5], 70);
        assert_eq!(data[0xb6], 60);

        let vpatch = fs::read_to_string(temp_dir.join("vpatch.ini")).expect("vpatch.ini");
        assert!(vpatch.contains("Width = 1280"));
        assert!(vpatch.contains("Height = 960"));
        assert!(vpatch.contains("TitleBar = 1"));
        assert!(vpatch.contains("GameFPS = 30"));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_th13_fullscreen_repairs_stale_appdata_resolution_slot() {
        let root = std::env::temp_dir().join("test_th13_stale_appdata_cfg");
        let _ = fs::remove_dir_all(&root);
        let game_dir = root.join("game");
        let appdata_dir = root.join("pfx/drive_c/users/tester/AppData/Roaming/ShanghaiAlice/th13");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(&appdata_dir).unwrap();

        // A config saved by the game at fullscreen 640x480 (0x1f = 0). The
        // launcher must move it to the 1280x960 slot so the game fills the
        // nested Gamescope surface instead of rendering a corner box.
        let mut stale = DEFAULT_TH13_CFG.to_vec();
        stale[0x1c] = 0x00;
        stale[0x1f] = 0x00;
        fs::write(appdata_dir.join("th13.cfg"), &stale).unwrap();

        let config = GameConfig {
            game_id: "th13".into(),
            display_mode: "fullscreen_fsr".into(),
            lang: "es".into(),
            color_32bit: true,
            fps_60: true,
            bgm_volume: 100,
            se_volume: 80,
            pad_deadzone: 600,
        };

        apply_game_config_in_prefix(&config, &game_dir, Some(&root.join("pfx")))
            .expect("Failed to apply th13 config");

        let data = fs::read(appdata_dir.join("th13.cfg")).expect("AppData th13.cfg");
        assert_eq!(data.len(), 60);
        assert_eq!(data[0x1c], 0x00, "fullscreen window mode");
        assert_eq!(data[0x1f], 0x03, "1280x960 fullscreen slot");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_th06_config_apply() {
        let temp_dir = std::env::temp_dir().join("test_th06_cfg");
        let _ = fs::create_dir_all(&temp_dir);

        let config = GameConfig {
            game_id: "th06".into(),
            display_mode: "window_960".into(),
            lang: "es".into(),
            color_32bit: false,
            fps_60: true,
            bgm_volume: 100,
            se_volume: 100,
            pad_deadzone: 600,
        };

        apply_game_config(&config, &temp_dir).expect("Failed to apply th06 config");

        let vpatch = fs::read_to_string(temp_dir.join("vpatch.ini")).expect("Failed to read vpatch.ini");
        assert!(vpatch.contains("Width = 960"));
        assert!(vpatch.contains("Height = 720"));
        assert!(vpatch.contains("TitleBar = 1"));
        assert!(vpatch.contains("GameFPS = 60"));

        let cfg = fs::read(temp_dir.join("東方紅魔郷.cfg")).expect("Failed to read th06 cfg");
        assert_eq!(cfg.len(), 56);
        assert_eq!(&cfg[0x14..0x18], &[0x02, 0x01, 0x00, 0x00], "Magic header 0x102 preserved");
        assert_eq!(cfg[0x1a], 0x01, "16-bit color selected");
        assert_eq!(cfg[0x1e], 0x01, "Windowed mode enabled");
        assert_eq!(cfg[0x1f], 0x00, "60 FPS");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_settings_save_and_load() {
        let temp_file = std::env::temp_dir().join("test_launcher_settings.json");
        let mut settings = LauncherSettings::default();

        let cfg12 = GameConfig {
            game_id: "th12".into(),
            display_mode: "fullscreen_fsr".into(),
            lang: "es".into(),
            color_32bit: true,
            fps_60: true,
            bgm_volume: 80,
            se_volume: 75,
            pad_deadzone: 600,
        };
        settings.set_config(cfg12);

        settings.save(&temp_file).expect("Failed to save settings");
        let loaded = LauncherSettings::load(&temp_file);

        let loaded_12 = loaded.get_or_default("th12");
        assert_eq!(loaded_12.display_mode, "fullscreen_fsr");
        assert_eq!(loaded_12.lang, "es");
        assert_eq!(loaded_12.bgm_volume, 80);
        assert_eq!(loaded_12.se_volume, 75);

        let _ = fs::remove_file(&temp_file);
    }
}
