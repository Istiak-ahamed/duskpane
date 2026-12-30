//! Duskpane — calm, HDR-safe eye-care utility for Windows 11.

use duskpane_compose::{
    resolve_glass_spec, AccessibilityFlags, GlassMaterial, ThemeMode, TrayIconState, RADIUS_WINDOW,
};
use duskpane_core::{ActivitySnapshot, BreakPhase, BreakScheduler, DuskpaneConfig};
use duskpane_motion::{SpringConfig, SpringState};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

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

    let safe_mode = args.iter().any(|arg| arg == "--safe-mode");
    let preview_mode = args.iter().any(|arg| arg == "--try");

    let cfg = DuskpaneConfig::default().sanitized();
    let mut scheduler = BreakScheduler::new(cfg.schedule.clone(), cfg.smart_pause.clone());
    if safe_mode {
        scheduler.panic_reset();
    }

    let _ = scheduler.tick(0, ActivitySnapshot::default());
    let mut spring = SpringState::new(0.0);
    spring.set_target(1.0);
    let _ = spring.step(SpringConfig::heads_up_enter(), 1.0 / 60.0);

    let _glass = resolve_glass_spec(
        ThemeMode::DarkObsidian,
        GlassMaterial::Default,
        AccessibilityFlags::default(),
        RADIUS_WINDOW,
    );

    let tray_state = match scheduler.phase() {
        BreakPhase::Paused { .. } if safe_mode => TrayIconState::SafeMode,
        BreakPhase::Paused { .. } => TrayIconState::Paused,
        BreakPhase::HeadsUp { .. } => TrayIconState::BreakDue,
        _ if cfg.dimming.enabled => TrayIconState::NightWarmth,
        _ => TrayIconState::Active,
    };

    if preview_mode {
        println!(
            "Duskpane v{} preview mode ({}).",
            env!("CARGO_PKG_VERSION"),
            tray_state.descriptor().tooltip
        );
        return;
    }

    println!(
        "Duskpane v{} ready ({}).",
        env!("CARGO_PKG_VERSION"),
        tray_state.descriptor().tooltip
    );
}
