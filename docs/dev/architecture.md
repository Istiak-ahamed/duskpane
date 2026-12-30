# Architecture Overview

Duskpane is a Cargo workspace structured around a strict separation between **100% OS-agnostic core logic** and the **native Windows 11 platform shell**.

---

## Workspace Layout & Licensing

| Crate | Path | Responsibility | License |
| --- | --- | --- | --- |
| **`duskpane`** | `apps/duskpane/` | Windows 11 desktop application: Win32 message loop, tray, hotkeys, DDC/CI, DirectComposition/Direct2D/DirectWrite UI | `GPL-3.0-or-later` |
| **`duskpane-core`** | `crates/core/` | Pure Rust break scheduler, validated JSON config, 24h circadian curve & Anti-PWM dimming splitter (**zero OS imports**) | `MIT OR Apache-2.0` |
| **`duskpane-motion`** | `crates/motion/` | Critically damped spring solver and deterministic animation timelines | `MIT OR Apache-2.0` |
| **`duskpane-compose`** | `crates/compose/` | Color/theme design tokens, glass surface material specs, and adaptive 5-state tray icon descriptors | `MIT OR Apache-2.0` |

> **Portability boundary:** `crates/core`, `crates/motion`, and `crates/compose` must never import `windows` or any OS-specific crate. This keeps them directly reusable for future macOS/iOS native shells.

---

## Module Map (`apps/duskpane/src/`)

```text
apps/duskpane/src/
├── main.rs               # CLI flag parsing (--try, --restore, --minimized, --safe-mode), single-instance guard
├── app.rs                # Main Win32 event loop, scheduler ticks, config persistence, subsystem coordination
├── autostart.rs          # Per-user HKCU\Software\Microsoft\Windows\CurrentVersion\Run registration
├── hotkeys.rs            # Global RegisterHotKey panic kill-switch (Ctrl+Alt+Shift+Esc)
├── tray.rs               # Shell_NotifyIconW 5-state adaptive tray & WM_NULL popup context menu
├── updater.rs            # Opt-in WinHTTP GitHub Releases version check
├── platform/
│   ├── a11y.rs           # Reads Windows Reduce Transparency, High Contrast, and Reduced Motion flags
│   ├── ddc.rs            # Win32 dxva2.dll physical monitor enumeration & DDC/CI VCP brightness control
│   ├── instance.rs       # Named mutex & window wake-up message for single-instance enforcement
│   ├── overlay.rs        # Click-through HDR-safe dimming/warmth overlay + SHAppBarMessage taskbar edge clearance
│   └── pause.rs          # Fullscreen/presentation (SHQueryUserNotificationState), idle (GetLastInputInfo), lock detection
└── ui/
    ├── dcomp.rs          # Direct3D 11 / DXGI / Direct2D / DirectComposition surface helpers
    ├── break_hud.rs      # Heads-up countdown pill & eyes-closed breathing ring overlay
    └── dashboard.rs      # Native Direct2D1 + DirectWrite Dashboard window
```

---

## Break Scheduler State Machine

`crates/core/src/scheduler.rs` implements `BreakScheduler` as a deterministic, pure-function state machine driven by `tick(elapsed_secs, ActivitySnapshot)` and explicit user actions (`take_break_now`, `snooze`, `skip`, `toggle_manual_pause`, `panic_reset`):

```mermaid
stateDiagram-v2
    [*] --> Working
    Working --> HeadsUp: work_elapsed >= work_interval - heads_up
    HeadsUp --> BreakActive: heads_up expires
    HeadsUp --> Working: Snooze (if snoozes_used < max)
    HeadsUp --> Working: Skip
    BreakActive --> Cooldown: break_duration expires
    BreakActive --> Working: Skip / Dismiss
    Cooldown --> Working: cooldown expires
    Working --> Paused: Fullscreen / Idle / Lock / Manual / DND
    Paused --> Working: Condition clears / Resume
    Working --> Paused: Panic Kill-Switch (SafeMode)
    HeadsUp --> Paused: Panic Kill-Switch (SafeMode)
    BreakActive --> Paused: Panic Kill-Switch (SafeMode)
```

Key invariants:
- **Manual breaks are never cancelled by DND:** `manual_break_active` prevents Focus Assist / DND from aborting a user-initiated break.
- **Panic reset is unconditional:** `panic_reset()` always transitions immediately to `BreakPhase::Paused { reason: PauseReason::SafeMode }`.

---

## Dual Dimming Pipeline & Anti-PWM Splitter

Duskpane avoids `SetDeviceGammaRamp` by default because gamma LUT manipulation conflicts with Windows 11 HDR composition and persists on abnormal process termination.

Instead, `crates/core/src/curve.rs` evaluates the target brightness reduction and color temperature for the current time of day, then splits dimming across two layers:

1. **Hardware DDC/CI Layer (`platform/ddc.rs`):** Lowers external monitor backlight via `dxva2.dll` down to the configured `anti_pwm_floor_percent` (`>= 35%` minimum) so the panel stays above its PWM flicker threshold.
2. **Software Overlay Layer (`platform/overlay.rs`):** Applies any remaining dimming attenuation (clamped at `MAX_SAFE_DIM_OPACITY = 0.78`) and Kelvin color warmth tint using a topmost, click-through (`WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOACTIVATE`) window that respects auto-hide taskbar clearance via `SHAppBarMessage`.

---

## Rendering & Performance Budgets

Duskpane targets native Windows 11 efficiency without WebView2 or Electron:

- **Portable binary (`duskpane.exe`):** `< 5 MB` (LTO `thin`, `opt-level = 3`, `codegen-units = 1`, `strip = "debuginfo"`)
- **Installer (`Duskpane-Setup.exe`):** `< 8 MB`
- **Idle CPU:** `< 0.1%` (event-driven Win32 message loop + 1 Hz scheduler timer)
- **Idle RAM target:** `< 18 MB` (lazy GPU/DirectComposition allocation for transient HUD surfaces and render target release when hidden to tray)
- **Zero background network:** `updater.rs` runs strictly on explicit user click.
