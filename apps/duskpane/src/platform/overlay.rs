//! HDR-safe click-through layered software dim/warmth overlay.
//!
//! Never uses `SetDeviceGammaRamp`; respects Windows 11 auto-hide taskbar edges
//! so hovering to reveal the taskbar and system tray always works smoothly.

#[allow(unsafe_code)]
mod imp {
    use duskpane_compose::{warmth_overlay_rgba, Rgba};
    use windows::core::w;
    use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, InvalidateRect, HGDIOBJ,
        PAINTSTRUCT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Shell::{
        SHAppBarMessage, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETSTATE, ABM_GETTASKBARPOS,
        ABS_AUTOHIDE, APPBARDATA,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, GetWindowLongPtrW,
        RegisterClassExW, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindow,
        GWLP_USERDATA, HWND_TOPMOST, LWA_ALPHA, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
        SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE,
        SW_SHOWNOACTIVATE, WM_ERASEBKGND, WM_PAINT, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };

    const OVERLAY_CLASS: windows::core::PCWSTR = w!("DuskpaneDimOverlayWindow");

    /// Click-through topmost layered window applying soft amber/obsidian dimming.
    pub struct DimOverlay {
        hwnd: HWND,
        visible: bool,
        color_ref: u32,
        alpha: u8,
        last_rect: (i32, i32, i32, i32),
    }

    impl DimOverlay {
        pub fn new() -> Result<Self, String> {
            let hmodule = unsafe { GetModuleHandleW(None) }
                .map_err(|e| format!("GetModuleHandleW failed: {e}"))?;
            let hinstance: HINSTANCE = hmodule.into();

            let wc = WNDCLASSEXW {
                cbSize: u32::try_from(std::mem::size_of::<WNDCLASSEXW>()).unwrap_or(80),
                lpfnWndProc: Some(overlay_wnd_proc),
                hInstance: hinstance,
                lpszClassName: OVERLAY_CLASS,
                ..Default::default()
            };
            unsafe {
                let _ = RegisterClassExW(&wc);
            }

            let rect = taskbar_safe_virtual_rect();
            let ex_style = WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_TOPMOST
                | WS_EX_NOACTIVATE
                | WS_EX_TOOLWINDOW;

            let hwnd = unsafe {
                CreateWindowExW(
                    ex_style,
                    OVERLAY_CLASS,
                    w!("Duskpane Overlay"),
                    WS_POPUP,
                    rect.0,
                    rect.1,
                    rect.2,
                    rect.3,
                    None,
                    None,
                    Some(hinstance),
                    None,
                )
            }
            .map_err(|e| format!("CreateWindowExW overlay failed: {e}"))?;

            Ok(Self {
                hwnd,
                visible: false,
                color_ref: 0,
                alpha: 0,
                last_rect: rect,
            })
        }

        /// Applies the desired dimming and warmth state, or hides the overlay when disabled.
        pub fn apply(&mut self, enabled: bool, kelvin: u16, dim_opacity: f32) {
            if !enabled || (dim_opacity <= 0.001 && kelvin >= 6450) {
                self.hide();
                return;
            }

            let rgba = warmth_overlay_rgba(kelvin, dim_opacity);
            self.apply_rgba(rgba);
        }

        fn apply_rgba(&mut self, rgba: Rgba) {
            let color_ref =
                u32::from(rgba.r) | (u32::from(rgba.g) << 8) | (u32::from(rgba.b) << 16);
            let alpha = rgba.a;

            if color_ref != self.color_ref {
                self.color_ref = color_ref;
                unsafe {
                    SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, color_ref as isize);
                    let _ = InvalidateRect(Some(self.hwnd), None, true);
                }
            }

            if alpha != self.alpha || !self.visible {
                self.alpha = alpha;
                unsafe {
                    let _ = SetLayeredWindowAttributes(self.hwnd, COLORREF(0), alpha, LWA_ALPHA);
                }
            }

            let rect = taskbar_safe_virtual_rect();
            if rect != self.last_rect || !self.visible {
                self.last_rect = rect;
                unsafe {
                    let _ = SetWindowPos(
                        self.hwnd,
                        Some(HWND_TOPMOST),
                        rect.0,
                        rect.1,
                        rect.2,
                        rect.3,
                        SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                }
                self.visible = true;
            }
        }

        /// Immediately hides the overlay without touching hardware gamma ramps.
        pub fn hide(&mut self) {
            if self.visible {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
                self.visible = false;
            }
        }
    }

    impl Drop for DimOverlay {
        fn drop(&mut self) {
            self.hide();
            if !self.hwnd.0.is_null() {
                let _ = unsafe { DestroyWindow(self.hwnd) };
            }
        }
    }

    /// Computes the virtual screen rect inset along any auto-hide taskbar edge (and at least
    /// 1px shorter than exact full-monitor height) so Windows 11 Explorer never treats the
    /// overlay as a fullscreen app and never suppresses auto-hide taskbar hover-to-reveal.
    #[must_use]
    pub fn taskbar_safe_virtual_rect() -> (i32, i32, i32, i32) {
        let mut x = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
        let mut y = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
        let mut w = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) }.max(2);
        let mut h = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) }.max(2);

        let mut abd = APPBARDATA {
            cbSize: u32::try_from(std::mem::size_of::<APPBARDATA>()).unwrap_or(48),
            ..Default::default()
        };
        let state = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut abd) };
        let autohide = (state & (ABS_AUTOHIDE as usize)) != 0;

        if autohide {
            let mut pos = APPBARDATA {
                cbSize: u32::try_from(std::mem::size_of::<APPBARDATA>()).unwrap_or(48),
                ..Default::default()
            };
            let got_pos = unsafe { SHAppBarMessage(ABM_GETTASKBARPOS, &mut pos) } != 0;
            let clearance = 4;
            if got_pos {
                match pos.uEdge {
                    ABE_TOP => {
                        y += clearance;
                        h = (h - clearance).max(1);
                    }
                    ABE_LEFT => {
                        x += clearance;
                        w = (w - clearance).max(1);
                    }
                    ABE_RIGHT => {
                        w = (w - clearance).max(1);
                    }
                    _ => {
                        h = (h - clearance).max(1);
                    }
                }
            } else {
                h = (h - clearance).max(1);
            }
        } else {
            // Leave 1px off full monitor height so Explorer never classifies the overlay
            // as an exclusive fullscreen window.
            h = (h - 1).max(1);
        }

        (x, y, w, h)
    }

    unsafe extern "system" fn overlay_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let color_ref = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as u32;
                let brush = CreateSolidBrush(COLORREF(color_ref));
                let rect = RECT {
                    left: ps.rcPaint.left,
                    top: ps.rcPaint.top,
                    right: ps.rcPaint.right,
                    bottom: ps.rcPaint.bottom,
                };
                let _ = FillRect(hdc, &rect, brush);
                let _ = DeleteObject(HGDIOBJ(brush.0));
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

pub use imp::{taskbar_safe_virtual_rect, DimOverlay};
