# Contributing to Duskpane

Thank you for helping make Duskpane a calm, fast, and reliable open-source eye-care utility for Windows 11!

For deeper technical details, see the Developer Guide in [`docs/dev/`](docs/README.md):
- [Architecture Overview](docs/dev/architecture.md)
- [Building & Packaging](docs/dev/building-and-packaging.md)
- [Contributor Guide](docs/dev/contributing-guide.md)

## Quick Start

1. **Fork & clone** the repository:
   ```powershell
   git clone https://github.com/<your-username>/duskpane.git
   cd duskpane
   ```
2. **Create a focused branch** from `main`:
   ```powershell
   git checkout -b fix/short-description
   # or: feat/short-description, docs/short-description
   ```
3. **Run the verification suite** before opening a pull request:
   ```powershell
   cargo fmt --check
   cargo check --workspace
   cargo clippy --all-targets -- -D warnings
   cargo test --workspace
   ```

## Architecture & Coding Rules

- Keep **`crates/core` 100% OS-agnostic** (zero Windows imports) so future native macOS/iOS apps can share scheduling, configuration, and circadian math.
- **Never default to `SetDeviceGammaRamp`** for dimming — it conflicts with Windows 11 HDR and can leave monitors tinted on crash.
- Always preserve the **panic kill-switch hotkey** (`Ctrl+Alt+Shift+Esc`) and the **`--restore`** safety flag.
- **Zero telemetry, zero cloud accounts** — never add analytics SDKs or background network calls.
- Prefer **minimal `windows` feature flags** in `apps/duskpane/Cargo.toml` to keep build times fast and binary size small.

## Great Areas to Contribute

- **Monitor & HDR Compatibility:** Test DDC/CI brightness + Anti-PWM clamping across IPS, OLED, VA, and ultrawide displays and share findings in an issue.
- **Good First Issues:** Browse [`good first issue`](https://github.com/Istiak-ahamed/duskpane/issues?q=is%3Aopen+label%3A%22good+first+issue%22) tasks for small, self-contained PRs.
- **Accessibility:** Test with Windows *Reduce Transparency*, *Increase Contrast*, and *Reduced Motion* enabled.
- **Documentation & Packaging:** Improve guides, troubleshooting tips, or installer polish.

## Pull Request Checklist

- Keep changes scoped to one logical fix, feature, or doc update.
- Link related issues using `Closes #<number>` when applicable.
- Attach a screenshot or short clip if you changed UI layout, glass materials, or animations.
- Confirm `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test --workspace` pass.

## Licensing

By contributing:
- Changes under `apps/duskpane/` are licensed under **GPL-3.0-or-later**.
- Changes under `crates/core/`, `crates/motion/`, or `crates/compose/` are dual-licensed under **MIT OR Apache-2.0**.

See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) for community expectations.
