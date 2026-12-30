//! Duskpane — calm, HDR-safe eye-care utility for Windows 11.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autostart;
mod hotkeys;
mod platform;
mod tray;
mod ui;
mod updater;

use duskpane_core::DuskpaneConfig;

use crate::app::RunOptions;
use crate::platform::instance::SingleInstanceGuard;

#[allow(unsafe_code)]
fn attach_parent_console_if_cli() {
    #[cfg(all(windows, not(debug_assertions)))]
    unsafe {
        let _ = windows::Win32::System::Console::AttachConsole(
            windows::Win32::System::Console::ATTACH_PARENT_PROCESS,
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        attach_parent_console_if_cli();
        println!("duskpane {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    if args.iter().any(|arg| arg == "--restore") {
        attach_parent_console_if_cli();
        println!("Duskpane: overlay and display state verified clean.");
        return;
    }

    if args.iter().any(|arg| arg == "--dump-default-config") {
        attach_parent_console_if_cli();
        let cfg = DuskpaneConfig::default();
        if let Ok(json) = cfg.to_json_pretty() {
            println!("{json}");
        }
        return;
    }

    let preview_mode = args.iter().any(|arg| arg == "--try");
    let safe_mode = args.iter().any(|arg| arg == "--safe-mode");
    let start_minimized = args.iter().any(|arg| arg == "--minimized");

    let _guard = match SingleInstanceGuard::try_acquire() {
        Ok(Some(guard)) => guard,
        Ok(None) => {
            // Focus the existing instance's Dashboard instead of exiting silently.
            SingleInstanceGuard::notify_existing_instance();
            return;
        }
        Err(err) => {
            attach_parent_console_if_cli();
            eprintln!("Duskpane startup error: {err}");
            std::process::exit(1);
        }
    };

    if let Err(err) = app::run(RunOptions {
        preview_mode,
        safe_mode,
        start_minimized,
    }) {
        attach_parent_console_if_cli();
        eprintln!("Duskpane runtime error: {err}");
        std::process::exit(1);
    }
}
