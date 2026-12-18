use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Which source channel(s) a speaker plays.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Left,
    Right,
    /// (L + R) / 2 — useful for a single speaker or a future centre/sub.
    Mono,
}

impl Role {
    pub const ALL: [Role; 3] = [Role::Left, Role::Right, Role::Mono];

    pub fn label(self) -> &'static str {
        match self {
            Role::Left => "Left",
            Role::Right => "Right",
            Role::Mono => "Mono (L+R)",
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            Role::Left => 0,
            Role::Right => 1,
            Role::Mono => 2,
        }
    }

    pub fn from_u8(v: u8) -> Role {
        match v {
            0 => Role::Left,
            1 => Role::Right,
            _ => Role::Mono,
        }
    }
}

/// Where the app reads the system audio from.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Source {
    pub device: String,
    /// true = capture what is played *to* an output device (e.g. Steam Streaming Speakers),
    /// false = read a recording device (e.g. VB-Cable's "CABLE Output").
    pub loopback: bool,
}

impl Source {
    pub fn label(&self) -> String {
        if self.loopback {
            format!("{}  [loopback of output]", self.device)
        } else {
            format!("{}  [recording device]", self.device)
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct SpeakerCfg {
    pub device: Option<String>,
    pub role: Role,
    pub delay_ms: f32,
    pub volume: f32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Config {
    pub source: Option<Source>,
    pub speakers: Vec<SpeakerCfg>,
    pub mic: Option<String>,
    /// Extra buffering kept in every speaker's queue to absorb timing jitter.
    pub safety_ms: f32,
    /// On Start, make the virtual source device the Windows default output; on Stop/exit,
    /// switch back. Only for loopback sources (e.g. "BT Surround Speakers").
    pub auto_switch: bool,
    /// Device to switch back to on Stop. None = whatever was default before Start.
    pub normal_output: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            source: None,
            speakers: vec![
                SpeakerCfg { device: None, role: Role::Left, delay_ms: 0.0, volume: 1.0 },
                SpeakerCfg { device: None, role: Role::Right, delay_ms: 0.0, volume: 1.0 },
            ],
            mic: None,
            safety_ms: 50.0,
            auto_switch: true,
            normal_output: None,
        }
    }
}

/// Portable mode: if a file named `portable` sits next to the exe, settings live beside it
/// (e.g. on a USB stick). Otherwise they go to %APPDATA%\BtSurround.
fn config_path() -> PathBuf {
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)) {
        if dir.join("portable").exists() {
            return dir.join("config.json");
        }
    }
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("BtSurround").join("config.json")
}

impl Config {
    pub fn load() -> Config {
        let mut cfg: Config = std::fs::read_to_string(config_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        while cfg.speakers.len() < 2 {
            cfg.speakers.push(Config::default().speakers[cfg.speakers.len()].clone());
        }
        cfg
    }

    pub fn save(&self) {
        let path = config_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, s);
        }
    }
}
