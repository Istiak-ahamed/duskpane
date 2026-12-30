//! Adaptive 5-state Windows system tray icon and context menu.
//!
//! Embeds crisp multi-size `.ico` assets for every state and fixes classic Win32
//! `TrackPopupMenu` dismissal via `WM_NULL` (KB135788).

#[allow(unsafe_code)]
mod imp {
    use duskpane_compose::TrayIconState;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
        NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, DestroyIcon, DestroyMenu,
        GetCursorPos, GetSystemMetrics, LookupIconIdFromDirectoryEx, PostMessageW,
        SetForegroundWindow, SetMenuDefaultItem, TrackPopupMenu, HICON, LR_DEFAULTCOLOR,
        MF_SEPARATOR, MF_STRING, SM_CXSMICON, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON,
        WM_APP, WM_NULL,
    };

    const ICO_APP: &[u8] = include_bytes!("../../../assets/icon/duskpane.ico");
    const ICO_ACTIVE: &[u8] = include_bytes!("../../../assets/icon/tray-active.ico");
    const ICO_PAUSED: &[u8] = include_bytes!("../../../assets/icon/tray-paused.ico");
    const ICO_NIGHT: &[u8] = include_bytes!("../../../assets/icon/tray-night.ico");
    const ICO_BREAK: &[u8] = include_bytes!("../../../assets/icon/tray-break.ico");
    const ICO_SAFE: &[u8] = include_bytes!("../../../assets/icon/tray-safe.ico");

    /// Custom window message fired when the user interacts with the tray icon.
    pub const WM_APP_TRAY: u32 = WM_APP + 0x20;

    pub const CMD_OPEN_DASHBOARD: usize = 1000;
    pub const CMD_TAKE_BREAK: usize = 1001;
    pub const CMD_TOGGLE_WARMTH: usize = 1002;
    pub const CMD_TOGGLE_THEME: usize = 1003;
    pub const CMD_CYCLE_GLASS: usize = 1004;
    pub const CMD_TOGGLE_PAUSE: usize = 1005;
    pub const CMD_PANIC_RESET: usize = 1006;
    pub const CMD_EXIT: usize = 1007;

    const TRAY_UID: u32 = 1;

    /// Owns the shell notification icon and its per-state `HICON`.
    pub struct TrayController {
        hwnd: HWND,
        state: TrayIconState,
        icon: HICON,
        added: bool,
    }

    impl TrayController {
        pub fn new(hwnd: HWND, initial_state: TrayIconState) -> Result<Self, String> {
            let icon = load_state_icon(initial_state)?;
            let mut ctrl = Self {
                hwnd,
                state: initial_state,
                icon,
                added: false,
            };
            ctrl.push_shell_icon(NIM_ADD)?;
            ctrl.added = true;
            Ok(ctrl)
        }

        pub fn set_state(&mut self, next: TrayIconState) {
            if self.state == next {
                return;
            }
            if let Ok(new_icon) = load_state_icon(next) {
                let old = self.icon;
                self.icon = new_icon;
                self.state = next;
                let _ = self.push_shell_icon(NIM_MODIFY);
                let _ = unsafe { DestroyIcon(old) };
            }
        }

        /// Displays the right-click tray menu at the current cursor position.
        pub fn show_context_menu(
            &self,
            is_paused: bool,
            warmth_enabled: bool,
            is_light_theme: bool,
            glass_label: &str,
        ) {
            unsafe {
                let Ok(menu) = CreatePopupMenu() else {
                    return;
                };

                let _ = AppendMenuW(
                    menu,
                    MF_STRING,
                    CMD_OPEN_DASHBOARD,
                    w!("Open Duskpane Dashboard"),
                );
                let _ = SetMenuDefaultItem(menu, CMD_OPEN_DASHBOARD as u32, 0);
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

                let _ = AppendMenuW(
                    menu,
                    MF_STRING,
                    CMD_TAKE_BREAK,
                    w!("Take Eyes-Closed Break"),
                );
                let warmth_label: PCWSTR = if warmth_enabled {
                    w!("Disable Night Warmth")
                } else {
                    w!("Enable Night Warmth")
                };
                let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_WARMTH, warmth_label);

                let theme_label: PCWSTR = if is_light_theme {
                    w!("Switch to Dark Obsidian Glass")
                } else {
                    w!("Switch to Light Daytime Glass")
                };
                let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_THEME, theme_label);

                let glass_wide: Vec<u16> = format!("Glass Material: {glass_label}\0")
                    .encode_utf16()
                    .collect();
                let _ = AppendMenuW(
                    menu,
                    MF_STRING,
                    CMD_CYCLE_GLASS,
                    PCWSTR(glass_wide.as_ptr()),
                );

                let pause_label: PCWSTR = if is_paused {
                    w!("Resume Duskpane")
                } else {
                    w!("Pause Duskpane")
                };
                let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_PAUSE, pause_label);

                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                let _ = AppendMenuW(
                    menu,
                    MF_STRING,
                    CMD_PANIC_RESET,
                    w!("Safe / Restore Mode (Panic Reset)"),
                );
                let _ = AppendMenuW(menu, MF_STRING, CMD_EXIT, w!("Exit Duskpane"));

                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                let _ = SetForegroundWindow(self.hwnd);
                let _ = TrackPopupMenu(
                    menu,
                    TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
                    pt.x,
                    pt.y,
                    Some(0),
                    self.hwnd,
                    None,
                );
                // Required by Win32 shell documentation so the popup menu dismisses cleanly.
                let _ = PostMessageW(Some(self.hwnd), WM_NULL, WPARAM(0), LPARAM(0));
                let _ = DestroyMenu(menu);
            }
        }

        fn push_shell_icon(
            &self,
            action: windows::Win32::UI::Shell::NOTIFY_ICON_MESSAGE,
        ) -> Result<(), String> {
            let desc = self.state.descriptor();
            let mut tip = [0u16; 128];
            for (dst, src) in tip.iter_mut().zip(desc.tooltip.encode_utf16()) {
                *dst = src;
            }

            let data = NOTIFYICONDATAW {
                cbSize: u32::try_from(std::mem::size_of::<NOTIFYICONDATAW>()).unwrap_or(0),
                hWnd: self.hwnd,
                uID: TRAY_UID,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: WM_APP_TRAY,
                hIcon: self.icon,
                szTip: tip,
                ..Default::default()
            };

            let ok = unsafe { Shell_NotifyIconW(action, &data) }.as_bool();
            if ok {
                Ok(())
            } else {
                Err("Shell_NotifyIconW failed".to_owned())
            }
        }
    }

    impl Drop for TrayController {
        fn drop(&mut self) {
            if self.added {
                let data = NOTIFYICONDATAW {
                    cbSize: u32::try_from(std::mem::size_of::<NOTIFYICONDATAW>()).unwrap_or(0),
                    hWnd: self.hwnd,
                    uID: TRAY_UID,
                    ..Default::default()
                };
                let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
            }
            if !self.icon.0.is_null() {
                let _ = unsafe { DestroyIcon(self.icon) };
            }
        }
    }

    /// Parses an embedded multi-size `.ico` file and creates a DPI-matched `HICON`.
    pub fn load_app_icon(target_size: i32) -> Result<HICON, String> {
        load_icon_from_bytes(ICO_APP, target_size)
    }

    fn load_state_icon(state: TrayIconState) -> Result<HICON, String> {
        let bytes = match state {
            TrayIconState::Active => ICO_ACTIVE,
            TrayIconState::Paused => ICO_PAUSED,
            TrayIconState::NightWarmth => ICO_NIGHT,
            TrayIconState::BreakDue => ICO_BREAK,
            TrayIconState::SafeMode => ICO_SAFE,
        };

        let cx = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
        load_icon_from_bytes(bytes, cx)
    }

    fn load_icon_from_bytes(bytes: &[u8], target_size: i32) -> Result<HICON, String> {
        let cx = target_size.max(16);
        let cy = cx;

        // ICO header: [reserved: u16, type: u16, count: u16] followed by 16-byte ICONDIRENTRY rows.
        if bytes.len() < 22 {
            return Err("invalid embedded ICO buffer".to_owned());
        }
        let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
        if count == 0 || bytes.len() < 6 + count * 16 {
            return Err("truncated embedded ICO directory".to_owned());
        }

        // Pick the icon image whose width is closest to the target small-icon size.
        let mut best_slice: Option<&[u8]> = None;
        let mut best_diff = i32::MAX;
        for i in 0..count {
            let entry = &bytes[6 + i * 16..6 + (i + 1) * 16];
            let w = if entry[0] == 0 {
                256
            } else {
                i32::from(entry[0])
            };
            let img_len = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
            let img_off = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
            if img_off + img_len <= bytes.len() {
                let diff = (w - cx).abs();
                if diff < best_diff {
                    best_diff = diff;
                    best_slice = Some(&bytes[img_off..img_off + img_len]);
                }
            }
        }

        let img_data = best_slice.ok_or_else(|| "no valid icon entry found".to_owned())?;
        // Keep LookupIconIdFromDirectoryEx referenced only if needed; CreateIconFromResourceEx
        // accepts raw PNG-compressed or DIB icon image bytes directly on Windows Vista+.
        let _ = LookupIconIdFromDirectoryEx;
        unsafe { CreateIconFromResourceEx(img_data, true, 0x0003_0000, cx, cy, LR_DEFAULTCOLOR) }
            .map_err(|e| format!("CreateIconFromResourceEx failed: {e}"))
    }
}

pub use imp::{
    load_app_icon, TrayController, CMD_CYCLE_GLASS, CMD_EXIT, CMD_OPEN_DASHBOARD, CMD_PANIC_RESET,
    CMD_TAKE_BREAK, CMD_TOGGLE_PAUSE, CMD_TOGGLE_THEME, CMD_TOGGLE_WARMTH, WM_APP_TRAY,
};
