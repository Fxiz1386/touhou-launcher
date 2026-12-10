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

    pub fn record_session(&mut self, game_id: &str, elapsed_seconds: u64, file_score: Option<u64>) {
        let mut entry = self.get_stats(game_id);
        entry.play_time_seconds += elapsed_seconds;
        if let Some(f_score) = file_score {
            if f_score > entry.high_score {
                entry.high_score = f_score;
            }
        }
        entry.last_played = Some(current_timestamp_iso());
        self.stats.insert(game_id.to_string(), entry);
    }
}

/// Tiempo jugado por encima del cual el dato es imposible (2000 h).
pub const MAX_PLAUSIBLE_PLAY_SECONDS: u64 = 2000 * 3600;

/// Corrige un tiempo jugado corrupto. Versiones ≤ 1.4.0 copiaban a las
/// estadísticas el tiempo «leído» de score.dat, que en TH13/TH14 era basura
/// (~3509 h). Si el valor guardado es imposible se sustituye por el total
/// real que midió el launcher (telemetría); si no, se deja tal cual.
pub fn heal_play_time(stored: u64, telemetry_total: Option<u64>) -> Option<u64> {
    (stored > MAX_PLAUSIBLE_PLAY_SECONDS).then(|| telemetry_total.unwrap_or(0).min(MAX_PLAUSIBLE_PLAY_SECONDS))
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
    /// Display-mode byte written at 0x1f for
    /// `[window_640, window_960, window_1280, fullscreen]`, taken from each
    /// game's own custom.exe (QA 2026-12-06):
    ///
    /// * TH13: one list `0` = fullscreen 640x480, `1..3` = window
    ///   640/960/1280. There is no fullscreen 1280x960.
    /// * TH14–TH17 (and TH14.3/TH16.5): `0x1f` is only the resolution
    ///   `0..2` = 640/960/1280; fullscreen is a separate checkbox
    ///   («フルスクリーンで起動する», 0x1c = 0). The old value 5 was out of
    ///   range: the games fell back to a 1280x940 window inside Gamescope
    ///   (swapchain recreations, uneven speed) and TH14 stayed blank.
    modes: [u8; 4],
    /// Byte whose bit 0 is the "Always ask at startup" flag. The TH13/TH14
    /// engines (including TH14.3) keep it at 0x39; the TH15/TH16 engines
    /// (including TH16.5) keep it at 0x29.
    always_ask_offset: Option<usize>,
    /// Seed bytes for 0x28..0x34. The layouts differ by engine:
    ///
    /// * TH14 (including TH14.3) stores the window-position sentinel
    ///   `0x80000000` at 0x28 and 0x2c; 0x30/0x34 stay zero.
    /// * TH15/TH16 (including TH16.5) use 0x28 as a flags DWORD (bit 8 is
    ///   "always ask") and keep the sentinels at 0x2c and 0x30.
    ///
    /// Reusing the TH16 tail on TH14.3 put `0x100` in a window-coordinate
    /// field and an extra sentinel in an unused one.
    tail: [u8; 12],
}

/// 0x28..0x34 seed used by the TH14 engine (TH14 and TH14.3).
const TH14_TAIL: [u8; 12] = [
    0x00, 0x00, 0x00, 0x80, // 0x28: 0x80000000 window-position sentinel
    0x00, 0x00, 0x00, 0x80, // 0x2c: 0x80000000 window-position sentinel
    0x00, 0x00, 0x00, 0x00, // 0x30
];

/// 0x28..0x34 seed used by the TH15/TH16 engines (TH15, TH16, TH16.5, TH17).
const TH16_TAIL: [u8; 12] = [
    0x00, 0x01, 0x00, 0x00, // 0x28: flags DWORD, bit 8 = "always ask"
    0x00, 0x00, 0x00, 0x80, // 0x2c
    0x00, 0x00, 0x00, 0x80, // 0x30
];

fn modern_spec(game_id: &str) -> Option<ModernSpec> {
    match game_id {
        "th13" => Some(ModernSpec {
            magic: 0x0013_0001,
            size: 60,
            modes: [1, 2, 3, 0],
            always_ask_offset: Some(0x39),
            tail: [0; 12], // TH13 seeds from DEFAULT_TH13_CFG
        }),
        "th14" => Some(ModernSpec {
            magic: 0x0014_0002,
            size: 92,
            modes: [0, 1, 2, 2],
            always_ask_offset: Some(0x39),
            tail: TH14_TAIL,
        }),
        // TH14.3 runs on the TH14 engine (92-byte config) but uses its own
        // version DWORD. It was previously not routed at all, so no config
        // was seeded and the first-run dialog always appeared.
        "th143" => Some(ModernSpec {
            magic: 0x0143_0101,
            size: 92,
            modes: [0, 1, 2, 2],
            always_ask_offset: Some(0x39),
            tail: TH14_TAIL,
        }),
        "th15" => Some(ModernSpec {
            magic: 0x0015_0002,
            size: 108,
            modes: [0, 1, 2, 2],
            always_ask_offset: Some(0x29),
            tail: TH16_TAIL,
        }),
        "th16" => Some(ModernSpec {
            magic: 0x0016_0002,
            size: 100,
            modes: [0, 1, 2, 2],
            always_ask_offset: Some(0x29),
            tail: TH16_TAIL,
        }),
        // TH16.5 runs on the TH16 engine (100-byte config) with its own
        // version DWORD.
        "th165" => Some(ModernSpec {
            magic: 0x0016_5001,
            size: 100,
            modes: [0, 1, 2, 2],
            always_ask_offset: Some(0x29),
            tail: TH16_TAIL,
        }),
        "th17" => Some(ModernSpec {
            magic: 0x0017_0002,
            size: 100,
            modes: [0, 1, 2, 2],
            always_ask_offset: Some(0x29),
            tail: TH16_TAIL,
        }),
        _ => None,
    }
}

