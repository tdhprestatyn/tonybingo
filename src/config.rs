use macroquad::prelude::KeyCode;
use serde::Deserialize;
use std::path::PathBuf;

pub const DEFAULT_CONFIG: &str = include_str!("../tonybingo.toml");

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub display: DisplayCfg,
    pub controls: ControlsCfg,
    pub gpio: GpioCfg,
    pub payout: PayoutCfg,
    pub money: MoneyCfg,
    pub compensator: CompensatorCfg,
    pub game: GameCfg,
    pub prizes: PrizesCfg,
    pub drum: DrumCfg,
    pub sound: SoundCfg,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SoundCfg {
    pub enabled: bool,
    pub volume: f32,
    /// Optional WAV/OGG overrides keyed by effect name; missing entries use built-in sounds.
    #[serde(default)]
    pub files: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DisplayCfg {
    pub fullscreen: bool,
    pub window_width: i32,
    pub window_height: i32,
    pub msaa_samples: i32,
    pub font_paths: Vec<String>,
    pub hide_cursor: bool,
    pub allow_escape_quit: bool,
    pub show_fps: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ControlsCfg {
    pub accept: Vec<String>,
    pub reject: Vec<String>,
    pub coin: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GpioCfg {
    pub enabled: bool,
    pub accept: u8,
    pub reject: u8,
    pub coin: u8,
    pub active_low: bool,
    pub debounce_ms: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PayoutCfg {
    pub enabled: bool,
    pub pin: u8,
    pub coin_value: i64,
    pub pulse_high_ms: u64,
    pub pulse_low_ms: u64,
    pub active_high: bool,
    pub confirm_pin: u8,
    pub confirm_active_low: bool,
    pub confirm_debounce_ms: u32,
    pub confirm_timeout_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MoneyCfg {
    pub currency_symbol: String,
    pub coin_value: i64,
    pub game_cost: i64,
    pub float: i64,
    pub payout_percentage: f64,
    pub state_file: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CompensatorCfg {
    pub generosity_min: f32,
    pub generosity_max: f32,
    pub pool_reference: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GameCfg {
    pub game_time_secs: f32,
    pub start_delay_secs: f32,
    pub draw_delay_secs: f32,
    pub draw_anim_secs: f32,
    pub tray_anim_secs: f32,
    pub game_over_secs: f32,
    pub stars_in_drum: u32,
    pub skulls_in_drum: u32,
    pub mystery_in_drum: u32,
    pub mystery_bonus_secs: f32,
    pub skull_penalty_secs: f32,
    pub wrong_decision_penalty_secs: f32,
    pub instant_line_in_drum: u32,
    pub stars_for_jackpot: u32,
    pub jackpot: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PrizesCfg {
    pub one_line: PrizeCfg,
    pub two_lines: PrizeCfg,
    pub full_house: PrizeCfg,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PrizeCfg {
    pub start: i64,
    pub decrement: i64,
    pub minimum: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DrumCfg {
    pub physics_hz: f32,
    pub ball_radius: f32,
    pub gravity: f32,
    pub air_jet: f32,
    pub swirl: f32,
    pub turbulence: f32,
    pub damping: f32,
    pub restitution: f32,
    pub max_speed: f32,
}

/// Config path is the first command line argument, or `tonybingo.toml` in the working directory.
pub fn config_path() -> PathBuf {
    std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("tonybingo.toml"))
}

impl Config {
    pub fn load() -> Config {
        let path = config_path();
        if !path.exists() {
            if let Err(e) = std::fs::write(&path, DEFAULT_CONFIG) {
                eprintln!("Could not write default config {}: {e}", path.display());
            }
        }
        let text = std::fs::read_to_string(&path).unwrap_or_else(|_| DEFAULT_CONFIG.to_string());
        match toml::from_str(&text) {
            Ok(cfg) => cfg,
            Err(e) => {
                eprintln!("Invalid config {}: {e}", path.display());
                std::process::exit(1);
            }
        }
    }
}

pub fn parse_keys(names: &[String]) -> Vec<KeyCode> {
    names
        .iter()
        .filter_map(|n| {
            let key = parse_key(n);
            if key.is_none() {
                eprintln!("Unknown key name in config: {n}");
            }
            key
        })
        .collect()
}

fn parse_key(name: &str) -> Option<KeyCode> {
    use KeyCode::*;
    Some(match name {
        "Kp0" => Kp0, "Kp1" => Kp1, "Kp2" => Kp2, "Kp3" => Kp3, "Kp4" => Kp4,
        "Kp5" => Kp5, "Kp6" => Kp6, "Kp7" => Kp7, "Kp8" => Kp8, "Kp9" => Kp9,
        "Key0" => Key0, "Key1" => Key1, "Key2" => Key2, "Key3" => Key3, "Key4" => Key4,
        "Key5" => Key5, "Key6" => Key6, "Key7" => Key7, "Key8" => Key8, "Key9" => Key9,
        "Space" => Space, "Enter" => Enter, "KpEnter" => KpEnter,
        "Left" => Left, "Right" => Right, "Up" => Up, "Down" => Down,
        "A" => A, "B" => B, "C" => C, "D" => D, "E" => E, "F" => F, "G" => G,
        "H" => H, "I" => I, "J" => J, "K" => K, "L" => L, "M" => M, "N" => N,
        "O" => O, "P" => P, "Q" => Q, "R" => R, "S" => S, "T" => T, "U" => U,
        "V" => V, "W" => W, "X" => X, "Y" => Y, "Z" => Z,
        _ => return None,
    })
}
