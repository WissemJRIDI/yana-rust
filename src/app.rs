use crate::i18n::t;
use crate::model::*;
use crate::platform::{self, MediaCmd};
use crate::settings::{Lang, Settings};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

const W: f32 = 780.0;
const TEXT: egui::Color32 = egui::Color32::from_rgb(245, 245, 247);
const DIM: egui::Color32 = egui::Color32::from_rgb(168, 168, 178);
const FAINT: egui::Color32 = egui::Color32::from_rgb(110, 110, 122);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(94, 200, 250);
const GREEN: egui::Color32 = egui::Color32::from_rgb(52, 199, 123);

enum BgMsg {
    Track(Track),
    Stats(SysStats),
    Weather(Weather),
    Events(Vec<CalEvent>),
}

pub struct YanaApp {
    settings: Settings,
    state: NotchState,
    spring: Spring,
    tab: Tab,
    pinned: bool,
    hover_since: Option<Instant>,
    away_since: Option<Instant>,
    track: Track,
    volume: f32,
    muted: bool,
    brightness: f32,
    hud: Option<Hud>,
    stats: SysStats,
    weather: Option<Weather>,
    events: Vec<CalEvent>,
    notifications: Vec<Notification>,
    messages: Vec<Message>,
    calls: Vec<Call>,
    timer: Countdown,
    custom_mins: u64,
    reply_text: String,
    keypad: String,
    show_settings: bool,
    last_tick: Instant,
    last_poll: Instant,
    last_battery: Option<f32>,
    was_charging: bool,
    reminded: Vec<String>,
    drag_start: Option<egui::Pos2>,
    tx: Sender<BgMsg>,
    rx: Receiver<BgMsg>,
    tray: Option<crate::tray::Tray>,
    positioned: bool,
    passthrough: bool,
}

impl YanaApp {
    pub fn new() -> Self {
        let settings = Settings::load();
        let (tx, rx) = channel();
        let app = Self {
            settings,
            state: NotchState::Closed,
            spring: Spring::new(),
            tab: Tab::Home,
            pinned: false,
            hover_since: None,
            away_since: None,
            track: Track::default(),
            volume: 0.5,
            muted: false,
            brightness: 0.7,
            hud: None,
            stats: SysStats::default(),
            weather: None,
            events: Vec::new(),
            notifications: Vec::new(),
            messages: Vec::new(),
            calls: Vec::new(),
            timer: Countdown::new("Pomodoro", 25, false),
            custom_mins: 10,
            reply_text: String::new(),
            keypad: String::new(),
            show_settings: false,
            last_tick: Instant::now(),
            last_poll: Instant::now() - Duration::from_secs(60),
            last_battery: None,
            was_charging: false,
            reminded: Vec::new(),
            drag_start: None,
            tx,
            rx,
            tray: crate::tray::Tray::new(),
            positioned: false,
            passthrough: false,
        };
        app.refresh_weather();
        app.refresh_calendar();
        app
    }
    fn refresh_weather(&self) {
        let (tx, lat, lon, place) = (
            self.tx.clone(),
            self.settings.latitude,
            self.settings.longitude,
            self.settings.weather_place.clone(),
        );
        std::thread::spawn(move || {
            if let Some(w) = platform::weather(lat, lon, &place) {
                let _ = tx.send(BgMsg::Weather(w));
            }
        });
    }
    fn refresh_calendar(&self) {
        if self.settings.calendar_ics_path.is_empty() {
            return;
        }
        let (tx, path) = (self.tx.clone(), self.settings.calendar_ics_path.clone());
        std::thread::spawn(move || {
            let _ = tx.send(BgMsg::Events(platform::calendar_ics(&path)));
        });
    }
    fn poll_background(&mut self) {
        if self.last_poll.elapsed() < Duration::from_secs(3) {
            return;
        }
        self.last_poll = Instant::now();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(BgMsg::Track(platform::now_playing()));
            let _ = tx.send(BgMsg::Stats(platform::sys_stats()));
        });
    }
    fn drain(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                BgMsg::Track(tr) => {
                    if tr.active() {
                        self.track = tr;
                    }
                }
                BgMsg::Stats(s) => {
                    if let Some(b) = s.battery_pct {
                        if s.charging && !self.was_charging && self.settings.hud_enabled {
                            self.hud = Some(Hud::new(HudKind::Charging, b / 100.0));
                        }
                        if !s.charging
                            && (b <= 20.0 && self.last_battery.map(|p| p > 20.0).unwrap_or(false)
                                || b <= 10.0
                                    && self.last_battery.map(|p| p > 10.0).unwrap_or(false))
                            && self.settings.hud_enabled
                        {
                            self.hud = Some(Hud::new(HudKind::LowBattery, b / 100.0));
                        }
                        self.last_battery = Some(b);
                    }
                    self.was_charging = s.charging;
                    self.stats = s;
                }
                BgMsg::Weather(w) => self.weather = Some(w),
                BgMsg::Events(e) => {
                    for ev in &e {
                        if ev.starts_in_min == 10 && !self.reminded.contains(&ev.title) {
                            self.reminded.push(ev.title.clone());
                            self.push_notification("Calendar", &ev.title, "Starts in 10 minutes");
                        }
                    }
                    self.events = e;
                }
            }
        }
    }
    fn push_notification(&mut self, app: &str, title: &str, body: &str) {
        if self.settings.muted_apps.iter().any(|a| a == app) {
            return;
        }
        let id = self.notifications.len() as u64 + 1;
        self.notifications.insert(
            0,
            Notification {
                id,
                app: app.into(),
                title: title.into(),
                body: body.into(),
                at: chrono::Local::now().format("%H:%M").to_string(),
            },
        );
        if self.state == NotchState::Closed {
            self.state = NotchState::Peek;
        }
    }
    fn live_activity(&self) -> bool {
        self.track.playing || self.timer.running || self.hud.is_some()
    }
    fn target_open(&self) -> f32 {
        match self.state {
            NotchState::Open => 1.0,
            NotchState::Peek => 0.32,
            NotchState::Closed => 0.0,
        }
    }
}