/// TH13+ store the display mode in `0x1f` and a windowed flag in `0x1c`.
///
/// See `ModernSpec::modes` for the per-engine meaning of `0x1f`.
fn modern_window_settings(display_mode: &str, spec: ModernSpec) -> (u8, u8) {
    let windowed = if display_mode.starts_with("window_") { 1 } else { 0 };
    let mode = match display_mode {
        "window_640" => spec.modes[0],
        "window_960" => spec.modes[1],
        "window_1280" => spec.modes[2],
        _ => spec.modes[3], // fullscreen_fsr / fullscreen_int / unknown
    };
    (windowed, mode)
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
    data[0x28..0x34].copy_from_slice(&spec.tail);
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
/// Solo para los tests: el lanzamiento usa `apply_game_config_in_prefix`.
#[cfg(test)]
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
        "th13" | "th14" | "th15" | "th16" | "th17" | "th143" | "th165" => {
            let spec = modern_spec(&config.game_id)
                .ok_or_else(|| format!("No hay perfil .cfg para {}", config.game_id))?;
            apply_modern_config(config, game_dir, pfx_dir, spec)
        }
        // TH18 and TH18.5 use the 136-byte TH18 engine layout, which is not
        // the TH15/TH16 layout the generic writer assumes.
        "th18" | "th185" => apply_th18_config(config, game_dir, pfx_dir),
        // TH19 uses a 256-byte version of the TH18 layout (settings shifted to
        // 0xC0 and its own version DWORD).
        "th19" => apply_th19_config(config, game_dir, pfx_dir),
        "th20" => apply_th20_config(config, game_dir, pfx_dir),
        // TH13.5/TH14.5 only get their window/fullscreen flag in
        // `system.dat`; every other byte (controls, vsync, network) stays as
        // the game wrote it.
        "th135" | "th145" => apply_tasofro_window_config(config, game_dir),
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

        // The modern engines still expose an "Always ask at startup" flag.
        // It was left untouched, so even a freshly seeded config could show
        // the resolution/fullscreen/always-ask dialog on first launch.
        if let Some(offset) = spec.always_ask_offset {
            if offset < data.len() {
                data[offset] &= !0x01;
            }
        }

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Error creando {}: {}", parent.display(), e))?;
        }
        fs::write(&path, &data)
            .map_err(|e| format!("Error guardando {}: {}", path.display(), e))?;
    }

    Ok(())
}

// TH18 uses a 136-byte config (`version 0x00180002`, size DWORD at 0x04 is
// validated as 0x88). Layout:
//   0x00 version, 0x04..0x40 key bindings (3 x 20-byte blocks),
//   0x40/0x42 pad deadzones, 0x44 windowed, 0x45 BGM, 0x46 SE,
//   0x47 display mode, 0x48 fps, 0x4a/0x4b volumes, 0x4e scale,
//   0x50 flags (bit 0x100 = "Ask each startup time"), 0x54/0x58 center sentinels.
//
// TH18/TH20 share the same display-mode enum: 0..2 are fullscreen 640/960/1280
// and 3..7 are the matching windows (3=640, 4=960, 5=1280, 6=1920, 7=2560).
const TH18_CFG_SIZE: usize = 0x88;
const TH18_MAGIC: u32 = 0x0018_0002;
/// Default TH18 key bindings (three 20-byte blocks) copied from the game's own
/// init routine so a freshly seeded config keeps every default key.
const TH18_KEY_TEMPLATE: [u8; 0x3c] = [
    0x00, 0x00, 0x01, 0x00, 0x02, 0x00, 0x05, 0x00,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0x03, 0x00, 0x04, 0x00, 0x00, 0x00, 0x01, 0x00,
    0x05, 0x00, 0x0a, 0x00, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0x02, 0x00, 0x03, 0x00,
    0x5a, 0x00, 0x58, 0x00, 0x10, 0x00, 0x1b, 0x00,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0x43, 0x00, 0x44, 0x00,
];

/// TH18 display mode byte plus the windowed flag and the scale level.
fn th18_display(display_mode: &str) -> (u8, u8, u8) {
    match display_mode {
        "window_640" => (1, 3, 0),
        "window_960" => (1, 4, 1),
        "window_1280" => (1, 5, 2),
        // fullscreen_fsr / fullscreen_int / unknown: native 1280x960.
        _ => (0, 2, 2),
    }
}

