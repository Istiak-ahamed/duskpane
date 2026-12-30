//! Adaptive 5-state Windows system tray icon and context menu.

#[allow(unsafe_code)]
mod imp {
    use duskpane_compose::{Rgba, TrayIconState};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::Graphics::Gdi::{
        CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS, HGDIOBJ,
    };
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
        NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
        SetForegroundWindow, TrackPopupMenu, HICON, ICONINFO, MF_SEPARATOR, MF_STRING,
        TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_APP,
    };

    /// Custom window message fired when the user interacts with the tray icon.
    pub const WM_APP_TRAY: u32 = WM_APP + 0x20;

    pub const CMD_TAKE_BREAK: usize = 1001;
    pub const CMD_TOGGLE_WARMTH: usize = 1002;
    pub const CMD_TOGGLE_THEME: usize = 1003;
    pub const CMD_CYCLE_GLASS: usize = 1004;
    pub const CMD_TOGGLE_PAUSE: usize = 1005;
    pub const CMD_PANIC_RESET: usize = 1006;
    pub const CMD_EXIT: usize = 1007;

    const TRAY_UID: u32 = 1;

    /// Owns the shell notification icon and its synthesized per-state `HICON`.
    pub struct TrayController {
        hwnd: HWND,
        state: TrayIconState,
        icon: HICON,
        added: bool,
    }

    impl TrayController {
        pub fn new(hwnd: HWND, initial_state: TrayIconState) -> Result<Self, String> {
            let icon = synthesize_state_icon(initial_state)?;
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
            if let Ok(new_icon) = synthesize_state_icon(next) {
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
                    TPM_LEFTALIGN | TPM_BOTTOMALIGN,
                    pt.x,
                    pt.y,
                    Some(0),
                    self.hwnd,
                    None,
                );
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

    /// Synthesizes a clean 16x16 BGRA tray icon for the given [`TrayIconState`].
    fn synthesize_state_icon(state: TrayIconState) -> Result<HICON, String> {
        const SIZE: i32 = 16;
        let desc = state.descriptor();

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: u32::try_from(std::mem::size_of::<BITMAPINFOHEADER>()).unwrap_or(40),
                biWidth: SIZE,
                biHeight: -SIZE,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut core::ffi::c_void = core::ptr::null_mut();
        let hbm_color = unsafe { CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) }
            .map_err(|e| format!("CreateDIBSection failed: {e}"))?;

        if bits.is_null() {
            let _ = unsafe { DeleteObject(HGDIOBJ(hbm_color.0)) };
            return Err("DIB pixel buffer is null".to_owned());
        }

        let pixels = unsafe {
            core::slice::from_raw_parts_mut(bits.cast::<u8>(), (SIZE * SIZE * 4) as usize)
        };

        let accent = desc.accent.unwrap_or(Rgba::rgb(0xD4, 0xD4, 0xD8));
        for y in 0..SIZE {
            for x in 0..SIZE {
                let idx = ((y * SIZE + x) * 4) as usize;
                let in_box = (2..=13).contains(&x) && (2..=13).contains(&y);
                let is_corner = (x == 2 || x == 13) && (y == 2 || y == 13);
                let is_border = in_box && !is_corner && (x == 2 || x == 13 || y == 2 || y == 13);

                let is_slash = desc.slash_indicator && (x - y).abs() <= 1 && in_box;
                let is_badge =
                    desc.accent.is_some() && (10..=13).contains(&x) && (10..=13).contains(&y);

                let px = if is_slash || is_badge {
                    accent
                } else if is_border {
                    if desc.pulsing_rim {
                        accent
                    } else {
                        Rgba::new(220, 220, 228, 220)
                    }
                } else if in_box && !is_corner && !desc.hollow_outline {
                    if matches!(state, TrayIconState::NightWarmth) && (6..=9).contains(&y) {
                        Rgba::new(accent.r, accent.g, accent.b, 210)
                    } else {
                        Rgba::new(20, 20, 26, 235)
                    }
                } else {
                    Rgba::new(0, 0, 0, 0)
                };

                pixels[idx] = px.b;
                pixels[idx + 1] = px.g;
                pixels[idx + 2] = px.r;
                pixels[idx + 3] = px.a;
            }
        }

        let mask_bytes = [0u8; 32];
        let hbm_mask = unsafe { CreateBitmap(SIZE, SIZE, 1, 1, Some(mask_bytes.as_ptr().cast())) };
        let icon_info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };

        let hicon = unsafe { CreateIconIndirect(&icon_info) }
            .map_err(|e| format!("CreateIconIndirect failed: {e}"));

        let _ = unsafe { DeleteObject(HGDIOBJ(hbm_color.0)) };
        let _ = unsafe { DeleteObject(HGDIOBJ(hbm_mask.0)) };
        hicon
    }
}

pub use imp::{
    TrayController, CMD_CYCLE_GLASS, CMD_EXIT, CMD_PANIC_RESET, CMD_TAKE_BREAK, CMD_TOGGLE_PAUSE,
    CMD_TOGGLE_THEME, CMD_TOGGLE_WARMTH, WM_APP_TRAY,
};