fn pill_button(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let fill = if active {
        egui::Color32::from_rgb(44, 44, 52)
    } else {
        egui::Color32::TRANSPARENT
    };
    egui::Frame::new()
        .fill(fill)
        .corner_radius(egui::CornerRadius::same(14))
        .inner_margin(egui::Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(egui::RichText::new(label).size(13.0).color(if active {
                    TEXT
                } else {
                    DIM
                }))
                .sense(egui::Sense::click()),
            )
        })
        .inner
}
fn ring(ui: &mut egui::Ui, frac: f32, label: &str, value: &str, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(84.0, 96.0), egui::Sense::hover());
    let c = rect.center() - egui::vec2(0.0, 8.0);
    let p = ui.painter();
    p.circle_stroke(
        c,
        30.0,
        egui::Stroke::new(6.0, egui::Color32::from_rgb(48, 48, 56)),
    );
    let steps = 48;
    let pts: Vec<egui::Pos2> = (0..=steps)
        .map(|i| {
            let a = -std::f32::consts::FRAC_PI_2
                + frac.clamp(0.0, 1.0) * std::f32::consts::TAU * i as f32 / steps as f32;
            c + egui::vec2(a.cos(), a.sin()) * 30.0
        })
        .collect();
    p.add(egui::Shape::line(pts, egui::Stroke::new(6.0, color)));
    p.text(
        c,
        egui::Align2::CENTER_CENTER,
        value,
        egui::FontId::proportional(14.0),
        TEXT,
    );
    p.text(
        rect.center_bottom() - egui::vec2(0.0, 2.0),
        egui::Align2::CENTER_BOTTOM,
        label,
        egui::FontId::proportional(11.0),
        DIM,
    );
}
fn equalizer(ui: &mut egui::Ui, playing: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(26.0, 18.0), egui::Sense::hover());
    let time = ui.input(|i| i.time) as f32;
    for i in 0..4 {
        let h = if playing {
            6.0 + 9.0 * (0.5 + 0.5 * (time * 6.0 + i as f32 * 1.7).sin())
        } else {
            4.0
        };
        let x = rect.left() + 3.0 + i as f32 * 6.0;
        ui.painter().rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(x, rect.bottom() - h),
                egui::pos2(x + 3.5, rect.bottom()),
            ),
            egui::CornerRadius::same(2),
            GREEN,
        );
    }
}

