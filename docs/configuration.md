# Configuration

Settings live in `settings.json` under `%APPDATA%\yana-rust\` (Windows) or
`~/.config/yana-rust/` (macOS/Linux), edited via the in-app Settings window.

| Key | Default | Meaning |
| --- | --- | --- |
| `lang` | `En` | UI language: `En` / `It` / `De` / `Fr` |
| `hover_open` | `true` | Hover to open (`false` = click) |
| `hover_dwell_ms` | `130` | Hover intent delay |
| `close_grace_ms` | `380` | Grace before closing |
| `frosted_glass` | `true` | Frosted-glass background |
| `ambient_glow` | `true` | Glow from artwork colour |
| `tinted_controls` | `true` | Tinted controls |
| `always_show_live` | `true` | Keep live activity visible |
| `hud_enabled` | `true` | Volume/brightness/battery HUDs |
| `notch_width` | `190` | Virtual notch width (logical points) |
| `latitude` / `longitude` | Berlin | Weather location, rounded to ~1 km before requests |
| `weather_place` | `Berlin` | Weather place label |
| `calendar_ics_path` | empty | Local `.ics` file (read-only) |
| `launch_at_login` | `false` | Start at login (Windows) |
| `muted_apps` | `[]` | Notification pop-up mute list |
| `shelf` | `[]` | Persisted shelf file paths |
