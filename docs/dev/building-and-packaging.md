# Building & Packaging

This guide covers setting up a local Windows development environment, running the full verification suite, and packaging release artifacts.

---

## Prerequisites

1. **Rust Toolchain (`>= 1.80`, `stable-x86_64-pc-windows-msvc`):**
   ```powershell
   rustup toolchain install stable-x86_64-pc-windows-msvc
   rustup component add rustfmt clippy
   ```
2. **Visual Studio Build Tools (C++ workload + Windows 11 SDK):** Required by the `msvc` linker and Win32 import libraries.
3. **Inno Setup 7 (Optional, for installer builds):** Install Inno Setup 7 (`ISCC.exe`) if you want to build `Duskpane-Setup.exe`.

---

## Clone & Verify

```powershell
git clone https://github.com/Istiak-ahamed/duskpane.git
cd duskpane
```

Run the standard four-step verification suite before pushing or opening a PR:

```powershell
cargo fmt --check
cargo check --workspace
cargo clippy --all-targets -- -D warnings
cargo test --workspace
```

---

## Running Locally

```powershell
# Launch debug build (attaches console logs automatically)
cargo run -p duskpane

# Safe 60-second sandboxed preview (no %APPDATA% writes)
cargo run -p duskpane -- --try

# Launch in Safe Mode (all overlays disabled)
cargo run -p duskpane -- --safe-mode

# Launch minimized to the system tray
cargo run -p duskpane -- --minimized

# Dump default JSON schema
cargo run -p duskpane -- --dump-default-config
```

> **Tip:** In release builds (`windows_subsystem = "windows"`), `apps/duskpane` is a pure GUI binary with no flashing console window on startup.

---

## Packaging a Release Build

Use `scripts/package-release.ps1` to compile the optimized release binary, build `Duskpane-Setup.exe` (when Inno Setup `ISCC.exe` is detected), and generate `SHA256SUMS.txt` in `dist/`:

```powershell
.\scripts\package-release.ps1 -Version 0.6.0
```

Outputs in `dist/` (gitignored):
- `dist/duskpane.exe` — Optimized standalone portable executable
- `dist/Duskpane-Setup.exe` — Per-user Inno Setup 7 installer (`installer/duskpane.iss`)
- `dist/SHA256SUMS.txt` — Lowercase SHA-256 checksums for all generated artifacts

### Release Profile Settings

Defined in workspace `Cargo.toml`:

```toml
[profile.release]
lto = "thin"
codegen-units = 1
opt-level = 3
strip = "debuginfo"
```

---

## CI & Release Workflows

- **`.github/workflows/ci.yml`:** Runs `cargo fmt --check`, `cargo check --workspace`, `cargo clippy --all-targets -- -D warnings`, and `cargo test --workspace` on `windows-latest` for every push and pull request.
- **`.github/workflows/release.yml`:** Builds release artifacts and checksums when version tags (`v*`) are pushed.