impl YanaApp {
    fn closed_pill(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        // Live activity flanks the virtual notch: artwork disc left,
        // equalizer / timer right — the Dynamic Island signature.
        let p = ui.painter();
        let cy = rect.center().y;
        if self.track.active() {
            let c = egui::pos2(rect.left() + 26.0, cy);
            let col = self
                .track
                .artwork_rgb
                .map(|[r, g, b]| egui::Color32::from_rgb(r, g, b))
                .unwrap_or(egui::Color32::from_rgb(70, 70, 84));
            p.circle_filled(c, 13.0, col);
            p.circle_filled(c, 4.5, egui::Color32::from_rgb(18, 18, 22));
            let eq_rect = egui::Rect::from_min_size(
                egui::pos2(rect.right() - 34.0, cy - 9.0),
                egui::vec2(26.0, 18.0),
            );
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(eq_rect));
            equalizer(&mut child, self.track.playing);
        } else if self.timer.running {
            p.text(
                egui::pos2(rect.right() - 14.0, cy),
                egui::Align2::RIGHT_CENTER,
                self.timer.mmss(),
                egui::FontId::proportional(14.0),
                ACCENT,
            );
            p.text(
                egui::pos2(rect.left() + 14.0, cy),
                egui::Align2::LEFT_CENTER,
                "◷",
                egui::FontId::proportional(15.0),
                DIM,
            );
        } else {
            p.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                chrono::Local::now().format("%H:%M").to_string(),
                egui::FontId::proportional(13.0),
                DIM,
            );
        }
    }
    fn hud_view(&mut self, ui: &mut egui::Ui) {
        if let Some(h) = &self.hud {
            let (glyph, label) = match h.kind {
                HudKind::Volume => ("♪", t(self.settings.lang, "volume")),
                HudKind::Brightness => ("☀", t(self.settings.lang, "brightness")),
                HudKind::Charging => ("⚡", t(self.settings.lang, "charging")),
                HudKind::LowBattery => ("🪫", t(self.settings.lang, "battery")),
            };
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(glyph).size(18.0).color(TEXT));
                ui.label(egui::RichText::new(label).size(13.0).color(DIM));
                ui.add(egui::ProgressBar::new(h.value.clamp(0.0, 1.0)).desired_width(180.0));
                ui.label(egui::RichText::new(format!("{}%", (h.value * 100.0) as i32)).color(TEXT));
            });
        }
    }
    fn media_controls(&mut self, ui: &mut egui::Ui, compact: bool) {
        ui.horizontal(|ui| {
            if ui.button("⏮").clicked() {
                platform::media(MediaCmd::Prev);
            }
            let label = if self.track.playing { "⏸" } else { "▶" };
            if ui
                .add(egui::Button::new(egui::RichText::new(label).size(18.0)))
                .clicked()
            {
                platform::media(MediaCmd::PlayPause);
                self.track.playing = !self.track.playing;
            }
            if ui.button("⏭").clicked() {
                platform::media(MediaCmd::Next);
            }
            if !compact {
                let sh = if self.track.shuffle {
                    "🔀•"
                } else {
                    "🔀"
                };
                if ui.button(sh).clicked() {
                    platform::toggle_shuffle();
                    self.track.shuffle = !self.track.shuffle;
                }
            }
        });
        if self.track.duration_s > 0.0 {
            let mut frac = (self.track.position_s / self.track.duration_s).clamp(0.0, 1.0) as f32;
            if ui
                .add(egui::Slider::new(&mut frac, 0.0..=1.0).show_value(false))
                .changed()
            {
                platform::seek(frac as f64);
                self.track.position_s = frac as f64 * self.track.duration_s;
            }
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(fmt_time(self.track.position_s))
                        .small()
                        .color(FAINT),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(fmt_time(self.track.duration_s))
                            .small()
                            .color(FAINT),
                    );
                });
            });
        }
    }
}
fn fmt_time(s: f64) -> String {
    let s = s.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

impl YanaApp {
    fn tab_home(&mut self, ui: &mut egui::Ui) {
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            ui.label(
                egui::RichText::new(t(self.settings.lang, "now_playing"))
                    .small()
                    .color(FAINT),
            );
            if self.track.active() {
                ui.horizontal(|ui| {
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(64.0, 64.0), egui::Sense::hover());
                    let col = self
                        .track
                        .artwork_rgb
                        .map(|[r, g, b]| egui::Color32::from_rgb(r, g, b))
                        .unwrap_or(egui::Color32::from_rgb(70, 70, 84));
                    ui.painter()
                        .rect_filled(r, egui::CornerRadius::same(12), col);
                    ui.painter().text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        "♪",
                        egui::FontId::proportional(26.0),
                        TEXT,
                    );
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(&self.track.title).strong().color(TEXT));
                        ui.label(egui::RichText::new(&self.track.artist).color(DIM));
                        ui.label(
                            egui::RichText::new(format!(
                                "{} · {}",
                                self.track.album, self.track.source
                            ))
                            .small()
                            .color(FAINT),
                        );
                    });
                });
            } else {
                ui.label(egui::RichText::new(t(self.settings.lang, "nothing_playing")).color(DIM));
                ui.label(
                    egui::RichText::new("Universal media-key control")
                        .small()
                        .color(FAINT),
                );
            }
            self.media_controls(ui, false);
            let ui = &mut cols[1];
            ui.label(
                egui::RichText::new(t(self.settings.lang, "calendar"))
                    .small()
                    .color(FAINT),
            );
            if self.events.is_empty() {
                ui.label(egui::RichText::new(t(self.settings.lang, "no_events")).color(DIM));
            }
            for ev in self.events.clone() {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(&ev.title).color(TEXT));
                        ui.label(
                            egui::RichText::new(format!(
                                "{} · in {} min",
                                ev.start, ev.starts_in_min
                            ))
                            .small()
                            .color(FAINT),
                        );
                    });
                    if let Some(url) = &ev.join_url {
                        if ui.button(t(self.settings.lang, "join")).clicked() {
                            platform::open(url);
                        }
                    }
                });
            }
        });
    }
    fn tab_audio(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new(t(self.settings.lang, "volume")).color(DIM));
        ui.horizontal(|ui| {
            if ui.button(if self.muted { "🔇" } else { "🔊" }).clicked() {
                platform::media(MediaCmd::Mute);
                self.muted = !self.muted;
                self.hud = Some(Hud::new(
                    HudKind::Volume,
                    if self.muted { 0.0 } else { self.volume },
                ));
            }
            let mut v = self.volume;
            if ui
                .add(egui::Slider::new(&mut v, 0.0..=1.0).show_value(false))
                .changed()
            {
                let steps = ((v - self.volume) * 20.0).round() as i32;
                for _ in 0..steps.abs() {
                    platform::media(if steps > 0 {
                        MediaCmd::VolumeUp
                    } else {
                        MediaCmd::VolumeDown
                    });
                }
                self.volume = v;
                self.muted = false;
                if self.settings.hud_enabled {
                    self.hud = Some(Hud::new(HudKind::Volume, v));
                }
            }
            ui.label(egui::RichText::new(format!("{}%", (self.volume * 100.0) as i32)).color(TEXT));
        });
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Output").small().color(FAINT));
        ui.label(
            egui::RichText::new("System default (AirPods / HDMI switching: platform API deferred)")
                .color(DIM),
        );
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Per-app volume").small().color(FAINT));
        for app in ["Spotify", "Music"] {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(app).color(TEXT));
                let mut v = 0.8f32;
                ui.add(egui::Slider::new(&mut v, 0.0..=1.0).show_value(false));
            });
        }
        ui.label(
            egui::RichText::new(
                "Per-app sliders are UI-complete; CoreAudio/WASAPI binding deferred.",
            )
            .small()
            .color(FAINT),
        );
    }
    fn tab_widgets(&mut self, ui: &mut egui::Ui) {
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            ui.label(
                egui::RichText::new(t(self.settings.lang, "weather"))
                    .small()
                    .color(FAINT),
            );
            match &self.weather {
                Some(w) => {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(crate::model::weather_glyph(w.code)).size(34.0),
                        );
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new(format!("{:.0}°C", w.temp_c))
                                    .size(24.0)
                                    .color(TEXT),
                            );
                            ui.label(
                                egui::RichText::new(format!("{} · {}", w.place, w.label()))
                                    .color(DIM),
                            );
                        });
                    });
                    ui.horizontal(|ui| {
                        for (h, temp, code) in &w.hourly {
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(h).small().color(FAINT));
                                ui.label(crate::model::weather_glyph(*code));
                                ui.label(
                                    egui::RichText::new(format!("{temp:.0}°"))
                                        .small()
                                        .color(TEXT),
                                );
                            });
                        }
                    });
                }
                None => {
                    ui.label(egui::RichText::new("Loading… (Open-Meteo)").color(DIM));
                }
            }
            let ui = &mut cols[1];
            ui.label(
                egui::RichText::new(t(self.settings.lang, "timer"))
                    .small()
                    .color(FAINT),
            );
            ui.label(
                egui::RichText::new(self.timer.mmss())
                    .size(40.0)
                    .color(if self.timer.is_break { GREEN } else { ACCENT }),
            );
            ui.add(egui::ProgressBar::new(self.timer.frac()).desired_width(220.0));
            ui.horizontal(|ui| {
                if ui.button(t(self.settings.lang, "pomodoro")).clicked() {
                    self.timer = Countdown::new("Pomodoro", 25, false);
                }
                if ui.button(t(self.settings.lang, "break")).clicked() {
                    self.timer = Countdown::new("Break", 5, true);
                }
                ui.add(
                    egui::DragValue::new(&mut self.custom_mins)
                        .range(1..=240)
                        .suffix(" min"),
                );
                if ui.button("Custom").clicked() {
                    self.timer = Countdown::new("Timer", self.custom_mins, false);
                }
            });
            ui.horizontal(|ui| {
                let lbl = if self.timer.running { "pause" } else { "start" };
                if ui.button(t(self.settings.lang, lbl)).clicked() {
                    self.timer.running = !self.timer.running;
                }
                if ui.button(t(self.settings.lang, "reset")).clicked() {
                    self.timer.remaining = self.timer.total;
                    self.timer.running = false;
                }
            });
        });
    }
    fn tab_system(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ring(
                ui,
                self.stats.cpu_pct / 100.0,
                "CPU",
                &format!("{:.0}%", self.stats.cpu_pct),
                ACCENT,
            );
            ring(
                ui,
                self.stats.ram_pct / 100.0,
                "RAM",
                &format!("{:.0}%", self.stats.ram_pct),
                egui::Color32::from_rgb(191, 90, 242),
            );
            if let Some(b) = self.stats.battery_pct {
                ring(
                    ui,
                    b / 100.0,
                    t(self.settings.lang, "battery"),
                    &format!("{b:.0}%"),
                    if self.stats.charging {
                        GREEN
                    } else {
                        egui::Color32::from_rgb(255, 204, 0)
                    },
                );
            }
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(t(self.settings.lang, "brightness")).color(DIM));
            let mut b = self.brightness;
            if ui
                .add(egui::Slider::new(&mut b, 0.0..=1.0).show_value(false))
                .changed()
            {
                self.brightness = b;
                if self.settings.hud_enabled {
                    self.hud = Some(Hud::new(HudKind::Brightness, b));
                }
            }
        });
        ui.horizontal(|ui| {
            for (key, action) in [
                ("lock", "lock"),
                ("display_off", "display_off"),
                ("dark_mode", "dark_mode"),
                ("screenshot", "screenshot"),
            ] {
                if ui.button(t(self.settings.lang, key)).clicked() {
                    platform::quick_action(action);
                }
            }
        });
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(t(self.settings.lang, "permissions"))
                .small()
                .color(FAINT),
        );
        ui.label(egui::RichText::new(
            "macOS: Accessibility (HUD/media keys), Full Disk Access (Messages/Phone/Notifications), \
             Calendar, Contacts, Location, Automation — grant in System Settings. \
             Windows: no special permission for media keys/stats.").small().color(DIM));
    }
    fn tab_notifications(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!(
                    "{} ({})",
                    t(self.settings.lang, "notifications"),
                    self.notifications.len()
                ))
                .color(TEXT),
            );
            if ui.button(t(self.settings.lang, "clear_all")).clicked() {
                self.notifications.clear();
            }
        });
        if self.notifications.is_empty() {
            ui.label(egui::RichText::new(t(self.settings.lang, "empty")).color(DIM));
            ui.label(
                egui::RichText::new(
                    "OS notification capture needs platform DB access (deferred); \
                calendar/timer alerts land here.",
                )
                .small()
                .color(FAINT),
            );
        }
        // Grouped by app, newest first.
        let mut apps: Vec<String> = Vec::new();
        for n in &self.notifications {
            if !apps.contains(&n.app) {
                apps.push(n.app.clone());
            }
        }
        let mut remove: Option<u64> = None;
        let mut mute: Option<String> = None;
        for app in apps {
            ui.label(egui::RichText::new(&app).small().color(FAINT));
            for n in self.notifications.iter().filter(|n| n.app == app) {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(&n.title).color(TEXT));
                        ui.label(
                            egui::RichText::new(format!("{} · {}", n.body, n.at))
                                .small()
                                .color(DIM),
                        );
                    });
                    if ui.button(t(self.settings.lang, "copy")).clicked() {
                        ui.ctx().copy_text(format!("{} — {}", n.title, n.body));
                    }
                    if ui.button(t(self.settings.lang, "mute_app")).clicked() {
                        mute = Some(app.clone());
                    }
                    if ui.button("✕").clicked() {
                        remove = Some(n.id);
                    }
                });
            }
        }
        if let Some(id) = remove {
            self.notifications.retain(|n| n.id != id);
        }
        if let Some(a) = mute {
            self.settings.muted_apps.push(a);
            self.settings.save();
        }
    }
    fn tab_messages(&mut self, ui: &mut egui::Ui) {
        if self.messages.is_empty() {
            ui.label(egui::RichText::new(t(self.settings.lang, "empty")).color(DIM));
            ui.label(
                egui::RichText::new(
                    "SMS/iMessage reading needs Full Disk Access on macOS (deferred); \
                quick-reply UI below is wired to a local outbox.",
                )
                .small()
                .color(FAINT),
            );
        }
        for m in &self.messages {
            ui.horizontal(|ui| {
                if m.unread {
                    ui.label(egui::RichText::new("●").color(ACCENT));
                }
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(&m.from).color(TEXT));
                    ui.label(
                        egui::RichText::new(format!("{} · {}", m.preview, m.at))
                            .small()
                            .color(DIM),
                    );
                });
            });
        }
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.reply_text);
            if ui.button("Reply").clicked() && !self.reply_text.is_empty() {
                self.messages.insert(
                    0,
                    Message {
                        from: "Me".into(),
                        preview: std::mem::take(&mut self.reply_text),
                        at: chrono::Local::now().format("%H:%M").to_string(),
                        unread: false,
                    },
                );
            }
        });
    }
    fn tab_phone(&mut self, ui: &mut egui::Ui) {
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            if self.calls.is_empty() {
                ui.label(egui::RichText::new(t(self.settings.lang, "empty")).color(DIM));
                ui.label(
                    egui::RichText::new(
                        "iPhone call history needs Full Disk Access (deferred); \
                    missed-call alerts surface as notifications.",
                    )
                    .small()
                    .color(FAINT),
                );
            }
            for c in &self.calls {
                ui.label(
                    egui::RichText::new(format!(
                        "{} {} · {}",
                        if c.missed { "↙" } else { "↗" },
                        c.name,
                        c.at
                    ))
                    .color(if c.missed {
                        egui::Color32::from_rgb(255, 100, 100)
                    } else {
                        TEXT
                    }),
                );
            }
            let ui = &mut cols[1];
            ui.label(
                egui::RichText::new(if self.keypad.is_empty() {
                    "—".into()
                } else {
                    self.keypad.clone()
                })
                .size(20.0)
                .color(TEXT),
            );
            for row in [
                ["1", "2", "3"],
                ["4", "5", "6"],
                ["7", "8", "9"],
                ["*", "0", "#"],
            ] {
                ui.horizontal(|ui| {
                    for d in row {
                        if ui.button(d).clicked() {
                            self.keypad.push_str(d);
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui.button("⌫").clicked() {
                    self.keypad.pop();
                }
                if ui.button("Call").clicked() && !self.keypad.is_empty() {
                    platform::open(&format!("tel:{}", self.keypad));
                }
            });
        });
    }
    fn tab_shelf(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new(t(self.settings.lang, "drop_files")).color(DIM));
        let mut remove: Option<usize> = None;
        for (i, path) in self.settings.shelf.clone().iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label("▤");
                let name = std::path::Path::new(path)
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.clone());
                if ui.button(&name).clicked() {
                    platform::open(path);
                }
                if ui.button("AirDrop / Share").clicked() {
                    #[cfg(target_os = "macos")]
                    platform::open(path);
                    #[cfg(not(target_os = "macos"))]
                    ui.ctx().copy_text(path.clone());
                }
                if ui.button("✕").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            self.settings.shelf.remove(i);
            self.settings.save();
        }
        if self.settings.shelf.is_empty() {
            ui.label(
                egui::RichText::new("Drag files onto the notch; they persist here.")
                    .small()
                    .color(FAINT),
            );
        }
    }
}

