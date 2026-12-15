//! The menu bar / system tray icon and its menu.

use std::sync::Mutex;

use winit::event_loop::EventLoopProxy;

use crate::app::UserEvent;
use crate::config::{Config, HotkeyAction};
use crate::ipc::Command;

struct Entry {
    cmd: Command,
    label: String,
    hotkey: Option<HotkeyAction>,
}

fn entries(cfg: &Config) -> Vec<Option<Entry>> {
    let e = |cmd, label: &str, hotkey| Some(Entry { cmd, label: label.to_string(), hotkey });
    vec![
        e(Command::Area, "Capture Area", Some(HotkeyAction::Area)),
        e(Command::Window, "Capture Window", Some(HotkeyAction::Window)),
        e(Command::Screen, "Capture Screen", Some(HotkeyAction::Screen)),
        e(Command::Delay, &format!("Capture in {} Seconds", cfg.delay_secs), Some(HotkeyAction::Delay)),
        e(Command::CopyLast, "Copy Last Capture Again", Some(HotkeyAction::CopyLast)),
        None,
        e(Command::OpenFolder, "Open Save Folder", None),
        e(Command::Settings, "Settings…", None),
        None,
        e(Command::Quit, "Quit MyShoot", None),
    ]
}

pub use sys::Tray;

#[cfg(not(target_os = "linux"))]
mod sys {
    use tray_icon::menu::accelerator::Accelerator;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    use super::*;

    pub struct Tray {
        icon: TrayIcon,
    }

    fn build_menu(cfg: &Config) -> Menu {
        let menu = Menu::new();
        for e in entries(cfg) {
            match e {
                None => {
                    let _ = menu.append(&PredefinedMenuItem::separator());
                }
                Some(e) => {
                    let accel = e
                        .hotkey
                        .map(|h| cfg.hotkey(h))
                        .filter(|s| !s.is_empty())
                        .and_then(|s| s.parse::<Accelerator>().ok());
                    let item = MenuItem::with_id(e.cmd.as_str(), &e.label, true, accel);
                    let _ = menu.append(&item);
                }
            }
        }
        menu
    }

    impl Tray {
        pub fn new(proxy: EventLoopProxy<UserEvent>, cfg: &Config) -> Option<Tray> {
            let proxy = std::sync::Arc::new(Mutex::new(proxy));
            let p1 = proxy.clone();
            MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
                if let Some(cmd) = Command::parse(&e.id.0) {
                    if let Ok(p) = p1.lock() {
                        let _ = p.send_event(UserEvent::Cmd(cmd));
                    }
                }
            }));
            // On Windows a left click captures straight away; the menu is on the right button.
            let p2 = proxy.clone();
            TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
                if cfg!(windows) {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        if let Ok(p) = p2.lock() {
                            let _ = p.send_event(UserEvent::Cmd(Command::Area));
                        }
                    }
                }
            }));
            let template = cfg!(target_os = "macos");
            let size = if template { 36 } else { 32 };
            let icon = tray_icon::Icon::from_rgba(crate::icons::logo_rgba(size, template), size, size).ok()?;
            let icon = TrayIconBuilder::new()
                .with_menu(Box::new(build_menu(cfg)))
                .with_icon(icon)
                .with_icon_as_template(template)
                .with_menu_on_left_click(!cfg!(windows))
                .with_tooltip("MyShoot")
                .build()
                .ok()?;
            Some(Tray { icon })
        }

        pub fn update(&mut self, cfg: &Config) {
            self.icon.set_menu(Some(Box::new(build_menu(cfg))));
        }
    }
}

#[cfg(target_os = "linux")]
mod sys {
    use ksni::blocking::TrayMethods;

    use super::*;

    struct KTray {
        proxy: Mutex<EventLoopProxy<UserEvent>>,
        cfg: Config,
    }

    impl KTray {
        fn send(&self, c: Command) {
            if let Ok(p) = self.proxy.lock() {
                let _ = p.send_event(UserEvent::Cmd(c));
            }
        }
    }

    impl ksni::Tray for KTray {
        fn id(&self) -> String {
            "myshoot".into()
        }
        fn title(&self) -> String {
            "MyShoot".into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            [32u32, 64]
                .iter()
                .map(|&s| {
                    let mut data = crate::icons::logo_rgba(s, false);
                    for px in data.chunks_exact_mut(4) {
                        px.rotate_right(1); // RGBA -> ARGB
                    }
                    ksni::Icon { width: s as i32, height: s as i32, data }
                })
                .collect()
        }
        fn activate(&mut self, _x: i32, _y: i32) {
            self.send(Command::Area);
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::StandardItem;
            entries(&self.cfg)
                .into_iter()
                .map(|e| match e {
                    None => ksni::MenuItem::Separator,
                    Some(e) => {
                        let cmd = e.cmd;
                        let label = match e.hotkey.map(|h| self.cfg.hotkey(h)).filter(|s| !s.is_empty()) {
                            Some(hk) => format!("{}    {}", e.label, crate::hotkeys::pretty(hk)),
                            None => e.label.clone(),
                        };
                        StandardItem { label, activate: Box::new(move |t: &mut Self| t.send(cmd)), ..Default::default() }.into()
                    }
                })
                .collect()
        }
    }

    pub struct Tray {
        handle: ksni::blocking::Handle<KTray>,
    }

    impl Tray {
        pub fn new(proxy: EventLoopProxy<UserEvent>, cfg: &Config) -> Option<Tray> {
            let t = KTray { proxy: Mutex::new(proxy), cfg: cfg.clone() };
            let handle = t.spawn().ok()?;
            Some(Tray { handle })
        }

        pub fn update(&mut self, cfg: &Config) {
            let cfg = cfg.clone();
            self.handle.update(move |t: &mut KTray| t.cfg = cfg);
        }
    }
}
