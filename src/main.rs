//! MyShoot: a small menu bar / system tray screenshot tool.
#![allow(clippy::too_many_arguments, clippy::field_reassign_with_default, clippy::manual_checked_ops, unknown_lints)]
#![allow(clippy::chunks_exact_to_as_chunks)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod alloc;
mod app;
mod autostart;
mod canvas;
#[cfg(target_os = "macos")]
mod canvas_mac;
mod capture;
mod config;
mod gfx;
mod hotkeys;
mod icons;
mod ipc;
mod output;
mod overlay;
mod picker;
mod pin;
mod platform;
mod selftest;
mod settings;
mod shapes;
mod text;
mod theme;
mod toast;
mod tray;

use std::sync::Mutex;

use app::{App, UserEvent};
use ipc::Command;
use winit::event_loop::EventLoop;

#[global_allocator]
static GLOBAL: alloc::Alloc = alloc::Alloc;

const USAGE: &str = "MyShoot, a small screenshot tool

Usage: myshoot [command]

Commands (sent to the running MyShoot, or started with it):
  capture    Select an area to capture (same as: area)
  window     Click a window to capture
  screen     Capture the whole screen under the mouse
  delay      Capture an area after the configured delay
  copy-last  Copy the last capture to the clipboard again
  settings   Open Settings
  quit       Quit the running MyShoot

Options:
  -h, --help       Show this help
  -V, --version    Show the version
";

fn main() {
    // A Windows GUI program has no console; borrow the one it was started from
    // (if any) so --help, --version and --selftest can print.
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::System::Console::AttachConsole(windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS);
    }
    let mut cmd: Option<Command> = None;
    let mut autostart = false;
    let mut selftest = false;
    for a in std::env::args().skip(1) {
        match a.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return;
            }
            "-V" | "--version" => {
                println!("MyShoot {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--autostart" => autostart = true,
            "--selftest" => selftest = true,
            other => match Command::parse(other) {
                Some(c) => cmd = Some(c),
                None => {
                    eprintln!("Unknown option: {other}\n\n{USAGE}");
                    std::process::exit(2);
                }
            },
        }
    }

    if !selftest {
        // Already running? Hand the command over and stop here.
        let msg = cmd.unwrap_or(if autostart { Command::Show } else { Command::Settings });
        if !(autostart && cmd.is_none()) && ipc::send(msg) {
            return;
        }
        if autostart && cmd.is_none() && ipc::send(Command::Show) {
            return;
        }
        if cmd == Some(Command::Quit) {
            return;
        }
    }

    let mut builder = EventLoop::<UserEvent>::with_user_event();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        // Menu bar only: no Dock icon, no app menu.
        builder.with_activation_policy(ActivationPolicy::Accessory);
        builder.with_default_menu(false);
    }
    let el = match builder.build() {
        Ok(el) => el,
        Err(e) => {
            eprintln!("MyShoot could not start: {e}");
            std::process::exit(1);
        }
    };
    let proxy = el.create_proxy();
    let mut app = App::new(proxy.clone(), cmd, autostart);

    if selftest {
        app.selftest = Some(selftest::State::default());
    } else {
        let p = Mutex::new(proxy.clone());
        match ipc::listen(move |c| {
            if let Ok(p) = p.lock() {
                let _ = p.send_event(UserEvent::Cmd(c));
            }
        }) {
            Ok(l) => app.set_ipc(l),
            Err(e) => {
                if ipc::send(cmd.unwrap_or(Command::Settings)) {
                    return;
                }
                eprintln!("MyShoot: {e} (continuing without single-instance support)");
            }
        }
        let hp = Mutex::new(proxy);
        global_hotkey::GlobalHotKeyEvent::set_event_handler(Some(move |e: global_hotkey::GlobalHotKeyEvent| {
            if e.state == global_hotkey::HotKeyState::Pressed {
                if let Ok(p) = hp.lock() {
                    let _ = p.send_event(UserEvent::Hotkey(e.id));
                }
            }
        }));
    }

    if let Err(e) = el.run_app(&mut app) {
        eprintln!("MyShoot stopped: {e}");
    }
    if let Some(st) = &app.selftest {
        std::process::exit(st.code());
    }
}
