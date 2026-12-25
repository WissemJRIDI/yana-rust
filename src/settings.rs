use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
pub enum Lang {
    #[default]
    En,
    It,
    De,
    Fr,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
    pub hover_open: bool, // false = click to open
    pub hover_dwell_ms: u64,
    pub close_grace_ms: u64,
    pub frosted_glass: bool,
    pub ambient_glow: bool,
    pub tinted_controls: bool,
    pub always_show_live: bool, // keep live activity over crowded menu/task bar
    pub hud_enabled: bool,
    pub notch_width: f32, // virtual notch width (logical points)
    pub latitude: f64,    // rounded to 2dp before any request (~1 km)
    pub longitude: f64,
    pub weather_place: String,
    pub calendar_ics_path: String, // local .ics import (read-only)
    pub launch_at_login: bool,
    pub muted_apps: Vec<String>, // notification pop-up mute list
    pub shelf: Vec<String>,      // persisted shelf file paths
    pub tasks_done_today: u32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: Lang::En,
            hover_open: true,
            hover_dwell_ms: 130,
            close_grace_ms: 380,
            frosted_glass: true,
            ambient_glow: true,
            tinted_controls: true,
            always_show_live: true,
            hud_enabled: true,
            notch_width: 190.0,
            latitude: 52.52,
            longitude: 13.40,
            weather_place: "Berlin".into(),
            calendar_ics_path: String::new(),
            launch_at_login: false,
            muted_apps: Vec::new(),
            shelf: Vec::new(),
            tasks_done_today: 0,
        }
    }
}
impl Settings {
    pub fn path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("yana-rust").join("settings.json")
    }
    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) {
        let p = Self::path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, s);
        }
    }
}
