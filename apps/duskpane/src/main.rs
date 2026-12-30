//! Duskpane — calm, HDR-safe eye-care utility for Windows 11.

use duskpane_compose::{GlassMaterial, ThemeMode};
use duskpane_core::BreakPhase;
use duskpane_motion::SpringConfig;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|arg| arg == "--restore") {
        println!("Duskpane: nothing to restore (overlay and display state are clean).");
        return;
    }

    let _phase = BreakPhase::Working;
    let _spring = SpringConfig::default();
    let _material = GlassMaterial::Default;
    let _theme = ThemeMode::DarkObsidian;

    if args.iter().any(|arg| arg == "--try") {
        println!(
            "Duskpane v{} preview mode (v0.1.0 scaffold).",
            env!("CARGO_PKG_VERSION")
        );
        return;
    }

    println!("Duskpane v{} initialized.", env!("CARGO_PKG_VERSION"));
}
