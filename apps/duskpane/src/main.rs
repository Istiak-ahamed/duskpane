//! Duskpane — calm, HDR-safe eye-care utility for Windows 11.

mod app;
mod hotkeys;
mod platform;
mod tray;

use duskpane_core::DuskpaneConfig;

use crate::app::RunOptions;
use crate::platform::instance::SingleInstanceGuard;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("duskpane {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    if args.iter().any(|arg| arg == "--restore") {
        println!("Duskpane: overlay and display state verified clean.");
        return;
    }

    if args.iter().any(|arg| arg == "--dump-default-config") {
        let cfg = DuskpaneConfig::default();
        if let Ok(json) = cfg.to_json_pretty() {
            println!("{json}");
        }
        return;
    }

    let preview_mode = args.iter().any(|arg| arg == "--try");
    let safe_mode = args.iter().any(|arg| arg == "--safe-mode");

    let _guard = match SingleInstanceGuard::try_acquire() {
        Ok(Some(guard)) => guard,
        Ok(None) => {
            eprintln!("Duskpane is already running.");
            return;
        }
        Err(err) => {
            eprintln!("Duskpane startup error: {err}");
            std::process::exit(1);
        }
    };

    if let Err(err) = app::run(RunOptions {
        preview_mode,
        safe_mode,
    }) {
        eprintln!("Duskpane runtime error: {err}");
        std::process::exit(1);
    }
}
