# Changelog

All notable changes to Duskpane are documented here following [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/).

## [0.8.8] - 2026-12-30
### Added
- Subtle right-edge ambient hover-peek status overlay (`apps/duskpane/src/ui/edge_peek.rs`) showing a thin color-coded vertical line that expands on hover into a frosted countdown card with Break / Pause / Open actions and auto-hides during fullscreen apps.

## [0.8.7] - 2026-12-30
### Fixed
- Dedicated centered 3-step **Welcome Guide** modal overlay triggered immediately by **Show First-Run Guide** (`Esc`, `Back`, `Next`, `Skip`, `Get Started`).
- Deterministic `BreakScheduler::toggle_pause_resume()` so the Dashboard Pause/Resume button works across manual pause, Safe Mode, and Smart Pause states, plus widened **Resume Protection** button and toast confirmation.

## [0.8.6] - 2026-12-30
### Added
- Procedural textured backdrop (layered dusk/dawn mesh orbs, subtle diagonal glass ribbons, and deterministic tactile monochrome grain bitmap) with genuinely distinct `Clear` / `Default` / `Tinted` frosted glass surfaces.
- Custom title bar Maximize/Restore circular glass pill (`□` / restore glyph) and double-click title bar toggle respecting monitor work area.

## [0.8.5] - 2026-12-30
### Fixed
- Centered compact pill button labels (`fmt_btn_sm`) with horizontal inset padding across **Warmth & Dim** and **Schedule & Rules**.
- Unified Light Daytime sidebar status pill styling with active navigation pills.
- Embedded multi-size `duskpane.ico` via `hIcon`/`hIconSm` and `WM_SETICON` so the app icon renders cleanly in Alt+Tab, Taskbar, and Task Manager.
- Upgraded Dashboard typography scale for crisp readability.

## [0.8.4] - 2026-12-30
### Added
- Adaptive Dark/Light GitHub hero banners (`assets/banners/hero-dark.png`, `hero-light.png`), OG social preview (`og-1280x640.png`), and animated showcase demo (`assets/demo/hero-demo.webp`, `hero-demo.mp4`).
- Updated README showcase layout, version badges, and release packaging for `v0.8.4`.

## [0.7.0] - 2026-12-30
### Added
- Local-only SQLite eye-health statistics store (`%APPDATA%\Duskpane\stats.db`) via bundled `rusqlite` (`apps/duskpane/src/storage.rs`).
- OS-agnostic daily Screen Score and consecutive healthy break streak calculations (`crates/core/src/stats.rs`).
- Dashboard Overview Screen Score card with transparent snooze/skip visibility and neutral fresh-day state.

## [0.6.4] - 2026-12-30
### Fixed
- Lazy-allocated `BreakHudController` and `DashboardWindow` GPU resources and released Dashboard render targets on hide to tray, cutting idle tray RAM from ~42 MB down to ~12.5 MB WorkingSet (~2 MB Private).
- Fixed release GUI binary stdout output in PowerShell pipelines for `--version`, `--restore`, and `--dump-default-config`.

## [0.6.3] - 2026-12-30
### Fixed
- Added `00:00–24:00` time-axis labels and live local clock readout to the 24-hour circadian chart.
- Promoted Safe Mode recovery to an accent **Resume Protection** button and added an inline dimming slider preview hint.

## [0.6.2] - 2026-12-30
### Added
- Custom frameless Duskpane Liquid Glass title bar with native drag-to-move, bespoke vector Minimize & Hide-to-Tray Close pills, and theme-matched `DWMWA_BORDER_COLOR` (eliminating the default Windows caption bar and accent border).
- Calibrated canvas translucency per `Clear` / `Default` / `Tinted` preset for authentic Windows 11 Acrylic blur.

## [0.6.1] - 2026-12-30
### Fixed
- Fixed Dark Obsidian solid-white buttons, Light Daytime muddy buttons, and sidebar hover washout.
- Upgraded controls to true frosted glassmorphism pills with `IDC_HAND` pointer cursor feedback.
- Added comprehensive User Guide (`docs/user/`) and Developer Guide (`docs/dev/`).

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
