//! Menu-bar / system-tray item: Open, Settings, Quit.
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub enum TrayAction {
    Open,
    Settings,
    Quit,
}
pub struct Tray {
    _icon: TrayIcon,
    open: tray_icon::menu::MenuId,
    settings: tray_icon::menu::MenuId,
    quit: tray_icon::menu::MenuId,
}
impl Tray {
    pub fn new() -> Option<Self> {
        // 16x16 capsule glyph drawn programmatically (no assets).
        let mut rgba = vec![0u8; 16 * 16 * 4];
        for y in 0..16 {
            for x in 0..16 {
                let inside = (3..13).contains(&x) && (6..10).contains(&y);
                if inside {
                    let i = (y * 16 + x) * 4;
                    rgba[i..i + 4].copy_from_slice(&[240, 240, 245, 255]);
                }
            }
        }
        let menu = Menu::new();
        let (o, s, q) = (
            MenuItem::new("Open", true, None),
            MenuItem::new("Settings…", true, None),
            MenuItem::new("Quit", true, None),
        );
        let (oid, sid, qid) = (o.id().clone(), s.id().clone(), q.id().clone());
        menu.append_items(&[&o, &s, &q]).ok()?;
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("YANA Rust")
            .with_icon(Icon::from_rgba(rgba, 16, 16).ok()?)
            .build()
            .ok()?;
        Some(Self {
            _icon: icon,
            open: oid,
            settings: sid,
            quit: qid,
        })
    }
    pub fn poll(&self) -> Option<TrayAction> {
        let ev = MenuEvent::receiver().try_recv().ok()?;
        if ev.id == self.open {
            Some(TrayAction::Open)
        } else if ev.id == self.settings {
            Some(TrayAction::Settings)
        } else if ev.id == self.quit {
            Some(TrayAction::Quit)
        } else {
            None
        }
    }
}