fn apply_th18_config(
    config: &GameConfig,
    game_dir: &Path,
    pfx_dir: Option<&Path>,
) -> Result<(), String> {
    let cfg_name = format!("{}.cfg", config.game_id);
    let mut paths = vec![game_dir.join(&cfg_name)];
    if let Some(pfx) = pfx_dir {
        paths.extend(appdata_cfg_paths(&config.game_id, pfx));
    }

    // TH18.5 shares the TH18 engine and layout but validates a different
    // version DWORD.
    let magic = if config.game_id == "th185" {
        0x0185_0002u32
    } else {
        TH18_MAGIC
    };
    let (windowed, mode, scale) = th18_display(&config.display_mode);
    let dz_bytes = config.pad_deadzone.to_le_bytes();

    for path in paths {
        // Only a native 136-byte file is trusted to keep the user's key
        // bindings. A legacy 100-byte TH15/TH16-style file must be reseeded.
        let native = fs::read(&path)
            .ok()
            .filter(|data| data.len() == TH18_CFG_SIZE);
        let mut data = match native {
            Some(data) => data,
            None => {
                let mut fresh = vec![0u8; TH18_CFG_SIZE];
                fresh[0x04..0x40].copy_from_slice(&TH18_KEY_TEMPLATE);
                fresh
            }
        };
        data.resize(TH18_CFG_SIZE, 0);

        data[0x00..0x04].copy_from_slice(&magic.to_le_bytes());

        // 0x40/0x42 pad deadzones.
        data[0x40] = dz_bytes[0];
        data[0x41] = dz_bytes[1];
        data[0x42] = dz_bytes[0];
        data[0x43] = dz_bytes[1];

        data[0x44] = windowed;
        data[0x45] = if config.bgm_volume > 0 { 0x01 } else { 0x00 };
        data[0x46] = if config.se_volume > 0 { 0x01 } else { 0x00 };
        data[0x47] = mode;
        data[0x48] = if config.fps_60 { 0x00 } else { 0x01 };
        data[0x49] = 2;
        data[0x4a] = config.bgm_volume.min(100);
        data[0x4b] = config.se_volume.min(100);
        data[0x4c] = 0;
        data[0x4d] = 2;
        data[0x4e] = scale;

        let mut flags = u32::from_le_bytes([
            data[0x50], data[0x51], data[0x52], data[0x53],
        ]);
        flags &= !0x100; // clear "Ask each startup time"
        data[0x50..0x54].copy_from_slice(&flags.to_le_bytes());

        // Window position sentinels: 0x80000000 means "center".
        data[0x54..0x58].copy_from_slice(&0x8000_0000u32.to_le_bytes());
        data[0x58..0x5c].copy_from_slice(&0x8000_0000u32.to_le_bytes());

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Error creando {}: {}", parent.display(), e))?;
        }
        fs::write(&path, &data)
            .map_err(|e| format!("Error guardando {}: {}", path.display(), e))?;
    }

    Ok(())
}

// TH19 uses a 256-byte config with `version 0x00190006`. It is the TH18
// layout shifted by 0x80: two 0x5A-byte key-binding blocks at 0x04..0xB8 and
// the settings block at 0xC0..0x100 (0xC7 display mode, 0xD0 flags with bit
// 0x100 = "Always ask", 0xD4/0xD8 center sentinels).
//
// The previous generic 100-byte TH15/TH16 writer truncated this file on every
// launch and stamped a bogus version, which is what made the window jump
// around while playing.
const TH19_CFG_SIZE: usize = 0x100;
const TH19_MAGIC: u32 = 0x0019_0006;
/// Default TH19 bindings: two 0x5A-byte blocks copied from the game's own init.
const TH19_KEY_TEMPLATE: [u8; 0xb4] = [
    0x00, 0x00, 0x01, 0x00, 0x02, 0x00, 0x03, 0x00, 0x04, 0x00, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x01, 0x00, 0x02, 0x00,
    0x05, 0x00, 0x0a, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0x5a, 0x00, 0x58, 0x00, 0x43, 0x00, 0x10, 0x00, 0x1b, 0x00, 0x26, 0x00,
    0x28, 0x00, 0x25, 0x00, 0x27, 0x00, 0x5a, 0x00, 0x58, 0x00, 0x43, 0x00,
    0x10, 0x00, 0x1b, 0x00, 0x47, 0x00, 0x42, 0x00, 0x56, 0x00, 0x4e, 0x00,
    0x28, 0x00, 0x27, 0x00, 0x26, 0x00, 0x25, 0x00, 0x1b, 0x00, 0x65, 0x00,
    0x62, 0x00, 0x61, 0x00, 0x63, 0x00, 0x00, 0x00, 0x01, 0x00, 0x02, 0x00,
    0x03, 0x00, 0x04, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0x00, 0x00, 0x01, 0x00, 0x02, 0x00, 0x05, 0x00, 0x0a, 0x00, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x5a, 0x00, 0x58, 0x00, 0x43, 0x00,
    0x10, 0x00, 0x1b, 0x00, 0x26, 0x00, 0x28, 0x00, 0x25, 0x00, 0x27, 0x00,
    0x5a, 0x00, 0x58, 0x00, 0x43, 0x00, 0x10, 0x00, 0x1b, 0x00, 0x47, 0x00,
    0x42, 0x00, 0x56, 0x00, 0x4e, 0x00, 0x28, 0x00, 0x27, 0x00, 0x26, 0x00,
    0x25, 0x00, 0x1b, 0x00, 0x65, 0x00, 0x62, 0x00, 0x61, 0x00, 0x63, 0x00,
];

/// TH19 display mode byte plus the windowed flag and the scale level. The enum
/// matches TH18/TH20: 0..2 = fullscreen 640/960/1280, 3..7 = the windows.
fn th19_display(display_mode: &str) -> (u8, u8, u8) {
    match display_mode {
        "window_640" => (1, 3, 0),
        "window_960" => (1, 4, 1),
        "window_1280" => (1, 5, 2),
        // fullscreen_fsr / fullscreen_int / unknown: native 1280x960.
        _ => (0, 2, 2),
    }
}