impl eframe::App for YanaApp {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx_owned = root_ui.ctx().clone();
        let ctx = &ctx_owned;
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32().min(0.1);
        self.last_tick = now;
        self.drain();
        self.poll_background();
        if self.timer.tick(Duration::from_secs_f32(dt)) {
            self.push_notification("Timer", &self.timer.label.clone(), "Finished");
            self.state = NotchState::Peek;
        }
        if self.track.playing && self.track.duration_s > 0.0 {
            self.track.position_s = (self.track.position_s + dt as f64).min(self.track.duration_s);
        }
        if let Some(h) = &self.hud {
            if Instant::now() > h.until {
                self.hud = None;
            }
        }
        if let Some(tray) = &self.tray {
            match tray.poll() {
                Some(crate::tray::TrayAction::Open) => self.state = NotchState::Open,
                Some(crate::tray::TrayAction::Settings) => {
                    self.state = NotchState::Open;
                    self.show_settings = true;
                }
                Some(crate::tray::TrayAction::Quit) => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close)
                }
                None => {}
            }
        }
        // Position once, top-center of the primary monitor.
        if !self.positioned {
            if let Some(m) = ctx.input(|i| i.viewport().monitor_size) {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
                    (m.x - W) / 2.0,
                    0.0,
                )));
            }
            self.positioned = true;
        }
        // Dropped files -> shelf (opens the notch, like the original).
        let dropped: Vec<String> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_string_lossy().to_string())
                .collect()
        });
        if !dropped.is_empty() {
            for d in dropped {
                if !self.settings.shelf.contains(&d) {
                    self.settings.shelf.push(d);
                }
            }
            self.settings.save();
            self.tab = Tab::Shelf;
            self.state = NotchState::Open;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.state = NotchState::Closed;
        }

        let screen = ctx.content_rect();
        let open = self.spring.x.clamp(0.0, 1.08);
        let closed_w = self.settings.notch_width
            + if self.live_activity() && self.settings.always_show_live {
                92.0
            } else {
                0.0
            };
        let width = closed_w + (700.0 - closed_w) * open.min(1.0);
        let height = 34.0 + (430.0 - 34.0) * open.min(1.0);
        let rect = egui::Rect::from_center_size(
            egui::pos2(screen.center().x, height / 2.0),
            egui::vec2(width, height),
        );

        // Hover intent on the pill / open panel.
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let over = pointer
            .map(|p| rect.expand(6.0).contains(p))
            .unwrap_or(false);
        if over {
            self.away_since = None;
            if self.state != NotchState::Open && self.settings.hover_open {
                let since = *self.hover_since.get_or_insert(now);
                if now.duration_since(since) >= Duration::from_millis(self.settings.hover_dwell_ms)
                {
                    self.state = NotchState::Open;
                }
            }
        } else {
            self.hover_since = None;
            if self.state == NotchState::Open && !self.pinned && !self.show_settings {
                let since = *self.away_since.get_or_insert(now);
                if now.duration_since(since) >= Duration::from_millis(self.settings.close_grace_ms)
                {
                    self.state = if self.live_activity() {
                        NotchState::Peek
                    } else {
                        NotchState::Closed
                    };
                    self.away_since = None;
                }
            }
        }
        if self.state == NotchState::Peek && !self.live_activity() {
            self.state = NotchState::Closed;
        }
        if self.state == NotchState::Closed
            && self.live_activity()
            && self.settings.always_show_live
        {
            self.state = NotchState::Peek;
        }
        self.spring.step(self.target_open(), dt);

        // Click-through when fully closed so the desktop stays usable
        // (Windows; macOS keeps hover so the virtual notch still opens).
        #[cfg(windows)]
        {
            let want = self.state == NotchState::Closed && !over;
            if want != self.passthrough {
                self.passthrough = want;
                ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(want));
            }
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show(root_ui, |ui| {
                // Ambient glow from artwork colour.
                if self.settings.ambient_glow && self.track.active() {
                    if let Some([r, g, b]) = self.track.artwork_rgb {
                        for i in 0..3 {
                            ui.painter().rect_filled(
                                rect.expand(6.0 + i as f32 * 7.0),
                                egui::CornerRadius::same(28),
                                egui::Color32::from_rgba_unmultiplied(r, g, b, 26 - i * 7),
                            );
                        }
                    }
                }
                let alpha = if self.settings.frosted_glass {
                    232
                } else {
                    255
                };
                ui.painter().rect_filled(
                    rect.translate(egui::vec2(0.0, 6.0)).expand(2.0),
                    egui::CornerRadius::same(26),
                    egui::Color32::from_black_alpha(70),
                );
                ui.painter().rect_filled(
                    rect,
                    egui::CornerRadius::same(24),
                    egui::Color32::from_rgba_unmultiplied(12, 12, 16, alpha),
                );
                ui.painter().rect_stroke(
                    rect,
                    egui::CornerRadius::same(24),
                    egui::Stroke::new(
                        1.0,
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 22),
                    ),
                    egui::StrokeKind::Inside,
                );

                let resp = ui.interact(rect, ui.id().with("notch"), egui::Sense::click_and_drag());
                if resp.clicked() && self.state != NotchState::Open {
                    self.state = NotchState::Open;
                }
                // Gestures: swipe down opens, up closes, sideways switches
                // tab (open) or track (closed, music playing).
                if resp.drag_started() {
                    self.drag_start = pointer;
                }
                if resp.drag_stopped() {
                    if let (Some(a), Some(b)) = (self.drag_start, pointer) {
                        let d = b - a;
                        if d.y > 36.0 {
                            self.state = NotchState::Open;
                        } else if d.y < -36.0 {
                            self.state = NotchState::Closed;
                        } else if d.x.abs() > 48.0 {
                            if self.state == NotchState::Open {
                                self.tab = self.tab.next(if d.x < 0.0 { 1 } else { -1 });
                            } else if self.track.active() {
                                platform::media(if d.x < 0.0 {
                                    MediaCmd::Next
                                } else {
                                    MediaCmd::Prev
                                });
                            }
                        }
                    }
                    self.drag_start = None;
                }

                if open < 0.55 {
                    self.closed_pill(
                        ui,
                        egui::Rect::from_center_size(
                            egui::pos2(rect.center().x, 17.0),
                            egui::vec2(rect.width(), 34.0),
                        ),
                    );
                    if self.state == NotchState::Peek && self.hud.is_some() {
                        let hud_rect = egui::Rect::from_min_size(
                            egui::pos2(rect.left() + 18.0, 40.0),
                            egui::vec2(rect.width() - 36.0, 30.0),
                        );
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(hud_rect));
                        self.hud_view(&mut child);
                    }
                } else {
                    let inner = rect.shrink2(egui::vec2(18.0, 12.0));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                    child.set_opacity(((open - 0.55) / 0.45).clamp(0.0, 1.0));
                    self.open_view(&mut child);
                }
            });

        if self.show_settings {
            self.settings_window(ctx);
        }

        if !self.spring.settled(self.target_open()) || self.timer.running || self.track.playing {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }
}

