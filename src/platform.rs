//! Platform services. Every call is best-effort and non-blocking where it
//! shells out; failures degrade to empty state, never a crash.
//! macOS paths use AppleScript (Spotify/Music/volume) like the original
//! concept; Windows uses media/volume virtual keys + Win32 stats.
use crate::model::{CalEvent, SysStats, Track, Weather};
use std::process::{Command, Stdio};

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        None
    }
}
fn spawn(cmd: &str, args: &[&str]) {
    let _ = Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MediaCmd {
    PlayPause,
    Next,
    Prev,
    VolumeUp,
    VolumeDown,
    Mute,
}

#[cfg(windows)]
fn send_vk(vk: u16) {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    unsafe {
        let mut inp = [INPUT::default(); 2];
        for (i, flags) in [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP].iter().enumerate() {
            inp[i].r#type = INPUT_KEYBOARD;
            inp[i].Anonymous.ki.wVk = VIRTUAL_KEY(vk);
            inp[i].Anonymous.ki.dwFlags = *flags;
        }
        let _ = SendInput(&inp, std::mem::size_of::<INPUT>() as i32);
    }
}
pub fn media(cmd: MediaCmd) {
    #[cfg(windows)]
    {
        let vk = match cmd {
            MediaCmd::PlayPause => 0xB3,
            MediaCmd::Next => 0xB0,
            MediaCmd::Prev => 0xB1,
            MediaCmd::VolumeUp => 0xAF,
            MediaCmd::VolumeDown => 0xAE,
            MediaCmd::Mute => 0xAD,
        };
        send_vk(vk);
    }
    #[cfg(target_os = "macos")]
    {
        // Prefer Spotify/Music AppleScript; fall back to media-key codes.
        let script = match cmd {
            MediaCmd::PlayPause => "tell application \"Spotify\" to playpause",
            MediaCmd::Next => "tell application \"Spotify\" to next track",
            MediaCmd::Prev => "tell application \"Spotify\" to previous track",
            MediaCmd::VolumeUp => {
                "set volume output volume ((output volume of (get volume settings)) + 6)"
            }
            MediaCmd::VolumeDown => {
                "set volume output volume ((output volume of (get volume settings)) - 6)"
            }
            MediaCmd::Mute => {
                "set volume output muted (not (output muted of (get volume settings)))"
            }
        };
        spawn("osascript", &["-e", script]);
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = cmd;
    }
}

/// Now-playing metadata. macOS: Spotify then Music via AppleScript.
/// Windows/Linux: no public metadata API without SMTC plumbing — returns
/// an empty track and the UI shows universal media-key control instead.
pub fn now_playing() -> Track {
    #[cfg(target_os = "macos")]
    {
        for app in ["Spotify", "Music"] {
            let script = format!(
                "if application \"{app}\" is running then tell application \"{app}\" to \
                 if player state is playing or player state is paused then \
                 return (name of current track) & \"|\" & (artist of current track) & \"|\" & \
                 (album of current track) & \"|\" & (player state as text) & \"|\" & \
                 (player position as text) & \"|\" & (duration of current track as text)"
            );
            if let Some(s) = run("osascript", &["-e", &script]) {
                let p: Vec<&str> = s.split('|').collect();
                if p.len() >= 6 && !p[0].is_empty() {
                    return Track {
                        title: p[0].into(),
                        artist: p[1].into(),
                        album: p[2].into(),
                        playing: p[3].contains("playing"),
                        position_s: p[4].parse().unwrap_or(0.0),
                        duration_s: p[5].parse::<f64>().unwrap_or(0.0)
                            / if app == "Spotify" { 1000.0 } else { 1.0 },
                        shuffle: false,
                        source: app.into(),
                        artwork_rgb: None,
                    };
                }
            }
        }
    }
    Track::default()
}
pub fn seek(_fraction: f64) {
    #[cfg(target_os = "macos")]
    spawn("osascript", &["-e", &format!(
        "tell application \"Spotify\" to set player position to (duration of current track / 1000) * {_fraction}")]);
}
pub fn toggle_shuffle() {
    #[cfg(target_os = "macos")]
    spawn(
        "osascript",
        &[
            "-e",
            "tell application \"Spotify\" to set shuffling to not shuffling",
        ],
    );
}

pub fn sys_stats() -> SysStats {
    let mut s = SysStats::default();
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Power::*;
        use windows::Win32::System::SystemInformation::*;
        let mut mem = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut mem).is_ok() {
            s.ram_pct = mem.dwMemoryLoad as f32;
        }
        let mut pwr = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut pwr).is_ok() && pwr.BatteryLifePercent != 255 {
            s.battery_pct = Some(pwr.BatteryLifePercent as f32);
            s.charging = pwr.ACLineStatus == 1;
        }
        s.cpu_pct = cpu_pct_windows();
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(out) = run("pmset", &["-g", "batt"]) {
            if let Some(p) = out
                .split('%')
                .next()
                .and_then(|x| x.rsplit(|c: char| !c.is_ascii_digit()).next())
                .and_then(|x| x.parse::<f32>().ok())
            {
                s.battery_pct = Some(p);
            }
            s.charging = out.contains("AC Power") || out.contains("charging");
        }
        if let Some(out) = run("top", &["-l", "1", "-n", "0"]) {
            for line in out.lines() {
                if line.contains("CPU usage") {
                    if let Some(idle) = line
                        .split(',')
                        .nth(2)
                        .and_then(|x| x.trim().trim_end_matches("% idle").parse::<f32>().ok())
                    {
                        s.cpu_pct = (100.0 - idle).clamp(0.0, 100.0);
                    }
                }
            }
        }
        s.ram_pct = 0.0; // vm_stat parsing deferred; ring shows CPU/battery on macOS
    }
    s
}
#[cfg(windows)]
fn cpu_pct_windows() -> f32 {
    use std::sync::Mutex;
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::GetSystemTimes;
    static PREV: Mutex<Option<(u64, u64)>> = Mutex::new(None);
    let ft = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
    unsafe {
        let (mut idle, mut kern, mut user) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        if GetSystemTimes(Some(&mut idle), Some(&mut kern), Some(&mut user)).is_err() {
            return 0.0;
        }
        let (i, tot) = (ft(idle), ft(kern) + ft(user));
        let mut prev = PREV.lock().unwrap();
        let pct = match *prev {
            Some((pi, pt)) if tot > pt => 100.0 * (1.0 - (i - pi) as f32 / (tot - pt) as f32),
            _ => 0.0,
        };
        *prev = Some((i, tot));
        pct.clamp(0.0, 100.0)
    }
}

