<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banners/hero-dark.png" />
  <source media="(prefers-color-scheme: light)" srcset="assets/banners/hero-light.png" />
  <img alt="Duskpane — Calm, HDR-safe Windows 11 eye-care utility" src="assets/banners/hero-dark.png" width="100%" />
</picture>

# Duskpane

**Calm, HDR-safe Windows 11 eye-care utility written in pure Rust.**  
Custom frameless Liquid Glass UI · Small-room eyes-closed rest · DDC/CI Anti-PWM floor · Local SQLite Screen Score · Zero WebView · Zero telemetry.

[![Release](https://img.shields.io/github/v/release/Istiak-ahamed/duskpane?style=flat-square&color=e09a5c&label=release)](https://github.com/Istiak-ahamed/duskpane/releases/latest)
[![Stars](https://img.shields.io/github/stars/Istiak-ahamed/duskpane?style=flat-square&color=6ea991)](https://github.com/Istiak-ahamed/duskpane/stargazers)
[![License](https://img.shields.io/badge/license-GPL--3.0%20%2F%20MIT--Apache-18181c?style=flat-square)](LICENSE-GPL3)
[![Windows 11](https://img.shields.io/badge/Windows%2011-HDR%20Safe-18181c?style=flat-square)](#why-duskpane)
[![PRs Welcome](https://img.shields.io/badge/PRs-welcome-6ea991?style=flat-square)](CONTRIBUTING.md)
[![CI](https://github.com/Istiak-ahamed/duskpane/actions/workflows/ci.yml/badge.svg)](https://github.com/Istiak-ahamed/duskpane/actions/workflows/ci.yml)

[**Download v0.8.4**](https://github.com/Istiak-ahamed/duskpane/releases/latest) · [**Documentation**](docs/README.md) · [**Report a Bug**](https://github.com/Istiak-ahamed/duskpane/issues/new?template=bug_report.md) · [**Request a Feature**](https://github.com/Istiak-ahamed/duskpane/issues/new?template=feature_request.md) · [**Contribute**](CONTRIBUTING.md)

<br />

<img src="assets/demo/hero-demo.webp" alt="Duskpane Liquid Glass Dashboard, floating pre-break heads-up pill, eyes-closed break sanctuary, 24-hour circadian Anti-PWM curve, and Light Mode showcase" width="92%" />

</div>

---

> If Duskpane helps save your eyes on late-night coding sessions, **consider giving it a ⭐** — it helps other Windows 11 users discover an open-source, bloat-free alternative!

## Why Duskpane?

Most eye-care tools either run a heavy ~150 MB Electron browser in the background, interrupt fullscreen games and calls with hostile lockouts, or assume you have a 20-foot window to stare out of.

**Duskpane** is engineered from scratch in **pure Rust + Win32 / DirectComposition / Direct2D / DirectWrite**:

- **Custom Frameless Liquid Glass Dashboard:** Bespoke Duskpane title bar (zero default Windows caption bar), frosted glassmorphism pills, Dark Obsidian (`#0d0d0f`) & Light Daytime (`#f5f5f7`) themes, calibrated `Clear` / `Default` / `Tinted` Acrylic translucency, and automatic Windows accessibility overrides (`Reduce Transparency`, `Increase Contrast`, `Reduced Motion`).
- **Small-room friendly:** Default **Eyes-Closed Rest** profile (`20m work / 25s eyes-closed`) with a gentle 6-second Amber breathing ring — no 20-foot view required.
- **HDR-safe & taskbar-safe dimming:** Click-through software overlay that never defaults to `SetDeviceGammaRamp` and preserves Windows 11 auto-hide taskbar hover edges.
- **DDC/CI Anti-PWM Floor & 24h Circadian Curve:** Clamps physical monitor backlight at `>= 35%` via `dxva2.dll` to avoid low-duty PWM panel flicker, with a live 24-hour curve visualizer (`00:00–24:00`).
- **Local-only SQLite Screen Score:** Tracks daily breaks, snoozes, skips, rest time, and consecutive healthy streaks strictly in `%APPDATA%\Duskpane\stats.db`.
- **Ultra-lightweight native footprint:** `~2.2 MB` standalone executable, `< 13 MB` idle tray RAM (`~2 MB` private), `0.0%` idle CPU, zero WebView2, zero Electron, zero telemetry.

---

## Feature Comparison

| Capability | Duskpane | Stretchly | CareUEyes | LookAway |
| --- | :---: | :---: | :---: | :---: |
| **Platform** | Windows 11 (OS-agnostic Rust core) | Win / Mac / Linux | Windows | macOS only |
| **Runtime** | **Pure Rust + Win32 / Direct2D** | Electron (~150+ MB RAM) | Closed-source | Native SwiftUI |
| **Idle Tray RAM** | **~12.5 MB** | ~150+ MB | Closed-source | Native |
| **License & Price** | **Free & Open Source (GPL-3.0)** | Free (BSD-2) | Paid | Paid |
| **HDR-Safe Dim + Anti-PWM Floor** | **Yes (`>= 35%` DDC/CI + software)** | No | Gamma / overlay | Break timer only |
| **24-Hour Circadian Curve** | **Yes** | No | Basic | No |
| **Local SQLite Screen Score** | **Yes** | No | No | No |
| **Small-Room Eyes-Closed Profile** | **Default** | Generic prompts | 20-20-20 | 20-20-20 |
| **Zero Telemetry** | **Yes** | Yes | Closed-source | Closed-source |

---

## Download & Install

Grab the latest verified artifacts from [**GitHub Releases (`v0.8.4`)**](https://github.com/Istiak-ahamed/duskpane/releases/latest):

- **`Duskpane-Setup.exe`** — Per-user Inno Setup 7 installer (no admin UAC prompt required, optional startup toggle, clean uninstall).
- **`duskpane.exe`** — Standalone portable executable.
- **`SHA256SUMS.txt`** — Verify integrity in PowerShell:

```powershell
Get-FileHash .\Duskpane-Setup.exe, .\duskpane.exe -Algorithm SHA256
```

### Quick Start & Safety Flags

```powershell
duskpane.exe --try         # 60-second sandboxed preview (zero disk/registry writes)
duskpane.exe --restore     # Immediately clear overlays and restore DDC/CI monitor brightness
duskpane.exe --minimized   # Launch quietly into the adaptive 5-state system tray
duskpane.exe --safe-mode   # Start paused with all overlays disabled
```

**Global Panic Kill-Switch:** Press `Ctrl + Alt + Shift + Esc` at any time to dismiss every overlay and restore display state immediately.

---

## Documentation

- **User Guide:** [Getting Started](docs/user/getting-started.md) · [Features & Controls](docs/user/features-and-controls.md) · [CLI, Safety & Troubleshooting](docs/user/cli-and-safety.md)
- **Developer Guide:** [Architecture Overview](docs/dev/architecture.md) · [Building & Packaging](docs/dev/building-and-packaging.md) · [Contributor Guide](docs/dev/contributing-guide.md)
- **Full Index:** [docs/README.md](docs/README.md)

---

## Roadmap

- [x] **`v0.1.0`** — OS-agnostic scheduler/config, spring motion engine, DirectComposition Break HUD, multi-size `.ico` kit, Inno Setup 7 packaging
- [x] **`v0.1.1`** — Auto-hide taskbar edge clearance (`SHAppBarMessage`), DND manual break fix, embedded tray icons
- [x] **`v0.2.0`** — Native Liquid Glass Dashboard, live intensity/Kelvin sliders, first-run onboarding, single-instance wake-up
- [x] **`v0.3.2`** — Per-user `HKCU\...\Run` autostart, Desktop JSON import/export, opt-in WinHTTP updater, multi-monitor centering
- [x] **`v0.6.0`** — 24-hour circadian warmth curve, Win32 DDC/CI Anti-PWM Floor (`>= 35%`), live curve visualizer
- [x] **`v0.6.1–v0.6.4`** — Custom frameless Duskpane title bar, frosted glassmorphism pills, calibrated Acrylic translucency, lazy GPU allocation (`< 13 MB` idle RAM), CLI pipe stdout fix, full User & Developer docs
- [x] **`v0.7.0`** — Local-only SQLite Screen Score, healthy break streaks, and transparent daily rest statistics
- [x] **`v0.8.4`** — Dark/Light showcase banners, animated WebP/MP4 demo assets, and release polish
- [ ] **`v1.0.0`** — WinGet / Scoop / Chocolatey manifests, SignPath Foundation OSS code signing, public companion site
- [ ] **`v2.0+`** — Experimental Magnification API fallback & native SwiftUI macOS/iOS companion reusing `crates/core`

---

## Contributing

Duskpane welcomes **contributors of all experience levels** — whether you're writing Rust, testing monitors, polishing Direct2D visuals, or improving docs!

### Ways to Help Right Now
- **Test your monitor:** Report DDC/CI + HDR + multi-monitor behavior on your display in an issue.
- **Pick a starter issue:** Check issues labeled [`good first issue`](https://github.com/Istiak-ahamed/duskpane/issues?q=is%3Aopen+label%3A%22good+first+issue%22) or [`help wanted`](https://github.com/Istiak-ahamed/duskpane/issues?q=is%3Aopen+label%3A%22help+wanted%22).
- **Portability:** Keep `crates/core` 100% OS-agnostic (zero Windows imports) so future macOS/iOS shells can share it directly.

See [CONTRIBUTING.md](CONTRIBUTING.md) and the [Developer Guide](docs/dev/contributing-guide.md) for setup steps and PR guidelines.

### Building from Source

Prerequisites: Rust (`stable-x86_64-pc-windows-msvc`) with `rustfmt` and `clippy`.

```powershell
git clone https://github.com/Istiak-ahamed/duskpane.git
cd duskpane
cargo fmt --check
cargo check --workspace
cargo clippy --all-targets -- -D warnings
cargo test --workspace
.\scripts\package-release.ps1 -Version 0.8.4
```

---

## Workspace Architecture

```text
apps/duskpane/      # Windows 11 desktop application (GPL-3.0-or-later)
crates/core/        # 100% OS-agnostic scheduler, config, circadian curve & Screen Score (MIT OR Apache-2.0)
crates/motion/      # Critically damped spring solver & transition timelines (MIT OR Apache-2.0)
crates/compose/     # Design tokens, glass material specs & tray icon descriptors (MIT OR Apache-2.0)
docs/               # User Guide & Developer Guide documentation
installer/          # Inno Setup 7 packaging script (Duskpane-Setup.exe)
assets/             # Multi-size .ico kit, Dark/Light banners, OG preview & demo WebP/MP4
scripts/            # Local release packaging & SHA-256 verification
```

---

## Privacy Pledge

Duskpane collects **zero telemetry**, **zero analytics**, and **zero crash dumps**. All configuration (`config.json`) and eye-health statistics (`stats.db`) live strictly on your local machine under `%APPDATA%\Duskpane\`. The only optional network request is clicking **Check for Updates** inside the Dashboard.

## Licensing & Credits

- Desktop app (`apps/duskpane`): **GPL-3.0-or-later** — [LICENSE-GPL3](LICENSE-GPL3)
- Reusable crates (`crates/core`, `crates/motion`, `crates/compose`): **MIT OR Apache-2.0** — [LICENSE-MIT](LICENSE-MIT) · [LICENSE-APACHE](LICENSE-APACHE)
- Upstream crate notices: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)
- Security reporting: [SECURITY.md](SECURITY.md)
- Community guidelines: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)
