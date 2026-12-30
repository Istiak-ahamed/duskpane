# Contributor Guide

This guide explains common development workflows, coding standards, and manual QA checks when contributing to Duskpane.

---

## Core Engineering Guardrails

1. **Keep `crates/core` 100% OS-agnostic:** Never add `windows`, `winapi`, or Win32 `cfg` code inside `crates/core`, `crates/motion`, or `crates/compose`. All platform interop belongs in `apps/duskpane/src/platform/` or `apps/duskpane/src/ui/`.
2. **Never default to `SetDeviceGammaRamp`:** Software dimming must remain HDR-safe and click-through; hardware dimming must go through DDC/CI (`dxva2.dll`) with an Anti-PWM floor (`>= 35%`).
3. **Preserve safety invariants:** Never remove or weaken the `Ctrl+Alt+Shift+Esc` panic kill-switch, `--restore`, `--safe-mode`, or `--try`.
4. **Zero telemetry & zero accounts:** Do not introduce analytics, telemetry, crash uploaders, or unsolicited background network requests.
5. **Minimal `windows` crate features:** Only enable the exact Win32 features needed in `apps/duskpane/Cargo.toml` to keep compile times fast and binary size small.

---

## Adding a New Setting End-to-End

When adding a user-configurable option:

1. **Schema & Validation (`crates/core/src/config.rs`):**
   - Add the field with a sensible `Default` implementation and `#[serde(default)]` so older `config.json` files deserialize cleanly without breaking.
   - Clamp numeric bounds inside `DuskpaneConfig::sanitized()` and add unit tests covering out-of-range and legacy JSON inputs.
2. **Runtime Wiring (`apps/duskpane/src/app.rs`):**
   - Apply the setting when config loads and when the Dashboard emits an update event.
   - Respect `--try` (preview mode must never write to `%APPDATA%\Duskpane\config.json` or the registry).
3. **Dashboard UI (`apps/duskpane/src/ui/dashboard.rs`):**
   - Expose the control in the appropriate tab (**Overview**, **Warmth & Dim**, **Schedule & Rules**, or **About & Safety**).
   - Verify legibility in both **Dark Obsidian** and **Light Daytime** themes and across `Clear` / `Default` / `Tinted` glass presets.
4. **Documentation (`docs/user/`):**
   - Document the new option in `docs/user/features-and-controls.md` (and `docs/user/cli-and-safety.md` if it adds a CLI flag).

---

## Working with `unsafe` Win32 Code

Workspace lints set `unsafe_code = "warn"` and `clippy::all = "warn"`:

- Keep `unsafe` blocks as small and localized as possible inside `apps/duskpane/src/platform/` and `apps/duskpane/src/ui/`.
- Check Win32 return values (`Result`, `BOOL`, `HWND`) and release handles/COM pointers deterministically via RAII wrappers (`Drop`).
- Never leave global hooks, hotkeys, or topmost overlays orphaned on exit.

---

## Manual QA Checklist

Before submitting a PR that touches UI, dimming, or platform behavior, verify:

- [ ] **Themes:** Both Dark Obsidian and Light Daytime render with crisp contrast and readable button labels.
- [ ] **Auto-hide taskbar:** Enabling dimming/warmth does not block the Windows 11 auto-hide taskbar from sliding out.
- [ ] **Manual break & DND:** Clicking **Take Break Now** starts a break even if Windows Focus Assist / DND is enabled.
- [ ] **Panic restore:** Pressing `Ctrl+Alt+Shift+Esc` immediately clears all overlays and enters Safe Mode.
- [ ] **Tray hide & wake-up:** Closing the Dashboard hides to tray; left-clicking the tray or re-running `duskpane.exe` restores the Dashboard.
- [ ] **Accessibility:** Toggle Windows *Transparency effects* and *Animation effects* off to confirm clean fallbacks.
- [ ] **Verification suite:** `cargo fmt --check`, `cargo check --workspace`, `cargo clippy --all-targets -- -D warnings`, and `cargo test --workspace` all pass cleanly.