/// Weather from Open-Meteo (no key). Coordinates rounded to 2 decimals
/// (~1 km) before the request. Uses system curl — present on macOS/Win10+.
pub fn weather(lat: f64, lon: f64, place: &str) -> Option<Weather> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.2}&longitude={:.2}\
        &current=temperature_2m,weather_code&hourly=temperature_2m,weather_code&forecast_hours=8",
        lat, lon
    );
    let body = run("curl", &["-s", "--max-time", "8", &url])?;
    parse_weather(&body, place)
}
pub fn parse_weather(body: &str, place: &str) -> Option<Weather> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let cur = v.get("current")?;
    let mut w = Weather {
        place: place.into(),
        temp_c: cur.get("temperature_2m")?.as_f64()?,
        code: cur.get("weather_code")?.as_i64()?,
        hourly: Vec::new(),
    };
    if let (Some(times), Some(temps), Some(codes)) = (
        v.pointer("/hourly/time").and_then(|x| x.as_array()),
        v.pointer("/hourly/temperature_2m")
            .and_then(|x| x.as_array()),
        v.pointer("/hourly/weather_code").and_then(|x| x.as_array()),
    ) {
        for i in 0..times.len().min(8) {
            let t = times[i].as_str().unwrap_or("");
            w.hourly.push((
                t.get(11..16).unwrap_or(t).to_string(),
                temps[i].as_f64().unwrap_or(0.0),
                codes[i].as_i64().unwrap_or(0),
            ));
        }
    }
    Some(w)
}

