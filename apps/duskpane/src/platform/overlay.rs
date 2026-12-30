//! HDR-safe click-through layered software dim/warmth overlay.
//!
//! Never uses `SetDeviceGammaRamp`; spans the entire virtual desktop across
//! multi-monitor setups and cleanly hides/destroys itself on drop.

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

            let (x, y, w, h) = virtual_screen_rect();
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
                    x,
                    y,
                    w,
                    h,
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
            })
        }

        /// Applies the desired dimming and warmth state, or hides the overlay when disabled.
        pub fn apply(&mut self, enabled: bool, kelvin: u16, dim_opacity: f32) {
            if !enabled || dim_opacity <= 0.001 && kelvin >= 6450 {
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

            let (x, y, w, h) = virtual_screen_rect();
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    x,
                    y,
                    w,
                    h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.visible = true;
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

    fn virtual_screen_rect() -> (i32, i32, i32, i32) {
        unsafe {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1),
                GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1),
            )
        }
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

pub use imp::DimOverlay;