fn apply_th19_config(
    config: &GameConfig,
    game_dir: &Path,
    pfx_dir: Option<&Path>,
) -> Result<(), String> {
    let mut paths = vec![game_dir.join("th19.cfg")];
    if let Some(pfx) = pfx_dir {
        paths.extend(appdata_cfg_paths("th19", pfx));
    }

    let (windowed, mode, scale) = th19_display(&config.display_mode);
    let dz_bytes = config.pad_deadzone.to_le_bytes();

    for path in paths {
        let native = fs::read(&path)
            .ok()
            .filter(|data| data.len() == TH19_CFG_SIZE);
        let fresh = native.is_none();
        let mut data = match native {
            Some(data) => data,
            None => {
                let mut fresh = vec![0u8; TH19_CFG_SIZE];
                fresh[0x04..0xb8].copy_from_slice(&TH19_KEY_TEMPLATE);
                fresh
            }
        };
        data.resize(TH19_CFG_SIZE, 0);

        data[0x00..0x04].copy_from_slice(&TH19_MAGIC.to_le_bytes());

        // 0xC0/0xC2 pad deadzones.
        data[0xc0] = dz_bytes[0];
        data[0xc1] = dz_bytes[1];
        data[0xc2] = dz_bytes[0];
        data[0xc3] = dz_bytes[1];

        data[0xc4] = windowed;
        data[0xc5] = if config.bgm_volume > 0 { 0x01 } else { 0x00 };
        data[0xc6] = if config.se_volume > 0 { 0x01 } else { 0x00 };
        data[0xc7] = mode;
        data[0xc8] = if config.fps_60 { 0x00 } else { 0x01 };
        data[0xc9] = 2;
        data[0xca] = config.bgm_volume.min(100);
        data[0xcb] = config.se_volume.min(100);
        data[0xcc] = 0;
        data[0xcd] = 2;
        data[0xce] = scale;

        let mut flags = u32::from_le_bytes([
            data[0xd0], data[0xd1], data[0xd2], data[0xd3],
        ]);
        flags &= !0x100; // clear "Ask each startup time"
        data[0xd0..0xd4].copy_from_slice(&flags.to_le_bytes());

        // Window position sentinels: 0x80000000 means "center".
        data[0xd4..0xd8].copy_from_slice(&0x8000_0000u32.to_le_bytes());
        data[0xd8..0xdc].copy_from_slice(&0x8000_0000u32.to_le_bytes());
        data[0xdc] = 1;

        if fresh {
            // Remaining defaults from the game's own init routine.
            data[0xf0] = 0x54;
            data[0xf4..0xf8].copy_from_slice(&9u32.to_le_bytes());
            data[0xf8..0xfc].copy_from_slice(&9u32.to_le_bytes());
        }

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

/// TH20/TH18 display modes: 0..2 are fullscreen 640/960/1280 and 3..7 are the
/// matching windows (3=640, 4=960, 5=1280, 6=1920, 7=2560). 8/9 are borderless.
/// `scale_choice` is the size level (0=640, 1=960, 2=1280, 3=1920, 4=2560).
fn th20_display(display_mode: &str) -> (i32, u8) {
    match display_mode {
        "window_640" => (3, 0),
        "window_960" => (4, 1),
        "window_1280" => (5, 2),
        // fullscreen_fsr / fullscreen_int / unknown: native 1280x960.
        _ => (2, 2),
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

        // TH20 stores "Always ask at startup" in bit 7 (0x80) of the flags
        // DWORD. Setting it (as the game's no-config default does) is what
        // re-opened the resolution dialog on every launch.
        let mut flags = u32::from_le_bytes([
            data[0x84], data[0x85], data[0x86], data[0x87],
        ]);
        flags &= !(0x80 | 0x100);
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

/// Squirrel-serialized key `window_mode` (string tag + u32 length 11) followed
/// by the integer tag that precedes its i32 value in the TH13.5/TH14.5
/// `system.dat` (same layout in both, measured 2026-12-06).
const TASOFRO_WINDOW_MODE_KEY: &[u8] = b"\x10\x00\x00\x08\x0b\x00\x00\x00window_mode\x02\x00\x00\x05";

/// `window_mode` value for the launcher display mode: 1 = fullscreen,
/// 0 = windowed (both games only have a native 1280x720 window).
///
/// QA 2026-12-06 (TH13.5 and TH14.5): with `window_mode = 0` inside
/// Gamescope, Wine's title bar shrank the client area to 1280x700 and DXVK
/// recreated the swapchain dozens of times per match (visible screen jumps).
/// With 1 the buffer is 1280x720, there are no recreations and Gamescope can
/// flip directly.
fn tasofro_window_mode(display_mode: &str) -> i32 {
    if display_mode.starts_with("fullscreen") {
        1
    } else {
        0
    }
}

/// Sets `window_mode` inside a decompressed TH13.5/TH14.5 `system.dat`. Returns
/// `Ok(true)` only when the value changed. A missing or repeated key is an
/// unknown layout and is never written.
fn patch_tasofro_window_mode(raw: &mut [u8], value: i32) -> Result<bool, String> {
    let key = TASOFRO_WINDOW_MODE_KEY;
    let mut found = raw.windows(key.len()).enumerate().filter(|(_, w)| *w == key).map(|(i, _)| i);
    let Some(pos) = found.next() else {
        return Err("system.dat sin clave window_mode".to_string());
    };
    if found.next().is_some() {
        return Err("system.dat con window_mode repetido".to_string());
    }
    let at = pos + key.len();
    if at + 4 > raw.len() {
        return Err("system.dat truncado en window_mode".to_string());
    }
    let bytes = value.to_le_bytes();
    if raw[at..at + 4] == bytes {
        return Ok(false);
    }
    raw[at..at + 4].copy_from_slice(&bytes);
    Ok(true)
}

/// Writes only the TH13.5/TH14.5 window/fullscreen flag. The file is never
/// created (the game writes it when its options are saved) and an unknown
/// layout is skipped with a warning instead of blocking the launch.
fn apply_tasofro_window_config(config: &GameConfig, game_dir: &Path) -> Result<(), String> {
    use std::io::{Read, Write};

    let path = game_dir.join("system.dat");
    let Ok(data) = fs::read(&path) else {
        return Ok(());
    };
    let skip = |reason: String| {
        eprintln!("Aviso: {} no se ajusta: {}", path.display(), reason);
        Ok(())
    };
    if data.len() < 5 {
        return skip("archivo demasiado corto".to_string());
    }
    let header = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    let mut raw = Vec::new();
    if let Err(e) = flate2::read::ZlibDecoder::new(&data[4..]).read_to_end(&mut raw) {
        return skip(format!("zlib inválido: {}", e));
    }
    // The shipped file stores the compressed length; keep whichever
    // convention the file already uses.
    let header_is_raw = if header as usize == data.len() - 4 {
        false
    } else if header as usize == raw.len() {
        true
    } else {
        return skip(format!("cabecera desconocida ({})", header));
    };

    match patch_tasofro_window_mode(&mut raw, tasofro_window_mode(&config.display_mode)) {
        Ok(false) => return Ok(()),
        Ok(true) => {}
        Err(reason) => return skip(reason),
    }

    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder
        .write_all(&raw)
        .map_err(|e| format!("Error comprimiendo system.dat: {}", e))?;
    let compressed = encoder
        .finish()
        .map_err(|e| format!("Error comprimiendo system.dat: {}", e))?;
    let header_len = if header_is_raw { raw.len() } else { compressed.len() } as u32;
    let mut out = header_len.to_le_bytes().to_vec();
    out.extend_from_slice(&compressed);

    // Atomic replace: a crash mid-write must not leave the game without its
    // settings file.
    let tmp = game_dir.join("system.dat.launcher-tmp");
    fs::write(&tmp, &out).map_err(|e| format!("Error guardando {}: {}", tmp.display(), e))?;
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Error guardando {}: {}", path.display(), e)
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_tiempo_corrupto_se_corrige_con_la_telemetria() {
        // 3508,9 h leídas de score.dat de TH13 + 617 s reales de sesiones.
        assert_eq!(heal_play_time(12_632_681, Some(617)), Some(617));
        assert_eq!(heal_play_time(12_632_681, None), Some(0));
        // Valores plausibles no se tocan.
        assert_eq!(heal_play_time(1_168, Some(900)), None);
        assert_eq!(heal_play_time(MAX_PLAUSIBLE_PLAY_SECONDS, Some(1)), None);
    }

    #[test]
    fn test_record_session_solo_suma_el_tiempo_medido() {
        let mut s = LauncherSettings::default();
        s.record_session("th13", 300, Some(3_136_560));
        s.record_session("th13", 200, Some(100));
        let st = s.get_stats("th13");
        assert_eq!(st.play_time_seconds, 500);
        assert_eq!(st.high_score, 3_136_560);
    }

    /// Minimal TH13.5/TH14.5 `system.dat` payload around the real `window_mode` key.
    fn tasofro_raw(window_mode: i32) -> Vec<u8> {
        let mut raw = b"\x10\x00\x00\x08\x05\x00\x00\x00vsync\x02\x00\x00\x05\x00\x00\x00\x00".to_vec();
        raw.extend_from_slice(TASOFRO_WINDOW_MODE_KEY);
        raw.extend_from_slice(&window_mode.to_le_bytes());
        raw.extend_from_slice(b"\x10\x00\x00\x08\x08\x00\x00\x00show_fps\x02\x00\x00\x05\x01\x00\x00\x00");
        raw
    }

    fn tasofro_file(raw: &[u8], header_is_raw: bool) -> Vec<u8> {
        use std::io::Write;
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(raw).unwrap();
        let compressed = enc.finish().unwrap();
        let len = if header_is_raw { raw.len() } else { compressed.len() } as u32;
        let mut out = len.to_le_bytes().to_vec();
        out.extend_from_slice(&compressed);
        out
    }

    fn tasofro_read(path: &Path) -> (u32, usize, Vec<u8>) {
        use std::io::Read;
        let data = fs::read(path).unwrap();
        let mut raw = Vec::new();
        flate2::read::ZlibDecoder::new(&data[4..]).read_to_end(&mut raw).unwrap();
        (u32::from_le_bytes([data[0], data[1], data[2], data[3]]), data.len() - 4, raw)
    }

    #[test]
    fn tasofro_fullscreen_sets_window_mode_and_keeps_everything_else() {
        let dir = std::env::temp_dir().join(format!("th145-wm-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("system.dat");
        fs::write(&path, tasofro_file(&tasofro_raw(0), false)).unwrap();

        // TH13.5 shares the layout and the writer.
        let mut th135 = GameConfig::default_for("th135");
        th135.display_mode = "fullscreen_fsr".into();
        apply_game_config(&th135, &dir).expect("th135 fullscreen");
        assert_eq!(tasofro_read(&path).2, tasofro_raw(1), "th135 usa el mismo escritor");
        th135.display_mode = "window_1280".into();
        apply_game_config(&th135, &dir).expect("th135 window");
        assert_eq!(tasofro_read(&path).2, tasofro_raw(0));

        let mut config = GameConfig::default_for("th145");
        config.display_mode = "fullscreen_int".into();
        apply_game_config(&config, &dir).expect("th145 fullscreen");
        let (header, payload, raw) = tasofro_read(&path);
        assert_eq!(raw, tasofro_raw(1), "solo cambia window_mode");
        assert_eq!(header as usize, payload, "conserva la cabecera de longitud comprimida");
        assert!(!dir.join("system.dat.launcher-tmp").exists());

        config.display_mode = "window_960".into();
        apply_game_config(&config, &dir).expect("th145 window");
        assert_eq!(tasofro_read(&path).2, tasofro_raw(0));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tasofro_window_keeps_raw_length_header_and_skips_unknown_or_missing_files() {
        let dir = std::env::temp_dir().join(format!("th145-wm-raw-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("system.dat");
        let config = GameConfig::default_for("th145"); // fullscreen_fsr

        // Missing file: never created.
        apply_game_config(&config, &dir).expect("sin system.dat");
        assert!(!path.exists());

        // Raw-length header convention is preserved.
        fs::write(&path, tasofro_file(&tasofro_raw(0), true)).unwrap();
        apply_game_config(&config, &dir).expect("cabecera raw");
        let (header, _, raw) = tasofro_read(&path);
        assert_eq!(raw, tasofro_raw(1));
        assert_eq!(header as usize, raw.len());

        // Unknown layout (no window_mode key): skipped, file untouched, launch not blocked.
        let unknown = tasofro_file(b"\x10\x00\x00\x08\x05\x00\x00\x00vsync\x02\x00\x00\x05\x00\x00\x00\x00", false);
        fs::write(&path, &unknown).unwrap();
        apply_game_config(&config, &dir).expect("formato desconocido no bloquea");
        assert_eq!(fs::read(&path).unwrap(), unknown);

        // Garbage: skipped too.
        fs::write(&path, b"no es zlib").unwrap();
        apply_game_config(&config, &dir).expect("basura no bloquea");
        assert_eq!(fs::read(&path).unwrap(), b"no es zlib");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tasofro_window_mode_key_must_be_unique() {
        let mut raw = tasofro_raw(0);
        raw.extend_from_slice(TASOFRO_WINDOW_MODE_KEY);
        raw.extend_from_slice(&0i32.to_le_bytes());
        assert!(patch_tasofro_window_mode(&mut raw, 1).is_err());
    }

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
        assert_eq!(data[0x1f], 0x00, "TH13 fullscreen is the 640x480 fullscreen entry");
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
    fn test_th143_and_th165_seed_appdata_without_always_ask() {
        // (game_id, magic, size, fullscreen 1280x960 mode byte, always-ask byte)
        let titles = [
            ("th143", 0x0143_0101u32, 92usize, 2u8, 0x39usize),
            ("th165", 0x0016_5001u32, 100usize, 2u8, 0x29usize),
        ];

        for (game_id, magic, size, resolution, always_ask_offset) in titles {
            let root = std::env::temp_dir().join(format!("test_{}_first_run_cfg", game_id));
            let _ = fs::remove_dir_all(&root);
            let game_dir = root.join("game");
            let appdata_dir = root
                .join("pfx/drive_c/users/tester/AppData/Roaming/ShanghaiAlice")
                .join(game_id);
            fs::create_dir_all(&game_dir).unwrap();
            fs::create_dir_all(&appdata_dir).unwrap();

            // A config the game writes on first boot: valid size/version but
            // with "Always ask" set, which is exactly the startup dialog.
            let mut first_run = vec![0u8; size];
            first_run[0x00..0x04].copy_from_slice(&magic.to_le_bytes());
            first_run[always_ask_offset] = 0x01;
            first_run[0x10] = 0xab; // value the launcher must preserve
            fs::write(appdata_dir.join(format!("{}.cfg", game_id)), &first_run).unwrap();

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
                .expect("Failed to apply modern spin-off config");

            let data =
                fs::read(appdata_dir.join(format!("{}.cfg", game_id))).expect("AppData cfg");
            assert_eq!(data.len(), size, "{} config size", game_id);
            assert_eq!(&data[0x00..0x04], &magic.to_le_bytes(), "{} magic", game_id);
            assert_eq!(data[0x10], 0xab, "{} preserved unknown byte", game_id);
            assert_eq!(data[0x1c], 0x00, "{} fullscreen", game_id);
            assert_eq!(data[0x1f], resolution, "{} 1280x960 slot", game_id);
            assert_eq!(
                data[always_ask_offset] & 0x01,
                0x00,
                "{} always-ask disabled",
                game_id
            );

            let _ = fs::remove_dir_all(&root);
        }
    }

    #[test]
    fn test_modern_seed_tail_matches_engine_layout() {
        // TH14.3 uses the TH14 layout: 0x28/0x2c are window-position
        // sentinels, 0x30 is unused.
        let th143 = default_modern_cfg(modern_spec("th143").unwrap());
        assert_eq!(&th143[0x28..0x2c], &0x8000_0000u32.to_le_bytes());
        assert_eq!(&th143[0x2c..0x30], &0x8000_0000u32.to_le_bytes());
        assert_eq!(&th143[0x30..0x34], &[0u8; 4]);

        // TH16.5 uses the TH16 layout: 0x28 is a flags DWORD (bit 8 is
        // "always ask"), 0x2c/0x30 are sentinels.
        let th165 = default_modern_cfg(modern_spec("th165").unwrap());
        assert_eq!(&th165[0x28..0x2c], &0x0000_0100u32.to_le_bytes());
        assert_eq!(&th165[0x2c..0x30], &0x8000_0000u32.to_le_bytes());
        assert_eq!(&th165[0x30..0x34], &0x8000_0000u32.to_le_bytes());
    }

    #[test]
    fn test_th18_seeds_native_136_byte_config_without_always_ask() {
        let root = std::env::temp_dir().join("test_th18_native_cfg");
        let _ = fs::remove_dir_all(&root);
        let game_dir = root.join("game");
        let appdata_dir = root
            .join("pfx/drive_c/users/tester/AppData/Roaming/ShanghaiAlice")
            .join("th18");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(&appdata_dir).unwrap();

        // A first-run config the game would write: correct version but with
        // "Ask each startup time" (flags bit 0x100) set.
        let mut first_run = vec![0u8; TH18_CFG_SIZE];
        first_run[0x00..0x04].copy_from_slice(&TH18_MAGIC.to_le_bytes());
        first_run[0x50..0x54].copy_from_slice(&0x0000_0100u32.to_le_bytes());
        fs::write(appdata_dir.join("th18.cfg"), &first_run).unwrap();

        let config = GameConfig {
            game_id: "th18".into(),
            display_mode: "fullscreen_fsr".into(),
            lang: "es".into(),
            color_32bit: true,
            fps_60: true,
            bgm_volume: 100,
            se_volume: 80,
            pad_deadzone: 600,
        };

        apply_game_config_in_prefix(&config, &game_dir, Some(&root.join("pfx")))
            .expect("Failed to apply th18 config");

        let data = fs::read(appdata_dir.join("th18.cfg")).expect("AppData th18.cfg");
        assert_eq!(data.len(), TH18_CFG_SIZE, "TH18 validator expects 136 bytes");
        assert_eq!(&data[0x00..0x04], &TH18_MAGIC.to_le_bytes());
        assert_eq!(data[0x44], 0x00, "TH18 fullscreen flag");
        assert_eq!(data[0x47], 2, "TH18 fullscreen 1280x960 mode");
        assert_eq!(data[0x4e], 2, "TH18 scale level for 1280x960");
        let flags = u32::from_le_bytes([data[0x50], data[0x51], data[0x52], data[0x53]]);
        assert_eq!(flags & 0x100, 0, "TH18 always-ask disabled");

        // The stale 100-byte game-dir copy must be normalized as well.
        let game_cfg = fs::read(game_dir.join("th18.cfg")).expect("game-dir th18.cfg");
        assert_eq!(game_cfg.len(), TH18_CFG_SIZE);
        assert_eq!(game_cfg[0x47], 2);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_th19_seeds_native_256_byte_config_without_always_ask() {
        let root = std::env::temp_dir().join("test_th19_native_cfg");
        let _ = fs::remove_dir_all(&root);
        let game_dir = root.join("game");
        let appdata_dir = root
            .join("pfx/drive_c/users/tester/AppData/Roaming/ShanghaiAlice")
            .join("th19");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(&appdata_dir).unwrap();

        // A first-run config with the real version and "Always ask" set.
        let mut first_run = vec![0u8; TH19_CFG_SIZE];
        first_run[0x00..0x04].copy_from_slice(&TH19_MAGIC.to_le_bytes());
        first_run[0xd0..0xd4].copy_from_slice(&0x0000_0100u32.to_le_bytes());
        fs::write(appdata_dir.join("th19.cfg"), &first_run).unwrap();

        let config = GameConfig {
            game_id: "th19".into(),
            display_mode: "fullscreen_fsr".into(),
            lang: "es".into(),
            color_32bit: true,
            fps_60: true,
            bgm_volume: 100,
            se_volume: 80,
            pad_deadzone: 600,
        };

        apply_game_config_in_prefix(&config, &game_dir, Some(&root.join("pfx")))
            .expect("Failed to apply th19 config");

        let data = fs::read(appdata_dir.join("th19.cfg")).expect("AppData th19.cfg");
        assert_eq!(data.len(), TH19_CFG_SIZE, "TH19 validator expects 256 bytes");
        assert_eq!(&data[0x00..0x04], &TH19_MAGIC.to_le_bytes());
        assert_eq!(data[0xc4], 0x00, "TH19 fullscreen flag");
        assert_eq!(data[0xc7], 2, "TH19 fullscreen 1280x960 mode");
        assert_eq!(data[0xce], 2, "TH19 scale level for 1280x960");
        let flags = u32::from_le_bytes([data[0xd0], data[0xd1], data[0xd2], data[0xd3]]);
        assert_eq!(flags & 0x100, 0, "TH19 always-ask disabled");

        // The stale 100-byte game-dir copy must be normalized as well.
        let game_cfg = fs::read(game_dir.join("th19.cfg")).expect("game-dir th19.cfg");
        assert_eq!(game_cfg.len(), TH19_CFG_SIZE);
        assert_eq!(game_cfg[0xc7], 2);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_th185_seeds_native_config_and_clears_always_ask() {
        let root = std::env::temp_dir().join("test_th185_native_cfg");
        let _ = fs::remove_dir_all(&root);
        let game_dir = root.join("game");
        let appdata_dir = root
            .join("pfx/drive_c/users/tester/AppData/Roaming/ShanghaiAlice")
            .join("th185");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(&appdata_dir).unwrap();

        let mut first_run = vec![0u8; TH18_CFG_SIZE];
        first_run[0x00..0x04].copy_from_slice(&0x0185_0002u32.to_le_bytes());
        first_run[0x50..0x54].copy_from_slice(&0x0000_0100u32.to_le_bytes());
        fs::write(appdata_dir.join("th185.cfg"), &first_run).unwrap();

        let config = GameConfig {
            game_id: "th185".into(),
            display_mode: "fullscreen_fsr".into(),
            lang: "es".into(),
            color_32bit: true,
            fps_60: true,
            bgm_volume: 100,
            se_volume: 80,
            pad_deadzone: 600,
        };

        apply_game_config_in_prefix(&config, &game_dir, Some(&root.join("pfx")))
            .expect("Failed to apply th185 config");

        let data = fs::read(appdata_dir.join("th185.cfg")).expect("AppData th185.cfg");
        assert_eq!(data.len(), TH18_CFG_SIZE);
        assert_eq!(&data[0x00..0x04], &0x0185_0002u32.to_le_bytes());
        assert_eq!(data[0x47], 2, "TH18.5 fullscreen 1280x960 mode");
        let flags = u32::from_le_bytes([data[0x50], data[0x51], data[0x52], data[0x53]]);
        assert_eq!(flags & 0x100, 0, "TH18.5 always-ask disabled");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_th20_fullscreen_1280_and_no_always_ask() {
        let root = std::env::temp_dir().join("test_th20_fullscreen_cfg");
        let _ = fs::remove_dir_all(&root);
        let game_dir = root.join("game");
        let appdata_dir = root
            .join("pfx/drive_c/users/tester/AppData/Roaming/ShanghaiAlice")
            .join("th20");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(&appdata_dir).unwrap();

        let config = GameConfig {
            game_id: "th20".into(),
            display_mode: "fullscreen_fsr".into(),
            lang: "es".into(),
            color_32bit: true,
            fps_60: true,
            bgm_volume: 100,
            se_volume: 80,
            pad_deadzone: 600,
        };

        apply_game_config_in_prefix(&config, &game_dir, Some(&root.join("pfx")))
            .expect("Failed to apply th20 config");

        let data = fs::read(appdata_dir.join("th20.cfg")).expect("AppData th20.cfg");
        assert_eq!(data.len(), 176);
        assert_eq!(&data[0x00..0x04], &0x0020_0002u32.to_le_bytes());
        assert_eq!(&data[0x04..0x08], &176u32.to_le_bytes());
        assert_eq!(
            i32::from_le_bytes([data[0x78], data[0x79], data[0x7a], data[0x7b]]),
            2,
            "TH20 fullscreen 1280x960 mode"
        );
        assert_eq!(data[0x82], 2, "TH20 scale level for 1280x960");
        let flags = u32::from_le_bytes([data[0x84], data[0x85], data[0x86], data[0x87]]);
        assert_eq!(flags & 0x80, 0, "TH20 always-ask disabled");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_modern_display_mode_enum_matches_engine_contract() {
        // TH14–TH17 (custom.exe): 0x1f is only the resolution 640/960/1280 =
        // 0/1/2; fullscreen is the 0x1c checkbox, at native 1280x960.
        for game_id in ["th14", "th143", "th15", "th16", "th165", "th17"] {
            let spec = modern_spec(game_id).unwrap();
            assert_eq!(modern_window_settings("window_640", spec), (1, 0), "{game_id}");
            assert_eq!(modern_window_settings("window_960", spec), (1, 1), "{game_id}");
            assert_eq!(modern_window_settings("window_1280", spec), (1, 2), "{game_id}");
            assert_eq!(modern_window_settings("fullscreen_fsr", spec), (0, 2), "{game_id}");
            assert_eq!(modern_window_settings("fullscreen_int", spec), (0, 2), "{game_id}");
            assert!(spec.modes.iter().all(|m| *m <= 2), "{game_id}: valor fuera de rango");
        }

        // TH13 (custom.exe): 0 = fullscreen 640x480, 1..3 = window 640/960/1280.
        let th13 = modern_spec("th13").unwrap();
        assert_eq!(modern_window_settings("fullscreen_fsr", th13), (0, 0));
        assert_eq!(modern_window_settings("window_640", th13), (1, 1));
        assert_eq!(modern_window_settings("window_960", th13), (1, 2));
        assert_eq!(modern_window_settings("window_1280", th13), (1, 3));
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
    fn test_th13_fullscreen_repairs_stale_window_slot() {
        let root = std::env::temp_dir().join("test_th13_stale_appdata_cfg");
        let _ = fs::remove_dir_all(&root);
        let game_dir = root.join("game");
        let appdata_dir = root.join("pfx/drive_c/users/tester/AppData/Roaming/ShanghaiAlice/th13");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(&appdata_dir).unwrap();

        // A config left by older launchers at 0x1f = 3, which in TH13's
        // custom.exe is «window 1280x960»: inside Gamescope it became a
        // 1280x940 window with swapchain recreations. Fullscreen must be 0
        // (fullscreen 640x480); Gamescope runs TH13 at 640x480 and scales it.
        let mut stale = DEFAULT_TH13_CFG.to_vec();
        stale[0x1c] = 0x00;
        stale[0x1f] = 0x03;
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
        assert_eq!(data[0x1f], 0x00, "fullscreen 640x480 entry");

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
