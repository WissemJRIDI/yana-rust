# YANA Rust

A free, open-source Dynamic Island for your desktop's top edge — live activities, media, HUDs, calendar, weather, timers and a file shelf in one spring-animated notch.

[![CI](https://github.com/WissemJRIDI/yana-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/WissemJRIDI/yana-rust/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS-lightgrey.svg)](#quick-start)

[Demo](#demo) · [Docs](docs/architecture.md) · [Configuration](docs/configuration.md) · [Changelog](CHANGELOG.md) · [Report a bug](https://github.com/WissemJRIDI/yana-rust/issues/new/choose)

![YANA Rust notch expanding to Now Playing](docs/assets/demo.gif)

*The GIF above is a generated illustration with seeded dummy data — not a screen capture. A real capture is coming; see below.*

## Real capture coming / how to record

The island is a Windows/macOS overlay, so the demo must be recorded on a real desktop running the actual build — no mock-up will be passed off as footage. To record it yourself on Windows (30–45 s):

1. Build: `cargo build --target x86_64-pc-windows-gnu --release` (or MSVC on Windows).
2. Install ffmpeg if needed: `winget install --id Gyan.FFmpeg -e`.
3. Run the bundled recorder from the Titan record kit: `powershell -ExecutionPolicy Bypass -File .\RECORD.ps1 -App yana` — it launches `yana-rust.exe`, records the desktop via ffmpeg `gdigrab`, and prompts the interaction steps (hover the island, start a Pomodoro, trigger the volume HUD).
4. It outputs `captures\yana-real-<timestamp>.mp4` + `.gif` (palette two-pass). Drop them in `docs/assets/` as `demo-real.*` via PR and this section gets replaced by the real footage.

> [!NOTE]
> Clean-room Rust reimplementation **inspired by** [veaceslavmafteiaevoluta/yana](https://github.com/veaceslavmafteiaevoluta/yana) (macOS, Swift/SwiftUI, MIT) — full credit to the upstream project for the concept. No code, assets or text were copied; feature/UX concepts were reimplemented from scratch. Unlike the original, this runs on **Windows and macOS** (virtual notch on any display); Linux is best-effort.

## Highlights

- **Live activity** — artwork disc + equalizer or timer countdown flanking the notch
- **Media** — macOS Spotify/Apple Music via AppleScript (seek, shuffle, transport); media keys for any app on Windows/macOS
- **HUDs** — volume, brightness, charging and low-battery (20 % / 10 %) in the notch
- **Calendar & weather** — local `.ics` events with 10-minute reminders and one-click Join; Open-Meteo weather, no API key, coordinates rounded to ~1 km
- **Timer & shelf** — Pomodoro/break/custom timers; drop files on the notch, persisted shelf
- **System** — CPU/RAM/battery rings, brightness, lock, display off, dark mode, screenshot
- **Gestures & glass** — swipe to open/close/switch, frosted glass, ambient glow from artwork colour, EN/IT/DE/FR

## Quick start

```sh
git clone https://github.com/WissemJRIDI/yana-rust.git
cd yana-rust
cargo run --release
```

Rust stable only; no installer yet. macOS asks for Automation permission on first media control. Weather uses the system `curl` against Open-Meteo; nothing else leaves the machine. No analytics, no telemetry.

**Usage:** hover (or click, configurable) / swipe down / drag a file onto the notch to open; move away, Esc or swipe up to close; pin keeps it open. Tabs via top-bar pills or sideways swipe; sideways swipe with music playing and notch closed skips tracks. Settings via tray/menu-bar icon.

## Features

| Module | What it does | Status |
| --- | --- | --- |
| Live activity | Artwork disc + equalizer, or timer countdown | Supported |
| Now Playing | Spotify / Apple Music on macOS: title, artist, seek, shuffle, transport | macOS |
| Universal control | Media keys for any app (browser, VLC, Podcasts) | Windows/macOS |
| Audio | Volume, mute, HUD; output switching + per-app volume UI | Partial — binding deferred |
| HUD | Volume / brightness / charging / low-battery | Supported |
| Notifications | Grouped by app: dismiss, clear all, copy, per-app mute | Partial — OS capture deferred |
| Messages | Conversation list + quick reply (local outbox) | Partial — iMessage DB deferred |
| Phone | Recent/missed calls, keypad, `tel:` calling | Partial — call-history DB deferred |
| Calendar | Local `.ics`, reminders, Join links (Zoom/Meet/Teams/Webex) | Supported |
| Weather | Current + hourly (Open-Meteo, no key) | Supported |
| Timer | Pomodoro, break and custom timers | Supported |
| Shelf | Drop files, persisted, click to open, share/copy path | Supported |
| System | CPU/RAM/battery rings + quick actions | Supported |
| Languages | English, Italiano, Deutsch, Français | Supported |
| Tray / menu bar | Open, Settings, Quit; launch at login (Windows) | Supported |

## How it works

```mermaid
flowchart LR
  Tray --> App[Notch state machine]
  Hover[Hover / gestures] --> App
  App --> Views[Tab views]
  App --> Platform[Platform layer]
  Platform --> Media[Media keys / AppleScript]
  Platform --> Stats[System stats]
  Platform --> Weather[Open-Meteo via curl]
  Platform --> ICS[Local .ics calendar]
  Settings[settings.json] --> App
```

The overlay window never resizes — only the inner rect spring-animates, so there is no flicker; geometry is in logical points (DPI-correct), hover uses dwell/grace intent, and every shell-out runs on a background thread. Details: [docs/architecture.md](docs/architecture.md).

## Limitations

- No API draws *inside* a hardware notch; this is a shaped window at the top edge (virtual notch on notch-less displays, like the original).
- **Windows now-playing metadata needs SMTC plumbing (deferred)** — media-key control works, title/artist/artwork do not yet.
- **OS notification / iMessage / call-history capture is deferred** (needs platform database access and permissions); the UI, grouping and actions are complete.
- Per-app audio binding is deferred; volume/mute/HUD work.
- The equalizer is an animation; it does not analyze audio.
- No installer or auto-update yet — build from source.

## Contributing

Issues and PRs welcome — see [CONTRIBUTING.md](CONTRIBUTING.md). Please include OS, display/DPI setup and steps to reproduce for overlay bugs.

## License

MIT — see [LICENSE](LICENSE). The upstream YANA is also MIT; this is an independent clean-room implementation, not affiliated with it.
