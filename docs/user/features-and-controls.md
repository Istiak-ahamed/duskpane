# Features & Controls

This guide explains every eye-care, dimming, circadian, and accessibility feature in Duskpane.

---

## Break Cadence Profiles

Traditional 20-20-20 tools assume you have a 20-foot window to look out of. Many desks face a wall in a small room. Duskpane defaults to a **Small-Room Eyes-Closed** cadence instead.

| Profile | Work Interval | Break Duration | Heads-Up | Snooze | Best For |
| --- | :---: | :---: | :---: | :---: | --- |
| **Small-Room Eyes-Closed** *(default)* | 20 min | 25 sec | 15 sec | 3 min (max 2) | Wall-facing desks & small rooms |
| **Classic 20-20-20** | 20 min | 20 sec | 10 sec | 3 min (max 2) | Rooms with a distant window view |
| **Deep Focus** | 45 min | 60 sec | 20 sec | 5 min (max 2) | Long coding or design blocks |
| **Custom** | Configurable | Configurable | Configurable | Configurable | Tailored intervals via `config.json` |

### Break Lifecycle
1. **Heads-Up Pill:** A compact, non-intrusive pill appears near the top edge before a break starts, letting you **Take Now**, **Snooze**, or **Skip**.
2. **Eyes-Closed Break Overlay:** A calm translucent overlay dims the workspace with a gentle 6-second breathing ring so you can rest your eyes without a jarring lockout.
3. **Cooldown:** A short grace period (`5–10s`) prevents accidental re-triggering right after a break finishes.

---

## HDR-Safe Dimming & Color Warmth

Duskpane **never** uses `SetDeviceGammaRamp` as its default dimming mechanism. Legacy gamma LUT hacks break Windows 11 HDR tone mapping, cause color banding, and can leave displays stuck tinted if an app crashes.

Instead, Duskpane uses a click-through, HDR-safe software overlay paired with optional hardware DDC/CI brightness control:

- **Dimming Intensity (`0%–78%`):** Softly attenuates screen luminance. Clamped at `78%` (`MAX_SAFE_DIM_OPACITY`) so the desktop can never become completely black or unusable.
- **Color Temperature (`2700K–6500K`):** Shifts display warmth from crisp daylight (`6500K`) to late-night amber (`2700K`). Built-in presets include **Daylight (6500K)**, **Evening (4200K)**, **Warm (3400K)**, and **Night (2700K)**.
- **Auto-Hide Taskbar Safe:** Duskpane queries Windows taskbar state (`SHAppBarMessage`) and leaves a hover clearance strip along the auto-hide taskbar edge so your taskbar always slides out reliably.

---

## 24-Hour Circadian Curve

When **Circadian Auto-Curve** is enabled in **Warmth & Dim**:

- Duskpane smoothly interpolates color temperature and dim intensity across the 24-hour clock based on your local system time.
- During daytime hours, warmth stays neutral (`6500K`) with zero dimming.
- As evening approaches, warmth transitions gradually toward your night target without sudden jarring color jumps.
- The **24h Circadian Curve** chart in the Dashboard previews the full curve and marks your current time.

---

## DDC/CI Hardware Brightness & Anti-PWM Floor

Many monitors use Pulse-Width Modulation (PWM) to dim their LED backlight below ~30–35% brightness, which can cause invisible high-frequency flicker and eye strain.

When **DDC/CI Hardware Brightness** is enabled:

1. Duskpane communicates with DDC/CI-capable external monitors via Win32 `dxva2.dll`.
2. It enforces an **Anti-PWM Backlight Floor** (configurable from **`35%` to `100%`**, default `40%`).
3. Hardware backlight handles dimming down to your chosen floor; any additional dimming requested below that floor is smoothly handed off to the software overlay—keeping your monitor hardware out of the flicker zone.

> **Note:** Built-in laptop panels (eDP) typically do not expose external DDC/CI controls. On laptops, Duskpane automatically falls back to its HDR-safe software overlay without error.

---

## Smart Pause

Duskpane stays out of your way when interruptions would be disruptive:

- **Fullscreen & Presentations (`pause_on_fullscreen: true`):** Uses `SHQueryUserNotificationState` to pause automatically during fullscreen games, video playback, and presentations.
- **Focus Assist / Do Not Disturb (`pause_on_dnd: false`):** Opt-in by default because many Windows 11 users leave Focus Assist enabled all day. Even when enabled, **manually triggered breaks** (`Take Break Now`) are never cancelled by DND.
- **Idle & Lock Reset (`idle_reset_secs: 180`):** If you step away from your desk for 3 minutes or lock Windows (`Win+L`), the work timer resets cleanly so you return to a fresh cycle.

---

## Visual Themes, Glass & Accessibility

### Themes & Glass Presets
- **Themes:** Switch between **Dark Obsidian** (`#0d0d0f`) and **Light Daytime** (`#f5f5f7`).
- **Glass Translucency:** Choose **Clear**, **Default**, or **Tinted** surface density.

### Automatic Windows Accessibility Overrides
Duskpane reads your Windows 11 accessibility settings and adapts automatically:

| Windows Setting | Duskpane Behavior |
| --- | --- |
| **Transparency effects: Off** | Switches surfaces to clean, high-clarity opaque fills |
| **Contrast themes (High Contrast)** | Applies crisp high-contrast borders and legible foreground colors |
| **Animation effects: Off** | Disables spring transitions in favor of instant state switches |

---

## Startup, Config Backup & Updates

- **Start with Windows:** Writes a per-user entry to `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` launching `duskpane.exe --minimized`.
- **Import / Export Config:** Export your current settings to a JSON file on your Desktop or import a saved profile at any time from **Schedule & Rules**.
- **Opt-In Update Check:** Duskpane never phones home in the background. Clicking **Check for Updates** in **About & Safety** performs a single read-only HTTPS request to the GitHub Releases API to check if a newer release is available.
