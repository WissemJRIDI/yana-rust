# Architecture

~1,300 lines of Rust (egui/eframe 0.36). One fixed-size transparent
always-on-top overlay window; only the inner notch rect animates.

| File | Role |
| --- | --- |
| `src/main.rs` | Entry: overlay window setup |
| `src/app.rs` | Notch state machine (closed/peek/open), spring animation, hover intent, gestures, tab views, settings window |
| `src/model.rs` | Domain types, countdown, spring, weather codes (+ tests) |
| `src/platform.rs` | Media keys, now-playing, system stats, weather, ICS calendar, quick actions, launch-at-login (+ tests) |
| `src/settings.rs` | JSON settings (`%APPDATA%` / `~/.config`) |
| `src/i18n.rs` | EN/IT/DE/FR string table |
| `src/tray.rs` | Tray / menu-bar item (programmatic capsule icon) |

Design rules: the overlay never resizes (no flicker), geometry in logical
points (DPI-correct), hover dwell/grace intent, shell-outs on background
threads feeding the UI over a channel.

Deferred platform work: Windows SMTC now-playing metadata, OS
notification/iMessage/call-history capture, per-app audio binding. The UI
for each is complete; the bindings need platform database/API access.
