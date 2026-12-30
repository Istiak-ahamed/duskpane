# Duskpane Documentation

Welcome to the official documentation for **Duskpane** — a calm, HDR-safe Windows 11 eye-care utility written in pure Rust.

## User Guide

For anyone installing, configuring, or troubleshooting Duskpane on Windows 11:

- [**Getting Started**](user/getting-started.md) — Installing (`Duskpane-Setup.exe` vs portable `duskpane.exe`), SHA-256 verification, first-run tour, system tray states, and clean uninstallation.
- [**Features & Controls**](user/features-and-controls.md) — Small-Room Eyes-Closed rest profile, Warmth & Dimming sliders, 24-hour circadian curve, DDC/CI Anti-PWM floor, Smart Pause, themes, and Windows accessibility overrides.
- [**CLI Reference, Safety & Troubleshooting**](user/cli-and-safety.md) — Command-line flags (`--try`, `--restore`, `--minimized`, `--safe-mode`), global panic kill-switch (`Ctrl+Alt+Shift+Esc`), configuration file reference, and display/HDR troubleshooting.

## Developer Guide

For contributors building Duskpane from source, debugging Win32/Direct2D visuals, or extending the OS-agnostic core:

- [**Architecture Overview**](dev/architecture.md) — Workspace crate boundaries, `BreakScheduler` state machine, HDR-safe dual dimming & Anti-PWM splitter, Win32/DirectComposition rendering pipeline, and performance budgets.
- [**Building & Packaging**](dev/building-and-packaging.md) — Toolchain prerequisites, verification commands, Inno Setup 7 installer builds, SHA-256 generation, and CI workflows.
- [**Contributor Guide**](dev/contributing-guide.md) — Adding settings end-to-end, keeping `crates/core` OS-agnostic, `unsafe` Win32 guidelines, and the manual QA checklist.

## Project Policies

- [Contributing Overview](../CONTRIBUTING.md)
- [Changelog](../CHANGELOG.md)
- [Security Policy](../SECURITY.md)
- [Code of Conduct](../CODE_OF_CONDUCT.md)
- [Third-Party Notices](../THIRD_PARTY_NOTICES.md)