impl YanaApp {
    fn open_view(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for tab in Tab::ALL {
                let label = format!("{} {}", tab.glyph(), t(self.settings.lang, tab.key()));
                if pill_button(ui, &label, self.tab == tab).clicked() {
                    self.tab = tab;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("⚙").clicked() {
                    self.show_settings = !self.show_settings;
                }
                if ui.button(if self.pinned { "📌" } else { "Pin" }).clicked() {
                    self.pinned = !self.pinned;
                }
                ui.label(
                    egui::RichText::new(chrono::Local::now().format("%a %H:%M").to_string())
                        .color(DIM),
                );
            });
        });
        ui.separator();
        if self.hud.is_some() {
            self.hud_view(ui);
            ui.add_space(4.0);
        }
        egui::ScrollArea::vertical()
            .max_height(330.0)
            .show(ui, |ui| match self.tab {
                Tab::Home => self.tab_home(ui),
                Tab::Audio => self.tab_audio(ui),
                Tab::Widgets => self.tab_widgets(ui),
                Tab::System => self.tab_system(ui),
                Tab::Notifications => self.tab_notifications(ui),
                Tab::Messages => self.tab_messages(ui),
                Tab::Phone => self.tab_phone(ui),
                Tab::Shelf => self.tab_shelf(ui),
            });
    }
    fn settings_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut changed = false;
        egui::Window::new(t(self.settings.lang, "settings"))
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Language");
                    for (lang, name) in [
                        (Lang::En, "English"),
                        (Lang::It, "Italiano"),
                        (Lang::De, "Deutsch"),
                        (Lang::Fr, "Français"),
                    ] {
                        if ui
                            .selectable_label(self.settings.lang == lang, name)
                            .clicked()
                        {
                            self.settings.lang = lang;
                            changed = true;
                        }
                    }
                });
                changed |= ui
                    .checkbox(&mut self.settings.hover_open, "Hover to open (off = click)")
                    .changed();
                changed |= ui
                    .checkbox(&mut self.settings.frosted_glass, "Frosted glass")
                    .changed();
                changed |= ui
                    .checkbox(&mut self.settings.ambient_glow, "Ambient glow from artwork")
                    .changed();
                changed |= ui
                    .checkbox(&mut self.settings.tinted_controls, "Tinted controls")
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut self.settings.always_show_live,
                        "Always show live activity while playing",
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut self.settings.hud_enabled,
                        "Notch HUD (volume/brightness/battery)",
                    )
                    .changed();
                ui.horizontal(|ui| {
                    ui.label("Notch width");
                    changed |= ui
                        .add(egui::Slider::new(
                            &mut self.settings.notch_width,
                            120.0..=320.0,
                        ))
                        .changed();
                });
                ui.horizontal(|ui| {
                    ui.label("Weather place");
                    changed |= ui
                        .text_edit_singleline(&mut self.settings.weather_place)
                        .changed();
                    ui.label("lat");
                    changed |= ui
                        .add(egui::DragValue::new(&mut self.settings.latitude).speed(0.01))
                        .changed();
                    ui.label("lon");
                    changed |= ui
                        .add(egui::DragValue::new(&mut self.settings.longitude).speed(0.01))
                        .changed();
                    if ui.button("Refresh").clicked() {
                        self.refresh_weather();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Calendar .ics path");
                    changed |= ui
                        .text_edit_singleline(&mut self.settings.calendar_ics_path)
                        .changed();
                    if ui.button("Load").clicked() {
                        self.refresh_calendar();
                    }
                });
                if ui
                    .checkbox(&mut self.settings.launch_at_login, "Launch at login")
                    .changed()
                {
                    platform::set_launch_at_login(self.settings.launch_at_login);
                    changed = true;
                }
                if ui.button("Send test notification").clicked() {
                    self.push_notification("YANA Rust", "Test", "Notifications land in the notch");
                }
                ui.label(
                    egui::RichText::new("Live preview: the notch behind this window.")
                        .small()
                        .color(FAINT),
                );
            });
        if changed {
            self.settings.save();
        }
        if !open {
            self.show_settings = false;
        }
    }
}
