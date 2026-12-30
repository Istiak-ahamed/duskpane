# Duskpane

Calm, HDR-safe Windows 11 eye-care utility written in pure Rust (`Win32` / `DirectComposition` / `Direct2D` / `DirectWrite`) with zero WebView runtime and zero telemetry.

> Status: Early development (`v0.1.0` scaffold).

## Why Duskpane?

- **Small-room friendly:** Designed around eyes-closed rest and blink pacing instead of assuming a 20-foot view out a window.
- **HDR-safe dimming:** Uses a click-through layered software dim/warm overlay rather than defaulting to `SetDeviceGammaRamp`.
- **Native footprint:** Pure Rust desktop binary targeting low idle RAM and CPU without Electron, Chromium, or WebView2.
- **Anti-PWM floor (planned for `v1.0`):** Combines DDC/CI hardware brightness clamped above the flicker floor with software attenuation.
- **Privacy first:** Zero telemetry, zero cloud accounts, zero mandatory network calls.

## Workspace Layout

```text
apps/duskpane/      # Windows 11 desktop application (GPL-3.0-or-later)
crates/core/        # OS-agnostic scheduler, config, and curve logic (MIT OR Apache-2.0)
crates/motion/      # Spring physics and transition timelines (MIT OR Apache-2.0)
crates/compose/     # Design tokens, glass material presets, icon geometry (MIT OR Apache-2.0)
installer/          # Inno Setup packaging script
assets/             # Icons, banners, and demo media
```

## Development

Prerequisites: Rust (`stable-x86_64-pc-windows-msvc`) with `rustfmt` and `clippy`.

```powershell
cargo fmt --check
cargo check --workspace
cargo clippy --all-targets -- -D warnings
cargo test --workspace
```

### CLI Safety Flags (Scaffold)

- `--try` — Launch preview mode without writing autostart or registry keys.
- `--restore` — Clear overlay and display state and exit cleanly.

## Roadmap

- **`v0.1.0`:** Small-room/eyes-closed scheduler, translucent dark/light break overlay, smart pause (fullscreen/DND/idle), HDR-safe software dim/warm overlay, 5-state tray icon, panic kill-switch hotkey, Inno Setup installer, and portable `.exe`.
- **`v0.2.0`:** First-run onboarding, JSON config import/export, autostart, opt-in rollback-safe updater, accessibility overrides (`Reduce Transparency`, `Increase Contrast`), multi-monitor support.
- **`v1.0.0`:** DDC/CI brightness with Anti-PWM floor, 24-hour circadian curve, local-only SQLite statistics, package manager manifests (WinGet/Scoop/Chocolatey).

## Privacy Pledge

Duskpane collects no analytics, telemetry, crash reports, or usage metrics. No account is required.

## Licensing

- Desktop app (`apps/duskpane`): **GPL-3.0-or-later** — see [LICENSE-GPL3](LICENSE-GPL3).
- Reusable crates (`crates/core`, `crates/motion`, `crates/compose`): **MIT OR Apache-2.0** — see [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).

## Credits & Notices

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for upstream crate attributions and licensing details.
