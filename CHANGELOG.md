# Changelog

All notable changes to Duskpane are documented here following [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/).

## [0.6.0] - 2026-12-30
### Added
- OS-agnostic 24-hour circadian warmth and dimming curve engine (`crates/core/src/curve.rs`).
- Native Win32 `dxva2.dll` DDC/CI hardware monitor brightness controller with **Anti-PWM Floor** clamped at `>= 35%` (`apps/duskpane/src/platform/ddc.rs`).
- Live 24-hour circadian curve chart and Anti-PWM floor slider in the Dashboard.

## [0.3.2] - 2026-12-30
### Added
- Per-user `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` autostart toggle with `--minimized` support.
- Desktop JSON configuration import/export with schema validation and safe clamping.
- Strictly opt-in WinHTTP GitHub Releases update checker.
- Primary-monitor centering for multi-monitor break sanctuary overlays.

## [0.2.0] - 2026-12-30
### Added
- Native Direct2D1 / DirectWrite / DWM Acrylic **Liquid Glass Dashboard** (`apps/duskpane/src/ui/dashboard.rs`).
- Live draggable **Dimming Intensity** (`0%–78%`) and **Color Temperature** (`2700K–6500K`) sliders.
- Circular tabular countdown ring, schedule profile switcher, and 3-step first-run onboarding banner.
- Single-instance wake-up signaling so re-launching Duskpane focuses the Dashboard instead of exiting silently.

## [0.1.1] - 2026-12-30
### Fixed
- Preserved Windows 11 auto-hide taskbar hover-to-reveal edges via `SHAppBarMessage(ABM_GETSTATE / ABM_GETTASKBARPOS)` edge clearance.
- Prevented Windows Do Not Disturb (`QUNS_QUIET_TIME`) from cancelling manually triggered breaks; made DND smart-pause opt-in by default.
- Loaded crisp embedded multi-size `.ico` tray icons and added `WM_NULL` popup menu dismissal fix (KB135788).

## [0.1.0] - 2026-12-30
### Added
- Initial Rust workspace (`apps/duskpane`, `crates/core`, `crates/motion`, `crates/compose`).
- DirectComposition / Direct2D / DirectWrite Liquid Glass Break HUD and spring-animated pre-break heads-up pill.
- HDR-safe click-through layered software dim/warm overlay (no `SetDeviceGammaRamp` default).
- Smart pause (`SHQueryUserNotificationState`), panic kill-switch hotkey (`Ctrl+Alt+Shift+Esc`), and CLI flags (`--try`, `--restore`, `--safe-mode`).
- Windows 11 accessibility overrides (`Reduce Transparency`, `Increase Contrast`, `Reduced Motion`).
- Multi-size app/tray `.ico` kit, `build.rs` manifest embedding, Inno Setup 7 installer (`Duskpane-Setup.exe`), and `SHA256SUMS.txt` packaging script.