/// Minimal read-only ICS parser: upcoming events + meeting join links.
pub fn calendar_ics(path: &str) -> Vec<CalEvent> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    parse_ics(&text)
}
pub fn parse_ics(text: &str) -> Vec<CalEvent> {
    let now = chrono::Local::now();
    let mut events = Vec::new();
    let (mut title, mut start, mut url) =
        (String::new(), None::<chrono::DateTime<chrono::Local>>, None);
    for raw in text.lines() {
        let line = raw.trim();
        if line == "BEGIN:VEVENT" {
            title.clear();
            start = None;
            url = None;
        } else if let Some(v) = line.strip_prefix("SUMMARY:") {
            title = v.to_string();
        } else if line.starts_with("DTSTART") {
            if let Some(v) = line.split(':').nth(1) {
                start = chrono::NaiveDateTime::parse_from_str(v.trim(), "%Y%m%dT%H%M%S")
                    .ok()
                    .and_then(|n| n.and_local_timezone(chrono::Local).single());
            }
        } else if line.contains("zoom.us")
            || line.contains("meet.google")
            || line.contains("teams.microsoft")
            || line.contains("webex.com")
        {
            if let Some(i) = line.find("http") {
                url = Some(line[i..].trim().to_string());
            }
        } else if line == "END:VEVENT" {
            if let Some(s) = start {
                let mins = (s - now).num_minutes();
                if mins > -60 {
                    events.push(CalEvent {
                        title: title.clone(),
                        start: s.format("%a %H:%M").to_string(),
                        join_url: url.clone(),
                        starts_in_min: mins,
                    });
                }
            }
        }
    }
    events.sort_by_key(|e| e.starts_in_min);
    events.truncate(6);
    events
}

pub fn open(target: &str) {
    #[cfg(windows)]
    spawn("cmd", &["/C", "start", "", target]);
    #[cfg(target_os = "macos")]
    spawn("open", &[target]);
    #[cfg(not(any(windows, target_os = "macos")))]
    spawn("xdg-open", &[target]);
}
pub fn quick_action(action: &str) {
    match action {
        "lock" => {
            #[cfg(windows)]
            spawn("rundll32.exe", &["user32.dll,LockWorkStation"]);
            #[cfg(target_os = "macos")] spawn("osascript", &["-e",
                "tell application \"System Events\" to keystroke \"q\" using {control down, command down}"]);
        }
        "display_off" => {
            #[cfg(target_os = "macos")]
            spawn("pmset", &["displaysleepnow"]);
            #[cfg(windows)] spawn("powershell", &["-NoProfile", "-Command",
                "(Add-Type '[DllImport(\"user32.dll\")]public static extern int SendMessage(int h,int m,int w,int l);' -Name W -PassThru)::SendMessage(-1,0x0112,0xF170,2)"]);
        }
        "dark_mode" => {
            #[cfg(target_os = "macos")] spawn("osascript", &["-e",
                "tell application \"System Events\" to tell appearance preferences to set dark mode to not dark mode"]);
        }
        "screenshot" => {
            #[cfg(target_os = "macos")]
            spawn("screencapture", &["-i", "-c"]);
            #[cfg(windows)]
            spawn("cmd", &["/C", "start", "", "ms-screenclip:"]);
        }
        _ => {}
    }
}
/// Launch-at-login: HKCU Run key (Windows) / LaunchAgent note (macOS deferred).
pub fn set_launch_at_login(on: bool) {
    #[cfg(windows)]
    {
        if let Ok(exe) = std::env::current_exe() {
            let val = format!("\"{}\"", exe.display());
            if on {
                spawn(
                    "reg",
                    &[
                        "add",
                        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                        "/v",
                        "YanaRust",
                        "/t",
                        "REG_SZ",
                        "/d",
                        &val,
                        "/f",
                    ],
                );
            } else {
                spawn(
                    "reg",
                    &[
                        "delete",
                        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                        "/v",
                        "YanaRust",
                        "/f",
                    ],
                );
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = on;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weather_parse() {
        let body = r#"{"current":{"temperature_2m":7.5,"weather_code":3},
            "hourly":{"time":["2026-12-25T18:00"],"temperature_2m":[7.0],"weather_code":[61]}}"#;
        let w = parse_weather(body, "X").unwrap();
        assert_eq!(w.temp_c, 7.5);
        assert_eq!(w.hourly[0].0, "18:00");
    }
    #[test]
    fn ics_parse_join_link() {
        let future = (chrono::Local::now() + chrono::Duration::hours(2)).format("%Y%m%dT%H%M%S");
        let ics = format!("BEGIN:VEVENT\nSUMMARY:Standup\nDTSTART:{future}\nDESCRIPTION:https://zoom.us/j/123\nEND:VEVENT");
        let ev = parse_ics(&ics);
        assert_eq!(ev.len(), 1);
        assert!(ev[0].join_url.as_ref().unwrap().contains("zoom.us"));
    }
}
