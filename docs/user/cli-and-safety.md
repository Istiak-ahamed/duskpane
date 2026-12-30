# CLI Reference, Safety & Troubleshooting

Duskpane is designed around a **panic-safe** philosophy: you should always be one keystroke or one command away from clearing every overlay and restoring your display.

---

## Global Panic Kill-Switch

Press **`Ctrl + Alt + Shift + Esc`** at any time to:

1. Immediately dismiss any active break overlay, heads-up pill, and dimming/warmth overlay.
2. Restore DDC/CI hardware monitor brightness to its prior level (if DDC/CI was active).
3. Place the scheduler into **Safe Mode** until you choose to resume.

---

## Command-Line Flags

| Flag | Description |
| --- | --- |
| `--try` | Runs a 60-second sandboxed preview with **zero disk or registry writes**. |
| `--restore` | Immediately clears overlays and restores display state, then exits. |
| `--minimized` | Starts Duskpane quietly in the system tray without opening the Dashboard window. |
| `--safe-mode` | Starts Duskpane paused with all dimming and break overlays disabled. |
| `--dump-default-config` | Prints the default JSON configuration schema to stdout and exits. |
| `--version`, `-V` | Prints the Duskpane version string and exits. |

### Examples (PowerShell)

```powershell
# Safe 60-second preview
.\duskpane.exe --try

# Emergency display restore
.\duskpane.exe --restore

# Start minimized in tray (used by Windows autostart)
.\duskpane.exe --minimized

# Inspect default configuration JSON
.\duskpane.exe --dump-default-config
```

---

## Configuration File Location

Duskpane stores user settings as human-readable JSON at:

```text
%APPDATA%\Duskpane\config.json
```

All fields are validated and clamped on load (for example, `dim_opacity` is clamped to `0.0..=0.78`, `warmth_kelvin` to `2700..=6500`, and `anti_pwm_floor_percent` to `35..=100`). If `config.json` is deleted, Duskpane regenerates clean defaults on the next launch.

### Key Configuration Sections

- `schedule` — `profile`, `work_interval_secs`, `break_duration_secs`, `heads_up_secs`, `cooldown_secs`, `snooze_duration_secs`, `max_snoozes_per_cycle`, `blink_pacing_enabled`
- `dimming` — `enabled`, `dim_opacity`, `warmth_kelvin`, `ddc_enabled`, `anti_pwm_floor_percent`
- `circadian` — `enabled`, daytime/nighttime targets and transition schedule
- `smart_pause` — `pause_on_fullscreen`, `pause_on_dnd`, `idle_reset_secs`
- `theme` — `dark_obsidian` or `light_daytime`
- `glass` — `clear`, `default`, or `tinted`

---

## Troubleshooting

### My monitor isn't responding to DDC/CI brightness changes
1. Verify **DDC/CI** is enabled in your monitor's physical On-Screen Display (OSD) menu.
2. Note that built-in laptop displays (eDP) and some USB-C/DisplayLink docks do not expose Win32 `dxva2.dll` DDC/CI controls. Duskpane automatically uses its HDR-safe software overlay on those displays.
3. If a monitor ignores brightness commands, please open an issue with your monitor model and connection type (HDMI / DisplayPort / USB-C) to help improve compatibility.

### Windows 11 HDR looks washed out or dim
- Duskpane does **not** use legacy `SetDeviceGammaRamp` gamma tables, so Windows 11 HDR tone mapping remains intact.
- If you want to verify Duskpane is not altering your display, press `Ctrl + Alt + Shift + Esc` or run `duskpane.exe --restore`.

### Auto-hide taskbar won't appear when dimming is enabled
- Duskpane automatically reserves a clearance strip along your auto-hide taskbar edge via `SHAppBarMessage`.
- If you changed your taskbar position or display scaling while Duskpane was running, toggle Warmth off and back on (or restart Duskpane) to refresh monitor bounds.

### Breaks aren't triggering during work
- Check the status pill in the Dashboard sidebar. If it shows **Paused (Fullscreen)** or **Paused (DND)**, Smart Pause is active.
- Click **Take Break Now** to verify breaks work manually (manual breaks are never blocked by DND).
- In **Schedule & Rules**, confirm **Pause on Do Not Disturb** is disabled if you keep Windows Focus Assist turned on all day.

### Resetting Duskpane completely
1. Quit Duskpane from the system tray.
2. Delete `%APPDATA%\Duskpane\config.json`.
3. Relaunch `duskpane.exe`.
