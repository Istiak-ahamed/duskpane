# Contributing to Duskpane

Thank you for your interest in contributing to Duskpane.

## Development Workflow

1. Fork the repository and create a feature branch from `main`.
2. Keep `crates/core` free of Windows-specific dependencies so scheduling and config logic remain portable.
3. Run the verification suite before opening a pull request:

```powershell
cargo fmt --check
cargo check --workspace
cargo clippy --all-targets -- -D warnings
cargo test --workspace
```

4. Keep pull requests focused on a single feature, fix, or documentation improvement.

## Licensing

By contributing:
- Changes under `apps/duskpane/` are licensed under **GPL-3.0-or-later**.
- Changes under `crates/core/`, `crates/motion/`, or `crates/compose/` are dual-licensed under **MIT OR Apache-2.0**.
