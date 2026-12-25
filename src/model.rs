use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Home,
    Audio,
    Widgets,
    System,
    Notifications,
    Messages,
    Phone,
    Shelf,
}
impl Tab {
    pub const ALL: [Tab; 8] = [
        Tab::Home,
        Tab::Audio,
        Tab::Widgets,
        Tab::System,
        Tab::Notifications,
        Tab::Messages,
        Tab::Phone,
        Tab::Shelf,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Tab::Home => "home",
            Tab::Audio => "audio",
            Tab::Widgets => "widgets",
            Tab::System => "system",
            Tab::Notifications => "notifications",
            Tab::Messages => "messages",
            Tab::Phone => "phone",
            Tab::Shelf => "shelf",
        }
    }
    pub fn glyph(self) -> &'static str {
        match self {
            Tab::Home => "⌂",
            Tab::Audio => "♪",
            Tab::Widgets => "▦",
            Tab::System => "⚙",
            Tab::Notifications => "🔔",
            Tab::Messages => "✉",
            Tab::Phone => "☎",
            Tab::Shelf => "▤",
        }
    }
    pub fn next(self, dir: i32) -> Tab {
        let i = Tab::ALL.iter().position(|t| *t == self).unwrap_or(0) as i32;
        Tab::ALL[(i + dir).rem_euclid(8) as usize]
    }
}

/// Notch state machine: Closed (pill) -> Peek (live activity / HUD) -> Open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotchState {
    Closed,
    Peek,
    Open,
}

#[derive(Clone, Default, Debug)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub position_s: f64,
    pub duration_s: f64,
    pub shuffle: bool,
    pub source: String,               // "Spotify" | "Music" | "Universal"
    pub artwork_rgb: Option<[u8; 3]>, // dominant colour for ambient glow
}
impl Track {
    pub fn active(&self) -> bool {
        !self.title.is_empty()
    }
}

#[derive(Clone, Debug)]
pub struct Notification {
    pub id: u64,
    pub app: String,
    pub title: String,
    pub body: String,
    pub at: String,
}
#[derive(Clone, Debug)]
pub struct Message {
    pub from: String,
    pub preview: String,
    pub at: String,
    pub unread: bool,
}
#[derive(Clone, Debug)]
pub struct Call {
    pub name: String,
    pub at: String,
    pub missed: bool,
}
#[derive(Clone, Debug)]
pub struct CalEvent {
    pub title: String,
    pub start: String,
    pub join_url: Option<String>,
    pub starts_in_min: i64,
}
#[derive(Clone, Default, Debug)]
pub struct Weather {
    pub place: String,
    pub temp_c: f64,
    pub code: i64,
    pub hourly: Vec<(String, f64, i64)>,
}
impl Weather {
    pub fn label(&self) -> &'static str {
        weather_label(self.code)
    }
}
pub fn weather_label(code: i64) -> &'static str {
    match code {
        0 => "Clear",
        1..=3 => "Partly cloudy",
        45 | 48 => "Fog",
        51..=57 => "Drizzle",
        61..=67 => "Rain",
        71..=77 => "Snow",
        80..=82 => "Showers",
        95..=99 => "Thunderstorm",
        _ => "—",
    }
}
pub fn weather_glyph(code: i64) -> &'static str {
    match code {
        0 => "☀",
        1..=3 => "⛅",
        45 | 48 => "🌫",
        51..=67 => "🌧",
        71..=77 => "❄",
        80..=82 => "🌦",
        95..=99 => "⛈",
        _ => "·",
    }
}

#[derive(Clone, Default, Debug)]
pub struct SysStats {
    pub cpu_pct: f32,
    pub ram_pct: f32,
    pub battery_pct: Option<f32>,
    pub charging: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HudKind {
    Volume,
    Brightness,
    Charging,
    LowBattery,
}
#[derive(Clone, Debug)]
pub struct Hud {
    pub kind: HudKind,
    pub value: f32,
    pub until: Instant,
}
impl Hud {
    pub fn new(kind: HudKind, value: f32) -> Self {
        Self {
            kind,
            value,
            until: Instant::now() + Duration::from_millis(1600),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Countdown {
    pub label: String,
    pub total: Duration,
    pub remaining: Duration,
    pub running: bool,
    pub is_break: bool,
}
impl Countdown {
    pub fn new(label: &str, mins: u64, is_break: bool) -> Self {
        let d = Duration::from_secs(mins * 60);
        Self {
            label: label.into(),
            total: d,
            remaining: d,
            running: false,
            is_break,
        }
    }
    pub fn tick(&mut self, dt: Duration) -> bool {
        // returns true on finish
        if !self.running {
            return false;
        }
        if self.remaining <= dt {
            self.remaining = Duration::ZERO;
            self.running = false;
            true
        } else {
            self.remaining -= dt;
            false
        }
    }
    pub fn mmss(&self) -> String {
        let s = self.remaining.as_secs();
        format!("{:02}:{:02}", s / 60, s % 60)
    }
    pub fn frac(&self) -> f32 {
        if self.total.is_zero() {
            0.0
        } else {
            1.0 - self.remaining.as_secs_f32() / self.total.as_secs_f32()
        }
    }
}

/// Spring-ish critically damped easing toward a target in [0,1].
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
}
impl Spring {
    pub fn new() -> Self {
        Self { x: 0.0, v: 0.0 }
    }
    pub fn step(&mut self, target: f32, dt: f32) {
        let (k, c) = (170.0f32, 24.0f32); // soft overshoot settle
        let a = k * (target - self.x) - c * self.v;
        self.v += a * dt;
        self.x += self.v * dt;
        if (target - self.x).abs() < 0.001 && self.v.abs() < 0.01 {
            self.x = target;
            self.v = 0.0;
        }
    }
    pub fn settled(&self, target: f32) -> bool {
        (self.x - target).abs() < 0.002
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tab_wraps() {
        assert_eq!(Tab::Home.next(-1), Tab::Shelf);
        assert_eq!(Tab::Shelf.next(1), Tab::Home);
    }
    #[test]
    fn countdown_finishes() {
        let mut c = Countdown::new("t", 1, false);
        c.running = true;
        assert!(!c.tick(Duration::from_secs(30)));
        assert_eq!(c.mmss(), "00:30");
        assert!(c.tick(Duration::from_secs(31)));
        assert!(!c.running);
    }
    #[test]
    fn spring_converges() {
        let mut s = Spring::new();
        for _ in 0..240 {
            s.step(1.0, 1.0 / 120.0);
        }
        assert!(s.settled(1.0));
    }
    #[test]
    fn weather_codes() {
        assert_eq!(weather_label(0), "Clear");
        assert_eq!(weather_label(95), "Thunderstorm");
    }
}
