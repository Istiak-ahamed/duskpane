# Getting Started

Duskpane is a lightweight, native Windows 11 eye-care utility with zero Electron/WebView overhead and zero telemetry.

## System Requirements

- **OS:** Windows 11 (64-bit, `x86_64`)
- **Graphics:** DirectX 11 / Direct2D 1.1 compatible GPU (standard on all Windows 11 devices)
- **Permissions:** No administrator privileges required (per-user install & `HKCU` autostart)

---

## Installation

Download the latest release from [GitHub Releases](https://github.com/Istiak-ahamed/duskpane/releases/latest). Two distribution formats are provided:

### Option 1: Per-User Installer (Recommended)
1. Download `Duskpane-Setup.exe`.
2. Run the installer. It installs to `%LOCALAPPDATA%\Programs\Duskpane` without requiring a UAC administrator prompt.
3. Optionally enable **Launch Duskpane when Windows starts** during setup.

### Option 2: Standalone Portable Binary
1. Download `duskpane.exe`.
2. Place it in any folder (for example `C:\Tools\Duskpane\duskpane.exe`) and run it directly.
3. Settings are stored in `%APPDATA%\Duskpane\config.json` (unless launched with `--try`).

### Verifying Downloads (SHA-256)

Every release includes `SHA256SUMS.txt`. Verify your download in PowerShell before running it:

```powershell
Get-FileHash .\Duskpane-Setup.exe, .\duskpane.exe -Algorithm SHA256
```

Compare the output hashes against `SHA256SUMS.txt` from the same release.

> **Windows SmartScreen note:** Early community builds are unsigned while open-source code signing is pending. If Windows SmartScreen displays a warning, verify the SHA-256 checksum against the GitHub Release, then click **More info → Run anyway**.

---

## Try Before Committing (`--try`)

Want to test Duskpane without writing any files to `%APPDATA%` or touching the registry?

```powershell
.\duskpane.exe --try
```

`--try` runs a 60-second sandboxed preview and exits cleanly with zero disk or registry changes.

---

## First-Run Tour

1. **Dashboard Window:** Launching `duskpane.exe` opens the native Duskpane Dashboard.
   - **Overview:** Live countdown ring, quick break actions (**Take Break Now**, **Preview Pill**, **Pause**), Warmth status, and Instant Safe Restore.
   - **Warmth & Dim:** Live **Dimming Intensity** (`0%–78%`) and **Color Temperature** (`2700K–6500K`) sliders, presets, 24-hour circadian curve toggle, and DDC/CI Anti-PWM backlight floor.
   - **Schedule & Rules:** Break cadence presets, Smart Pause toggles, Windows startup toggle, and Desktop JSON config import/export.
   - **About & Safety:** Version info, opt-in **Check for Updates**, panic hotkey reminder, and license details.
2. **Closing the Dashboard:** Clicking the window close button (`×`) hides Duskpane to the system tray so break timers and warmth stay active. Use **Quit Duskpane** in the tray menu to exit completely.
3. **Single-Instance Wake-Up:** Running `duskpane.exe` again while it is already running focuses the existing Dashboard window instead of launching a duplicate process.

---

## Adaptive System Tray

Duskpane sits in the Windows 11 notification area with an adaptive icon that reflects the current eye-care state:

| State | Meaning |
| --- | --- |
| **Active / Protecting** | Work timer is running normally |
| **Heads-Up** | A rest break is approaching (countdown pill visible) |
| **Break Active** | Eyes-closed rest overlay is currently active |
| **Paused** | Manually paused or auto-paused (fullscreen app, idle, or DND) |
| **Safe Mode** | Started in or restored to Safe Mode (all overlays cleared) |

- **Left-click** the tray icon to open or focus the Dashboard.
- **Right-click** the tray icon for quick actions (Take Break Now, Pause/Resume, Warmth toggle, Safe Restore, Quit).

---

## Clean Uninstallation

- **Installer version:** Open **Settings → Apps → Installed apps → Duskpane → Uninstall**.
- **Portable version:** Quit Duskpane from the tray menu, delete `duskpane.exe`, and optionally remove `%APPDATA%\Duskpane\`.
- If you enabled autostart, disable **Start with Windows** in **Schedule & Rules** before deleting the portable executable (or remove the `Duskpane` entry under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`).
