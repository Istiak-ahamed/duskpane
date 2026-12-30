//! Native Windows 11 Liquid Glass Dashboard & First-Run Onboarding window.
//!
//! Built with Direct2D1 + DirectWrite + DWM Acrylic backdrop (zero WebView).
//! Provides interactive dimming intensity and Kelvin sliders, live circular break
//! countdown, profile & smart-pause controls, Dark Obsidian / Light Daytime switching,
//! and a calm first-run onboarding guide.

#[allow(unsafe_code)]
mod imp {
    use std::f32::consts::PI;

    use duskpane_compose::{
        resolve_glass_spec, AccessibilityFlags, GlassMaterial, Rgba, ThemeMode, ThemePalette,
        RADIUS_BUTTON, RADIUS_CARD, RADIUS_PILL,
    };
    use duskpane_core::{
        sample_24h_curve, split_dimming_with_anti_pwm, BreakPhase, DuskpaneConfig, GlassPreset,
        PauseReason, ProfilePreset, ScreenScoreSummary, ThemePreset,
    };
    use windows::core::{w, Interface};
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Direct2D::Common::{
        D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
        D2D_RECT_F, D2D_SIZE_U,
    };
    use windows::Win32::Graphics::Direct2D::{
        D2D1CreateFactory, ID2D1BitmapBrush, ID2D1Brush, ID2D1Factory1, ID2D1HwndRenderTarget,
        ID2D1RadialGradientBrush, ID2D1RenderTarget, ID2D1SolidColorBrush,
        D2D1_BITMAP_BRUSH_PROPERTIES, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
        D2D1_BITMAP_PROPERTIES, D2D1_BRUSH_PROPERTIES, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE,
        D2D1_EXTEND_MODE_CLAMP, D2D1_EXTEND_MODE_WRAP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
        D2D1_GAMMA_2_2, D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
        D2D1_PRESENT_OPTIONS_NONE, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES,
        D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_ROUNDED_RECT,
    };
    use windows::Win32::Graphics::DirectWrite::{
        DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout,
        DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
        DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
        DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
        DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_RANGE,
    };
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, EndPaint, GetMonitorInfoW, InvalidateRect, MonitorFromWindow, MONITORINFO,
        MONITOR_DEFAULTTONEAREST, PAINTSTRUCT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, GetClientRect,
        GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, IsWindowVisible, LoadCursorW,
        PostMessageW, RegisterClassExW, SendMessageW, SetCursor, SetForegroundWindow,
        SetWindowLongPtrW, SetWindowPos, ShowWindow, CS_DBLCLKS, GWLP_USERDATA, HICON, HTCAPTION,
        ICON_BIG, ICON_SMALL, IDC_ARROW, IDC_HAND, SM_CXICON, SM_CXSCREEN, SM_CXSMICON,
        SM_CYSCREEN, SWP_NOZORDER, SW_HIDE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, WINDOW_EX_STYLE,
        WM_APP, WM_CLOSE, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
        WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCLBUTTONDOWN, WM_PAINT, WM_SETCURSOR, WM_SETICON, WM_SIZE,
        WNDCLASSEXW, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
    };
    use windows_numerics::Vector2 as D2D_POINT_2F;

    use crate::tray::load_app_icon;
    use crate::ui::dcomp::{configure_dwm_glass, to_d2d_color, window_dpi};

    const DASHBOARD_CLASS: windows::core::PCWSTR = w!("DuskpaneDashboardWindow");

    /// Custom message posted from Dashboard controls to the main controller window.
    pub const WM_APP_DASHBOARD_ACTION: u32 = WM_APP + 0x23;

    pub const DASH_TAKE_BREAK: usize = 1;
    pub const DASH_PREVIEW_PILL: usize = 2;
    pub const DASH_TOGGLE_PAUSE: usize = 3;
    pub const DASH_TOGGLE_WARMTH: usize = 4;
    pub const DASH_SET_DIM_PERCENT: usize = 5;
    pub const DASH_SET_KELVIN: usize = 6;
    pub const DASH_TOGGLE_THEME: usize = 7;
    pub const DASH_CYCLE_GLASS: usize = 8;
    pub const DASH_SET_PROFILE: usize = 9;
    pub const DASH_STEP_WORK_MIN: usize = 10;
    pub const DASH_STEP_BREAK_SEC: usize = 11;
    pub const DASH_STEP_HEADS_UP: usize = 12;
    pub const DASH_TOGGLE_SMART_FS: usize = 13;
    pub const DASH_TOGGLE_SMART_DND: usize = 14;
    pub const DASH_DISMISS_ONBOARDING: usize = 15;
    pub const DASH_REOPEN_ONBOARDING: usize = 16;
    pub const DASH_PANIC_RESET: usize = 17;
    pub const DASH_RESET_DEFAULTS: usize = 18;
    pub const DASH_TOGGLE_AUTOSTART: usize = 19;
    pub const DASH_EXPORT_CONFIG: usize = 20;
    pub const DASH_IMPORT_CONFIG: usize = 21;
    pub const DASH_CHECK_UPDATES: usize = 22;
    pub const DASH_TOGGLE_CIRCADIAN: usize = 23;
    pub const DASH_TOGGLE_DDC: usize = 24;
    pub const DASH_SET_PWM_FLOOR: usize = 25;

    const DASH_W_DIP: f32 = 820.0;
    const DASH_H_DIP: f32 = 614.0;
    const TITLEBAR_H_DIP: f32 = 40.0;
    const RAIL_W_DIP: f32 = 198.0;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum DashTab {
        Overview,
        WarmthDim,
        Schedule,
        AboutSafety,
    }

    #[derive(Debug, Clone, Copy)]
    enum HitKind {
        Tab(DashTab),
        Action { cmd: usize, arg: isize },
        SliderDim,
        SliderKelvin,
        SliderPwmFloor,
        WindowMinimize,
        WindowMaximize,
        WindowClose,
        WelcomeNext,
        WelcomeBack,
        WelcomeDismiss,
    }

    #[derive(Debug, Clone, Copy)]
    struct HitTarget {
        rect: D2D_RECT_F,
        kind: HitKind,
    }

    impl HitTarget {
        fn contains(&self, x: f32, y: f32) -> bool {
            x >= self.rect.left
                && x <= self.rect.right
                && y >= self.rect.top
                && y <= self.rect.bottom
        }
    }

    /// Snapshot of live Duskpane state rendered inside the Dashboard.
    #[derive(Debug, Clone)]
    pub struct DashboardModel {
        pub config: DuskpaneConfig,
        pub phase: BreakPhase,
        pub a11y: AccessibilityFlags,
        pub status_toast: Option<String>,
        pub local_minutes: u16,
        pub ddc_monitors: usize,
        pub stats: ScreenScoreSummary,
    }

    struct DashboardInner {
        owner_hwnd: HWND,
        hwnd: HWND,
        d2d_factory: ID2D1Factory1,
        dwrite: IDWriteFactory,
        rt: Option<ID2D1HwndRenderTarget>,
        grain_brush: Option<ID2D1BitmapBrush>,
        grain_light: bool,
        maximized: bool,
        normal_rect: Option<RECT>,
        show_welcome_modal: bool,
        welcome_step: u8,
        dpi: f32,
        tab: DashTab,
        model: DashboardModel,
        hits: Vec<HitTarget>,
        hovered_hit: Option<usize>,
        dragging_slider: Option<HitKind>,
        slider_dim_rect: D2D_RECT_F,
        slider_kelvin_rect: D2D_RECT_F,
        slider_pwm_rect: D2D_RECT_F,
        last_dwm_theme: Option<ThemeMode>,
        last_dwm_reduce_transparency: Option<bool>,

        fmt_brand: IDWriteTextFormat,
        fmt_h1: IDWriteTextFormat,
        fmt_h2: IDWriteTextFormat,
        fmt_body: IDWriteTextFormat,
        fmt_body_right: IDWriteTextFormat,
        fmt_btn: IDWriteTextFormat,
        fmt_btn_sm: IDWriteTextFormat,
        fmt_small: IDWriteTextFormat,
        fmt_timer: IDWriteTextFormat,
    }

    /// Owns the native Liquid Glass Dashboard window.
    pub struct DashboardWindow {
        hwnd: HWND,
        inner: *mut DashboardInner,
        icon_big: Option<HICON>,
        icon_small: Option<HICON>,
    }

    impl DashboardWindow {
        pub fn new(owner_hwnd: HWND, initial: DashboardModel) -> Result<Self, String> {
            let d2d_factory: ID2D1Factory1 =
                unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
                    .map_err(|e| format!("Dashboard D2D1CreateFactory failed: {e}"))?;
            let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }
                .map_err(|e| format!("Dashboard DWriteCreateFactory failed: {e}"))?;

            let hmodule = unsafe { GetModuleHandleW(None) }
                .map_err(|e| format!("GetModuleHandleW failed: {e}"))?;
            let hinstance: HINSTANCE = hmodule.into();

            let icon_big = load_app_icon(unsafe { GetSystemMetrics(SM_CXICON) }.max(32)).ok();
            let icon_small = load_app_icon(unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16)).ok();

            let wc = WNDCLASSEXW {
                cbSize: u32::try_from(std::mem::size_of::<WNDCLASSEXW>()).unwrap_or(80),
                style: CS_DBLCLKS,
                lpfnWndProc: Some(dashboard_wnd_proc),
                hInstance: hinstance,
                hIcon: icon_big.unwrap_or_default(),
                hIconSm: icon_small.unwrap_or_default(),
                lpszClassName: DASHBOARD_CLASS,
                ..Default::default()
            };
            unsafe {
                let _ = RegisterClassExW(&wc);
            }

            // Custom frameless window (no default Windows caption bar) with native Win11 rounded corners.
            let style = WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;
            let win_w = (DASH_W_DIP as i32).max(400);
            let win_h = (DASH_H_DIP as i32).max(340);
            let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(win_w);
            let sh = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(win_h);
            let x = (sw - win_w) / 2;
            let y = (sh - win_h) / 2;

            let hwnd = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    DASHBOARD_CLASS,
                    w!("Duskpane"),
                    style,
                    x,
                    y,
                    win_w,
                    win_h,
                    None,
                    None,
                    Some(hinstance),
                    None,
                )
            }
            .map_err(|e| format!("CreateWindowExW dashboard failed: {e}"))?;

            let dpi = window_dpi(hwnd);
            let display = w!("Segoe UI Variable Display");
            let text = w!("Segoe UI Variable Text");

            let inner = Box::into_raw(Box::new(DashboardInner {
                owner_hwnd,
                hwnd,
                d2d_factory,
                fmt_brand: make_fmt(
                    &dwrite,
                    display,
                    DWRITE_FONT_WEIGHT_SEMI_BOLD,
                    18.0,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                )?,
                fmt_h1: make_fmt(
                    &dwrite,
                    display,
                    DWRITE_FONT_WEIGHT_SEMI_BOLD,
                    22.0,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                )?,
                fmt_h2: make_fmt(
                    &dwrite,
                    display,
                    DWRITE_FONT_WEIGHT_SEMI_BOLD,
                    15.2,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                )?,
                fmt_body: make_fmt(
                    &dwrite,
                    text,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    13.4,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                )?,
                fmt_body_right: make_fmt(
                    &dwrite,
                    text,
                    DWRITE_FONT_WEIGHT_MEDIUM,
                    13.2,
                    DWRITE_TEXT_ALIGNMENT_TRAILING,
                )?,
                fmt_btn: make_fmt(
                    &dwrite,
                    text,
                    DWRITE_FONT_WEIGHT_MEDIUM,
                    13.0,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                )?,
                fmt_btn_sm: make_fmt(
                    &dwrite,
                    text,
                    DWRITE_FONT_WEIGHT_MEDIUM,
                    12.0,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                )?,
                fmt_small: make_fmt(
                    &dwrite,
                    text,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    11.8,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                )?,
                fmt_timer: make_fmt(
                    &dwrite,
                    display,
                    DWRITE_FONT_WEIGHT_SEMI_BOLD,
                    30.0,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                )?,
                dwrite,
                rt: None,
                grain_brush: None,
                grain_light: false,
                maximized: false,
                normal_rect: None,
                show_welcome_modal: false,
                welcome_step: 0,
                dpi,
                tab: DashTab::Overview,
                model: initial,
                hits: Vec::with_capacity(48),
                hovered_hit: None,
                dragging_slider: None,
                slider_dim_rect: D2D_RECT_F::default(),
                slider_kelvin_rect: D2D_RECT_F::default(),
                slider_pwm_rect: D2D_RECT_F::default(),
                last_dwm_theme: None,
                last_dwm_reduce_transparency: None,
            }));

            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, inner as isize);
                if let Some(ico) = icon_big {
                    let _ = SendMessageW(
                        hwnd,
                        WM_SETICON,
                        Some(WPARAM(ICON_BIG as usize)),
                        Some(LPARAM(ico.0 as isize)),
                    );
                }
                if let Some(ico) = icon_small {
                    let _ = SendMessageW(
                        hwnd,
                        WM_SETICON,
                        Some(WPARAM(ICON_SMALL as usize)),
                        Some(LPARAM(ico.0 as isize)),
                    );
                }
                (*inner).sync_dwm();
            }

            Ok(Self {
                hwnd,
                inner,
                icon_big,
                icon_small,
            })
        }

        /// Shows and focuses the Dashboard window.
        pub fn show(&self) {
            unsafe {
                (*self.inner).sync_dwm();
                let _ = ShowWindow(self.hwnd, SW_RESTORE);
                let _ = ShowWindow(self.hwnd, SW_SHOW);
                let _ = SetForegroundWindow(self.hwnd);
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
        }

        /// Opens the centered 3-step Welcome Guide modal immediately.
        pub fn open_welcome_guide(&self) {
            unsafe {
                (*self.inner).show_welcome_modal = true;
                (*self.inner).welcome_step = 0;
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
        }

        /// Updates the Dashboard state and triggers a crisp Direct2D redraw when visible.
        pub fn update(&self, model: DashboardModel) {
            unsafe {
                (*self.inner).model = model;
                if IsWindowVisible(self.hwnd).as_bool() {
                    (*self.inner).sync_dwm();
                    let _ = InvalidateRect(Some(self.hwnd), None, false);
                }
            }
        }
    }

    impl Drop for DashboardWindow {
        fn drop(&mut self) {
            unsafe {
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                let _ = DestroyWindow(self.hwnd);
                if !self.inner.is_null() {
                    drop(Box::from_raw(self.inner));
                    self.inner = core::ptr::null_mut();
                }
                if let Some(ico) = self.icon_big.take() {
                    let _ = DestroyIcon(ico);
                }
                if let Some(ico) = self.icon_small.take() {
                    let _ = DestroyIcon(ico);
                }
            }
        }
    }

    impl DashboardInner {
        fn theme_mode(&self) -> ThemeMode {
            match self.model.config.theme {
                ThemePreset::DarkObsidian => ThemeMode::DarkObsidian,
                ThemePreset::LightDaytime => ThemeMode::LightDaytime,
            }
        }

        fn glass_material(&self) -> GlassMaterial {
            match self.model.config.glass {
                GlassPreset::Clear => GlassMaterial::Clear,
                GlassPreset::Default => GlassMaterial::Default,
                GlassPreset::Tinted => GlassMaterial::Tinted,
            }
        }

        unsafe fn toggle_maximize(&mut self) {
            if self.maximized {
                let target = self.normal_rect.unwrap_or(RECT {
                    left: 120,
                    top: 80,
                    right: 120 + DASH_W_DIP as i32,
                    bottom: 80 + DASH_H_DIP as i32,
                });
                let _ = SetWindowPos(
                    self.hwnd,
                    None,
                    target.left,
                    target.top,
                    (target.right - target.left).max(400),
                    (target.bottom - target.top).max(340),
                    SWP_NOZORDER,
                );
                self.maximized = false;
            } else {
                let mut cur = RECT::default();
                let _ = GetWindowRect(self.hwnd, &mut cur);
                self.normal_rect = Some(cur);
                let mon = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO {
                    cbSize: u32::try_from(std::mem::size_of::<MONITORINFO>()).unwrap_or(40),
                    ..Default::default()
                };
                if GetMonitorInfoW(mon, &mut mi).as_bool() {
                    let rc = mi.rcWork;
                    let _ = SetWindowPos(
                        self.hwnd,
                        None,
                        rc.left,
                        rc.top,
                        (rc.right - rc.left).max(600),
                        (rc.bottom - rc.top).max(400),
                        SWP_NOZORDER,
                    );
                    self.maximized = true;
                }
            }
            self.last_dwm_theme = None;
            self.sync_dwm();
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }

        fn sync_dwm(&mut self) {
            let mode = self.theme_mode();
            let rt_flag = self.model.a11y.reduce_transparency;
            if self.last_dwm_theme == Some(mode)
                && self.last_dwm_reduce_transparency == Some(rt_flag)
            {
                return;
            }
            configure_dwm_glass(self.hwnd, mode, self.model.a11y, !self.maximized);
            self.last_dwm_theme = Some(mode);
            self.last_dwm_reduce_transparency = Some(rt_flag);
        }

        unsafe fn ensure_render_target(&mut self) -> Result<(), String> {
            if self.rt.is_some() {
                return Ok(());
            }
            let mut rc = RECT::default();
            let _ = GetClientRect(self.hwnd, &mut rc);
            let w = (rc.right - rc.left).max(1) as u32;
            let h = (rc.bottom - rc.top).max(1) as u32;

            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: self.dpi,
                dpiY: self.dpi,
                ..Default::default()
            };
            let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd: self.hwnd,
                pixelSize: D2D_SIZE_U {
                    width: w,
                    height: h,
                },
                presentOptions: D2D1_PRESENT_OPTIONS_NONE,
            };
            let rt = self
                .d2d_factory
                .CreateHwndRenderTarget(&rt_props, &hwnd_props)
                .map_err(|e| format!("CreateHwndRenderTarget failed: {e}"))?;
            self.rt = Some(rt);
            Ok(())
        }

        unsafe fn resize(&mut self, w_px: u32, h_px: u32) {
            self.dpi = window_dpi(self.hwnd);
            if let Some(rt) = &self.rt {
                rt.SetDpi(self.dpi, self.dpi);
                let _ = rt.Resize(&D2D_SIZE_U {
                    width: w_px.max(1),
                    height: h_px.max(1),
                });
            }
        }

        unsafe fn render(&mut self) {
            if self.ensure_render_target().is_err() {
                return;
            }
            let Some(rt) = self.rt.clone() else {
                return;
            };
            let size = rt.GetSize();
            let w = size.width.max(360.0);
            let h = size.height.max(300.0);

            self.hits.clear();
            let mode = self.theme_mode();
            let light = matches!(mode, ThemeMode::LightDaytime);
            let palette = ThemePalette::resolve(mode, self.model.a11y);
            let mut spec =
                resolve_glass_spec(mode, self.glass_material(), self.model.a11y, RADIUS_CARD);
            // Make Clear / Default / Tinted unmistakably distinct over the textured backdrop.
            if !self.model.a11y.reduce_transparency {
                let (card_alpha, rim_alpha) = match (light, self.glass_material()) {
                    (false, GlassMaterial::Clear) => (0.14, 0.28),
                    (false, GlassMaterial::Default) => (0.42, 0.16),
                    (false, GlassMaterial::Tinted) => (0.72, 0.12),
                    (true, GlassMaterial::Clear) => (0.34, 0.85),
                    (true, GlassMaterial::Default) => (0.64, 0.90),
                    (true, GlassMaterial::Tinted) => (0.86, 0.95),
                };
                spec.surface = if light {
                    Rgba::rgb(255, 255, 255).with_alpha_f32(card_alpha)
                } else {
                    Rgba::rgb(18, 18, 24).with_alpha_f32(card_alpha)
                };
                spec.stroke_specular = Rgba::rgb(255, 255, 255).with_alpha_f32(rim_alpha);
            }

            rt.BeginDraw();

            // Rich textured obsidian / daytime canvas (organic mesh orbs + frosted film grain)
            let base_canvas = if light {
                Rgba::rgb(236, 238, 244)
            } else {
                Rgba::rgb(11, 12, 16)
            };
            rt.Clear(Some(&to_d2d_color(base_canvas, 1.0)));

            let full = D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: w,
                bottom: h,
            };
            if !self.model.a11y.reduce_transparency {
                let mesh_strength: f32 = match self.glass_material() {
                    GlassMaterial::Clear => 1.15,
                    GlassMaterial::Default => 0.95,
                    GlassMaterial::Tinted => 0.65,
                };
                // Orb 1: Warm amber dusk glow top-right
                if let Ok(g1) = create_radial_glow(
                    &rt,
                    w * 0.80,
                    h * 0.16,
                    w * 0.56,
                    Rgba::rgb(0xE0, 0x90, 0x4E),
                    ((if light { 0.30 } else { 0.28 }) * mesh_strength).min(0.45),
                ) {
                    rt.FillRectangle(&full, &g1);
                }
                // Orb 2: Cool indigo/slate orb bottom-left
                if let Ok(g2) = create_radial_glow(
                    &rt,
                    w * 0.18,
                    h * 0.86,
                    w * 0.52,
                    if light {
                        Rgba::rgb(0x7C, 0xA8, 0xDF)
                    } else {
                        Rgba::rgb(0x3A, 0x52, 0x8A)
                    },
                    ((if light { 0.26 } else { 0.28 }) * mesh_strength).min(0.42),
                ) {
                    rt.FillRectangle(&full, &g2);
                }
                // Orb 3: Soft sage halo mid-center
                if let Ok(g3) = create_radial_glow(
                    &rt,
                    w * 0.52,
                    h * 0.54,
                    w * 0.42,
                    Rgba::rgb(0x52, 0xA4, 0x8B),
                    ((if light { 0.18 } else { 0.14 }) * mesh_strength).min(0.30),
                ) {
                    rt.FillRectangle(&full, &g3);
                }
                // Subtle diagonal glass light-ribbon texture across background
                let ribbon_col = if light {
                    Rgba::rgb(255, 255, 255).with_alpha_f32(0.16 * mesh_strength.min(1.0))
                } else {
                    Rgba::rgb(255, 255, 255).with_alpha_f32(0.032 * mesh_strength.min(1.0))
                };
                if let Ok(rb) = rt.CreateSolidColorBrush(&to_d2d_color(ribbon_col, 1.0), None) {
                    let step = 76.0;
                    let mut rx = -h;
                    while rx < w + h {
                        rt.DrawLine(
                            D2D_POINT_2F { x: rx, y: h },
                            D2D_POINT_2F {
                                x: rx + h * 0.65,
                                y: 0.0,
                            },
                            &rb,
                            18.0,
                            None,
                        );
                        rx += step;
                    }
                }
                // Tactile deterministic monochrome grain bitmap overlay
                if self.grain_brush.is_none() || self.grain_light != light {
                    self.grain_brush = create_dashboard_grain_brush(&rt, light).ok();
                    self.grain_light = light;
                }
                if let Some(gb) = &self.grain_brush {
                    let g_opacity = match self.glass_material() {
                        GlassMaterial::Clear => 0.055,
                        GlassMaterial::Default => 0.042,
                        GlassMaterial::Tinted => 0.028,
                    };
                    gb.SetOpacity(g_opacity);
                    rt.FillRectangle(&full, gb);
                }
            }

            // Custom Duskpane frameless title bar (drag region + Minimize, Maximize & Close pills)
            self.draw_titlebar(&rt, w, palette, light);

            // Left sidebar navigation rail (starts seamlessly under the custom title bar)
            self.draw_sidebar(&rt, TITLEBAR_H_DIP, h, palette, light);

            // Right content pane (centered up to 880 DIP when maximized)
            let avail_w = (w - RAIL_W_DIP - 40.0).max(260.0);
            let content_w = avail_w.min(880.0);
            let content_x = RAIL_W_DIP + 20.0 + (avail_w - content_w) * 0.5;
            let content_y = TITLEBAR_H_DIP + 18.0;
            match self.tab {
                DashTab::Overview => self.draw_overview(
                    &rt,
                    content_x,
                    content_y,
                    content_w,
                    h - content_y - 20.0,
                    palette,
                    spec,
                    light,
                ),
                DashTab::WarmthDim => {
                    self.draw_warmth_tab(&rt, content_x, content_y, content_w, palette, spec, light)
                }
                DashTab::Schedule => self
                    .draw_schedule_tab(&rt, content_x, content_y, content_w, palette, spec, light),
                DashTab::AboutSafety => {
                    self.draw_about_tab(&rt, content_x, content_y, content_w, palette, spec, light)
                }
            }

            // Optional transient toast feedback bottom-right
            if let Some(toast) = &self.model.status_toast {
                let tw = 260.0;
                let th = 32.0;
                let tr = D2D_RECT_F {
                    left: w - tw - 20.0,
                    top: h - th - 16.0,
                    right: w - 20.0,
                    bottom: h - 16.0,
                };
                draw_card(
                    &rt,
                    tr,
                    RADIUS_PILL.min(16.0),
                    spec.surface,
                    palette.accent_sage,
                    palette.stroke_specular,
                    light,
                );
                draw_text(
                    &rt,
                    &self.dwrite,
                    &self.fmt_btn,
                    toast,
                    tr,
                    palette.text_primary,
                );
            }

            // Centered Welcome Guide Modal (replaces hidden inline banner trigger)
            if self.show_welcome_modal {
                self.hits.clear();
                self.draw_welcome_modal(&rt, w, h, palette, light);
            }

            if rt.EndDraw(None, None).is_err() {
                self.rt = None;
                self.grain_brush = None;
            }
        }

        unsafe fn draw_titlebar(
            &mut self,
            rt: &ID2D1HwndRenderTarget,
            w: f32,
            palette: ThemePalette,
            light: bool,
        ) {
            let bar_rect = D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: w,
                bottom: TITLEBAR_H_DIP,
            };
            let bar_bg = if light {
                Rgba::rgb(255, 255, 255).with_alpha_f32(0.42)
            } else {
                Rgba::rgb(12, 12, 16).with_alpha_f32(0.54)
            };
            if let Ok(b) = rt.CreateSolidColorBrush(&to_d2d_color(bar_bg, 1.0), None) {
                rt.FillRectangle(&bar_rect, &b);
            }
            // Crisp bottom hairline divider
            let hairline = if light {
                Rgba::rgb(15, 15, 18).with_alpha_f32(0.10)
            } else {
                Rgba::rgb(255, 255, 255).with_alpha_f32(0.08)
            };
            if let Ok(div) = rt.CreateSolidColorBrush(&to_d2d_color(hairline, 1.0), None) {
                rt.DrawLine(
                    D2D_POINT_2F {
                        x: 0.0,
                        y: TITLEBAR_H_DIP,
                    },
                    D2D_POINT_2F {
                        x: w,
                        y: TITLEBAR_H_DIP,
                    },
                    &div,
                    1.0,
                    None,
                );
            }

            // Left: mini bespoke Duskpane emblem + wordmark + version pill
            let icon_rect = D2D_RECT_F {
                left: 14.0,
                top: 9.0,
                right: 36.0,
                bottom: 31.0,
            };
            draw_card(
                rt,
                icon_rect,
                6.5,
                Rgba::rgb(18, 18, 22),
                palette.stroke_specular,
                palette.stroke_specular,
                false,
            );
            if let Ok(amber) =
                rt.CreateSolidColorBrush(&to_d2d_color(palette.accent_amber, 1.0), None)
            {
                let slit = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: icon_rect.left + 4.5,
                        top: icon_rect.top + 9.5,
                        right: icon_rect.right - 4.5,
                        bottom: icon_rect.top + 12.5,
                    },
                    radiusX: 1.5,
                    radiusY: 1.5,
                };
                rt.FillRoundedRectangle(&slit, &amber);
            }

            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_brand,
                "Duskpane",
                D2D_RECT_F {
                    left: 44.0,
                    top: 0.0,
                    right: 132.0,
                    bottom: TITLEBAR_H_DIP,
                },
                palette.text_primary,
            );
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_small,
                concat!("v", env!("CARGO_PKG_VERSION"), " · Liquid Glass Eye Care"),
                D2D_RECT_F {
                    left: 126.0,
                    top: 1.0,
                    right: w - 120.0,
                    bottom: TITLEBAR_H_DIP,
                },
                palette.text_muted,
            );

            // Top-right custom glass window controls: Minimize, Maximize/Restore & Hide-to-Tray Close
            let btn_size = 26.0;
            let btn_y = (TITLEBAR_H_DIP - btn_size) * 0.5;
            let close_rect = D2D_RECT_F {
                left: w - 12.0 - btn_size,
                top: btn_y,
                right: w - 12.0,
                bottom: btn_y + btn_size,
            };
            let max_rect = D2D_RECT_F {
                left: close_rect.left - 8.0 - btn_size,
                top: btn_y,
                right: close_rect.left - 8.0,
                bottom: btn_y + btn_size,
            };
            let min_rect = D2D_RECT_F {
                left: max_rect.left - 8.0 - btn_size,
                top: btn_y,
                right: max_rect.left - 8.0,
                bottom: btn_y + btn_size,
            };

            let min_idx = self.push_hit(min_rect, HitKind::WindowMinimize);
            let max_idx = self.push_hit(max_rect, HitKind::WindowMaximize);
            let close_idx = self.push_hit(close_rect, HitKind::WindowClose);
            let min_hov = self.hovered_hit == Some(min_idx);
            let max_hov = self.hovered_hit == Some(max_idx);
            let close_hov = self.hovered_hit == Some(close_idx);

            // Minimize pill
            let min_fill = if light {
                Rgba::rgb(15, 15, 18).with_alpha_f32(if min_hov { 0.12 } else { 0.05 })
            } else {
                Rgba::rgb(255, 255, 255).with_alpha_f32(if min_hov { 0.16 } else { 0.07 })
            };
            let min_border = if light {
                Rgba::rgb(15, 15, 18).with_alpha_f32(if min_hov { 0.22 } else { 0.10 })
            } else {
                Rgba::rgb(255, 255, 255).with_alpha_f32(if min_hov { 0.30 } else { 0.12 })
            };
            draw_card(
                rt,
                min_rect,
                btn_size * 0.5,
                min_fill,
                min_border,
                palette.stroke_specular,
                light,
            );
            if let Ok(glyph) =
                rt.CreateSolidColorBrush(&to_d2d_color(palette.text_primary, 0.90), None)
            {
                let cy = (min_rect.top + min_rect.bottom) * 0.5;
                rt.DrawLine(
                    D2D_POINT_2F {
                        x: min_rect.left + 8.0,
                        y: cy,
                    },
                    D2D_POINT_2F {
                        x: min_rect.right - 8.0,
                        y: cy,
                    },
                    &glyph,
                    1.5,
                    None,
                );
            }

            // Maximize / Restore pill
            let max_fill = if light {
                Rgba::rgb(15, 15, 18).with_alpha_f32(if max_hov { 0.12 } else { 0.05 })
            } else {
                Rgba::rgb(255, 255, 255).with_alpha_f32(if max_hov { 0.16 } else { 0.07 })
            };
            let max_border = if light {
                Rgba::rgb(15, 15, 18).with_alpha_f32(if max_hov { 0.22 } else { 0.10 })
            } else {
                Rgba::rgb(255, 255, 255).with_alpha_f32(if max_hov { 0.30 } else { 0.12 })
            };
            draw_card(
                rt,
                max_rect,
                btn_size * 0.5,
                max_fill,
                max_border,
                palette.stroke_specular,
                light,
            );
            if let Ok(glyph) =
                rt.CreateSolidColorBrush(&to_d2d_color(palette.text_primary, 0.90), None)
            {
                if self.maximized {
                    // Stacked restore glyph
                    rt.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: max_rect.left + 7.5,
                                top: max_rect.top + 9.5,
                                right: max_rect.right - 9.5,
                                bottom: max_rect.bottom - 7.5,
                            },
                            radiusX: 1.5,
                            radiusY: 1.5,
                        },
                        &glyph,
                        1.3,
                        None,
                    );
                    rt.DrawLine(
                        D2D_POINT_2F {
                            x: max_rect.left + 9.5,
                            y: max_rect.top + 7.5,
                        },
                        D2D_POINT_2F {
                            x: max_rect.right - 7.5,
                            y: max_rect.top + 7.5,
                        },
                        &glyph,
                        1.3,
                        None,
                    );
                    rt.DrawLine(
                        D2D_POINT_2F {
                            x: max_rect.right - 7.5,
                            y: max_rect.top + 7.5,
                        },
                        D2D_POINT_2F {
                            x: max_rect.right - 7.5,
                            y: max_rect.bottom - 9.5,
                        },
                        &glyph,
                        1.3,
                        None,
                    );
                } else {
                    rt.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: max_rect.left + 8.5,
                                top: max_rect.top + 8.5,
                                right: max_rect.right - 8.5,
                                bottom: max_rect.bottom - 8.5,
                            },
                            radiusX: 1.5,
                            radiusY: 1.5,
                        },
                        &glyph,
                        1.4,
                        None,
                    );
                }
            }

            // Close (Hide to Tray) pill
            let close_fill = if close_hov {
                Rgba::rgb(220, 68, 68).with_alpha_f32(0.86)
            } else if light {
                Rgba::rgb(15, 15, 18).with_alpha_f32(0.05)
            } else {
                Rgba::rgb(255, 255, 255).with_alpha_f32(0.07)
            };
            let close_border = if close_hov {
                Rgba::rgb(255, 130, 130).with_alpha_f32(0.85)
            } else if light {
                Rgba::rgb(15, 15, 18).with_alpha_f32(0.10)
            } else {
                Rgba::rgb(255, 255, 255).with_alpha_f32(0.12)
            };
            draw_card(
                rt,
                close_rect,
                btn_size * 0.5,
                close_fill,
                close_border,
                palette.stroke_specular,
                light,
            );
            let close_glyph_color = if close_hov {
                Rgba::rgb(255, 255, 255)
            } else {
                palette.text_primary
            };
            if let Ok(glyph) =
                rt.CreateSolidColorBrush(&to_d2d_color(close_glyph_color, 0.92), None)
            {
                let pad = 8.5;
                rt.DrawLine(
                    D2D_POINT_2F {
                        x: close_rect.left + pad,
                        y: close_rect.top + pad,
                    },
                    D2D_POINT_2F {
                        x: close_rect.right - pad,
                        y: close_rect.bottom - pad,
                    },
                    &glyph,
                    1.5,
                    None,
                );
                rt.DrawLine(
                    D2D_POINT_2F {
                        x: close_rect.right - pad,
                        y: close_rect.top + pad,
                    },
                    D2D_POINT_2F {
                        x: close_rect.left + pad,
                        y: close_rect.bottom - pad,
                    },
                    &glyph,
                    1.5,
                    None,
                );
            }
        }

        unsafe fn draw_sidebar(
            &mut self,
            rt: &ID2D1HwndRenderTarget,
            top_y: f32,
            h: f32,
            palette: ThemePalette,
            light: bool,
        ) {
            let rail_rect = D2D_RECT_F {
                left: 0.0,
                top: top_y,
                right: RAIL_W_DIP,
                bottom: h,
            };
            let rail_bg = if light {
                Rgba::rgb(255, 255, 255).with_alpha_f32(0.46)
            } else {
                Rgba::rgb(16, 16, 20).with_alpha_f32(0.56)
            };
            if let Ok(b) = rt.CreateSolidColorBrush(&to_d2d_color(rail_bg, 1.0), None) {
                rt.FillRectangle(&rail_rect, &b);
            }
            if let Ok(div) =
                rt.CreateSolidColorBrush(&to_d2d_color(palette.stroke_outer, 1.0), None)
            {
                rt.DrawLine(
                    D2D_POINT_2F {
                        x: RAIL_W_DIP,
                        y: top_y,
                    },
                    D2D_POINT_2F {
                        x: RAIL_W_DIP,
                        y: h,
                    },
                    &div,
                    1.0,
                    None,
                );
            }

            // Live status pill
            let (status_label, status_color) = match self.model.phase {
                BreakPhase::Paused {
                    reason: PauseReason::SafeMode,
                } => ("Safe Mode", palette.accent_cinnabar),
                BreakPhase::Paused {
                    reason: PauseReason::SmartDnd,
                } => ("Paused · DND", palette.chrome_silver),
                BreakPhase::Paused {
                    reason: PauseReason::SmartFullscreen,
                } => ("Paused · Fullscreen", palette.chrome_silver),
                BreakPhase::Paused { .. } => ("Paused", palette.chrome_silver),
                BreakPhase::HeadsUp { .. } => ("Break Soon", palette.accent_amber),
                BreakPhase::BreakActive { .. } => ("Resting Eyes", palette.accent_amber),
                _ if self.model.config.dimming.enabled => ("Warmth Active", palette.accent_amber),
                _ => ("Protecting Eyes", palette.accent_sage),
            };
            let pill_rect = D2D_RECT_F {
                left: 16.0,
                top: top_y + 18.0,
                right: RAIL_W_DIP - 16.0,
                bottom: top_y + 46.0,
            };
            let pill_fill = if light {
                Rgba::rgb(255, 255, 255).with_alpha_f32(0.84)
            } else {
                status_color.with_alpha_f32(0.14)
            };
            let pill_border = if light {
                status_color.with_alpha_f32(0.45)
            } else {
                status_color.with_alpha_f32(0.36)
            };
            let pill_specular = if light {
                Rgba::rgb(255, 255, 255).with_alpha_f32(0.95)
            } else {
                Rgba::rgb(255, 255, 255).with_alpha_f32(0.22)
            };
            draw_card(
                rt,
                pill_rect,
                14.0,
                pill_fill,
                pill_border,
                pill_specular,
                light,
            );
            if let Ok(dot) = rt.CreateSolidColorBrush(&to_d2d_color(status_color, 1.0), None) {
                rt.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: D2D_POINT_2F {
                            x: pill_rect.left + 14.0,
                            y: pill_rect.top + 14.0,
                        },
                        radiusX: 3.5,
                        radiusY: 3.5,
                    },
                    &dot,
                );
            }
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_small,
                status_label,
                D2D_RECT_F {
                    left: pill_rect.left + 26.0,
                    top: pill_rect.top,
                    right: pill_rect.right - 8.0,
                    bottom: pill_rect.bottom,
                },
                palette.text_primary,
            );

            // Navigation tabs
            let tabs = [
                (DashTab::Overview, "Overview"),
                (DashTab::WarmthDim, "Warmth & Dim"),
                (DashTab::Schedule, "Schedule & Rules"),
                (DashTab::AboutSafety, "About & Safety"),
            ];
            for (idx, (tab, label)) in tabs.iter().enumerate() {
                let top = top_y + 64.0 + (idx as f32) * 42.0;
                let r = D2D_RECT_F {
                    left: 14.0,
                    top,
                    right: RAIL_W_DIP - 14.0,
                    bottom: top + 34.0,
                };
                let hit_idx = self.push_hit(r, HitKind::Tab(*tab));
                let active = self.tab == *tab;
                let hovered = self.hovered_hit == Some(hit_idx);
                if active || hovered {
                    let bg = if active {
                        if light {
                            Rgba::rgb(255, 255, 255).with_alpha_f32(0.88)
                        } else {
                            Rgba::rgb(255, 255, 255).with_alpha_f32(0.13)
                        }
                    } else if light {
                        Rgba::rgb(255, 255, 255).with_alpha_f32(0.55)
                    } else {
                        Rgba::rgb(255, 255, 255).with_alpha_f32(0.065)
                    };
                    let stroke = if active {
                        if light {
                            Rgba::rgb(15, 15, 18).with_alpha_f32(0.16)
                        } else {
                            Rgba::rgb(255, 255, 255).with_alpha_f32(0.22)
                        }
                    } else if light {
                        Rgba::rgb(15, 15, 18).with_alpha_f32(0.10)
                    } else {
                        Rgba::rgb(255, 255, 255).with_alpha_f32(0.12)
                    };
                    let pill_r = ((r.bottom - r.top) * 0.5).max(RADIUS_BUTTON);
                    draw_card(rt, r, pill_r, bg, stroke, palette.stroke_specular, light);
                }
                draw_text(
                    rt,
                    &self.dwrite,
                    &self.fmt_body,
                    label,
                    D2D_RECT_F {
                        left: r.left + 14.0,
                        top: r.top,
                        right: r.right - 8.0,
                        bottom: r.bottom,
                    },
                    if active {
                        palette.text_primary
                    } else {
                        palette.text_secondary
                    },
                );
            }

            // Bottom quick theme & glass toggles
            let theme_rect = D2D_RECT_F {
                left: 14.0,
                top: h - 88.0,
                right: RAIL_W_DIP - 14.0,
                bottom: h - 56.0,
            };
            let t_idx = self.push_hit(
                theme_rect,
                HitKind::Action {
                    cmd: DASH_TOGGLE_THEME,
                    arg: 0,
                },
            );
            let theme_txt = if light {
                "Theme: Light Glass"
            } else {
                "Theme: Obsidian"
            };
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn,
                theme_rect,
                theme_txt,
                palette,
                self.hovered_hit == Some(t_idx),
                false,
                light,
            );

            let glass_rect = D2D_RECT_F {
                left: 14.0,
                top: h - 48.0,
                right: RAIL_W_DIP - 14.0,
                bottom: h - 16.0,
            };
            let g_idx = self.push_hit(
                glass_rect,
                HitKind::Action {
                    cmd: DASH_CYCLE_GLASS,
                    arg: 0,
                },
            );
            let glass_txt = match self.model.config.glass {
                GlassPreset::Clear => "Glass: Clear",
                GlassPreset::Default => "Glass: Default",
                GlassPreset::Tinted => "Glass: Tinted",
            };
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn,
                glass_rect,
                glass_txt,
                palette,
                self.hovered_hit == Some(g_idx),
                false,
                light,
            );
        }

        #[allow(clippy::too_many_arguments)]
        unsafe fn draw_overview(
            &mut self,
            rt: &ID2D1HwndRenderTarget,
            x: f32,
            y: f32,
            w: f32,
            _h: f32,
            palette: ThemePalette,
            spec: duskpane_compose::GlassSpec,
            light: bool,
        ) {
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_h1,
                "Eye-Care Overview",
                D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + 30.0,
                },
                palette.text_primary,
            );

            // Hero Break Cycle Glass Card
            let hero = D2D_RECT_F {
                left: x,
                top: y + 40.0,
                right: x + w,
                bottom: y + 216.0,
            };
            draw_card(
                rt,
                hero,
                RADIUS_CARD,
                spec.surface,
                spec.stroke_outer,
                spec.stroke_specular,
                light,
            );

            let (ring_secs, ring_frac, ring_accent, phase_headline) = match self.model.phase {
                BreakPhase::Working {
                    elapsed_secs,
                    remaining_secs,
                } => {
                    let total = (elapsed_secs + remaining_secs).max(1) as f32;
                    (
                        remaining_secs,
                        remaining_secs as f32 / total,
                        palette.accent_sage,
                        "Next eyes-closed break",
                    )
                }
                BreakPhase::HeadsUp { remaining_secs, .. } => {
                    let total = self.model.config.schedule.heads_up_secs.max(1) as f32;
                    (
                        remaining_secs,
                        remaining_secs as f32 / total,
                        palette.accent_amber,
                        "Break heads-up active",
                    )
                }
                BreakPhase::BreakActive { remaining_secs, .. } => {
                    let total = self.model.config.schedule.break_duration_secs.max(1) as f32;
                    (
                        remaining_secs,
                        remaining_secs as f32 / total,
                        palette.accent_amber,
                        "Eyes-closed rest in progress",
                    )
                }
                BreakPhase::Cooldown { remaining_secs } => {
                    (remaining_secs, 1.0, palette.accent_sage, "Settling back in")
                }
                BreakPhase::Paused { reason } => {
                    let msg = match reason {
                        PauseReason::SmartDnd => "Paused (Windows Do Not Disturb)",
                        PauseReason::SmartFullscreen => "Paused (Fullscreen App)",
                        PauseReason::SafeMode => "Safe Mode (All Overlays Cleared)",
                        PauseReason::UserIdle => "Paused (Away from Desk)",
                        PauseReason::ScreenLocked => "Paused (Screen Locked)",
                        PauseReason::Manual => "Paused Manually",
                    };
                    (
                        self.model.config.schedule.work_interval_secs,
                        0.0,
                        palette.chrome_silver,
                        msg,
                    )
                }
            };

            let rcx = hero.left + 86.0;
            let rcy = hero.top + 88.0;
            let radius = 56.0;
            if let Ok(track) =
                rt.CreateSolidColorBrush(&to_d2d_color(palette.stroke_outer, 1.4), None)
            {
                rt.DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: rcx, y: rcy },
                        radiusX: radius,
                        radiusY: radius,
                    },
                    &track,
                    4.0,
                    None,
                );
            }
            if ring_frac > 0.01 {
                if let Ok(arc_b) = rt.CreateSolidColorBrush(&to_d2d_color(ring_accent, 0.95), None)
                {
                    draw_arc(rt, rcx, rcy, radius, ring_frac, &arc_b, 4.5);
                }
            }
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_timer,
                &format_mm_ss(ring_secs),
                D2D_RECT_F {
                    left: rcx - 56.0,
                    top: rcy - 22.0,
                    right: rcx + 56.0,
                    bottom: rcy + 22.0,
                },
                palette.text_primary,
            );

            let info_x = hero.left + 174.0;
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_h2,
                phase_headline,
                D2D_RECT_F {
                    left: info_x,
                    top: hero.top + 22.0,
                    right: hero.right - 20.0,
                    bottom: hero.top + 46.0,
                },
                palette.text_primary,
            );

            let profile_desc = match self.model.config.schedule.profile {
                ProfilePreset::SmallRoomEyesClosed => {
                    "Small-Room Profile · Eyes-closed rest (no 20 ft wall required)"
                }
                ProfilePreset::Classic202020 => {
                    "Classic 20-20-20 Profile · Distant focal relaxation"
                }
                ProfilePreset::DeepFocus => "Deep Focus Profile · 45 min blocks with 60s full rest",
                ProfilePreset::Custom => "Custom Schedule Profile",
            };
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_body,
                profile_desc,
                D2D_RECT_F {
                    left: info_x,
                    top: hero.top + 50.0,
                    right: hero.right - 20.0,
                    bottom: hero.top + 74.0,
                },
                palette.text_secondary,
            );

            let cadence_line = format!(
                "Cycle: {} min work  ·  {}s eyes-closed  ·  {}s heads-up",
                self.model.config.schedule.work_interval_secs / 60,
                self.model.config.schedule.break_duration_secs,
                self.model.config.schedule.heads_up_secs
            );
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_small,
                &cadence_line,
                D2D_RECT_F {
                    left: info_x,
                    top: hero.top + 76.0,
                    right: hero.right - 20.0,
                    bottom: hero.top + 96.0,
                },
                palette.text_muted,
            );

            // Hero action buttons (generous width for "Resume Protection")
            let b_y = hero.top + 116.0;
            let b_h = 36.0;
            let in_safe_mode = matches!(
                self.model.phase,
                BreakPhase::Paused {
                    reason: PauseReason::SafeMode
                }
            );
            let b1 = D2D_RECT_F {
                left: info_x,
                top: b_y,
                right: info_x + 138.0,
                bottom: b_y + b_h,
            };
            let b2 = D2D_RECT_F {
                left: b1.right + 10.0,
                top: b_y,
                right: b1.right + 118.0,
                bottom: b_y + b_h,
            };
            let b3_w = if in_safe_mode { 154.0 } else { 104.0 };
            let b3 = D2D_RECT_F {
                left: b2.right + 10.0,
                top: b_y,
                right: (b2.right + 10.0 + b3_w).min(hero.right - 14.0),
                bottom: b_y + b_h,
            };
            let h1 = self.push_hit(
                b1,
                HitKind::Action {
                    cmd: DASH_TAKE_BREAK,
                    arg: 0,
                },
            );
            let h2 = self.push_hit(
                b2,
                HitKind::Action {
                    cmd: DASH_PREVIEW_PILL,
                    arg: 0,
                },
            );
            let h3 = self.push_hit(
                b3,
                HitKind::Action {
                    cmd: DASH_TOGGLE_PAUSE,
                    arg: 0,
                },
            );
            let paused = matches!(self.model.phase, BreakPhase::Paused { .. });

            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn,
                b1,
                "Take Break Now",
                palette,
                self.hovered_hit == Some(h1),
                true,
                light,
            );
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn,
                b2,
                "Preview Pill",
                palette,
                self.hovered_hit == Some(h2),
                false,
                light,
            );
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn,
                b3,
                if in_safe_mode {
                    "Resume Protection"
                } else if paused {
                    "Resume"
                } else {
                    "Pause"
                },
                palette,
                self.hovered_hit == Some(h3),
                in_safe_mode,
                light,
            );

            // Second row: Night Warmth Quick Card + Display Safety Card
            let row2_top = hero.bottom + 16.0;
            let col_w = (w - 14.0) * 0.5;
            let left_card = D2D_RECT_F {
                left: x,
                top: row2_top,
                right: x + col_w,
                bottom: row2_top + 136.0,
            };
            let right_card = D2D_RECT_F {
                left: left_card.right + 14.0,
                top: row2_top,
                right: x + w,
                bottom: row2_top + 136.0,
            };
            draw_card(
                rt,
                left_card,
                RADIUS_CARD,
                spec.surface,
                spec.stroke_outer,
                spec.stroke_specular,
                light,
            );
            draw_card(
                rt,
                right_card,
                RADIUS_CARD,
                spec.surface,
                spec.stroke_outer,
                spec.stroke_specular,
                light,
            );

            // Left card: Quick Night Warmth & Intensity
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_h2,
                "HDR-Safe Night Warmth",
                D2D_RECT_F {
                    left: left_card.left + 16.0,
                    top: left_card.top + 14.0,
                    right: left_card.right - 16.0,
                    bottom: left_card.top + 36.0,
                },
                palette.text_primary,
            );
            let dim_pct = (self.model.config.dimming.dim_opacity * 100.0).round() as i32;
            let warmth_info = format!(
                "{}  ·  {}K  ·  {}% Dim",
                if self.model.config.dimming.enabled {
                    "Active"
                } else {
                    "Off"
                },
                self.model.config.dimming.warmth_kelvin,
                dim_pct
            );
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_body,
                &warmth_info,
                D2D_RECT_F {
                    left: left_card.left + 16.0,
                    top: left_card.top + 42.0,
                    right: left_card.right - 16.0,
                    bottom: left_card.top + 66.0,
                },
                palette.text_secondary,
            );

            let w_toggle = D2D_RECT_F {
                left: left_card.left + 16.0,
                top: left_card.top + 82.0,
                right: left_card.left + 138.0,
                bottom: left_card.top + 116.0,
            };
            let w_tune = D2D_RECT_F {
                left: w_toggle.right + 10.0,
                top: left_card.top + 82.0,
                right: left_card.right - 16.0,
                bottom: left_card.top + 116.0,
            };
            let wt_h = self.push_hit(
                w_toggle,
                HitKind::Action {
                    cmd: DASH_TOGGLE_WARMTH,
                    arg: 0,
                },
            );
            let wtu_h = self.push_hit(w_tune, HitKind::Tab(DashTab::WarmthDim));
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn,
                w_toggle,
                if self.model.config.dimming.enabled {
                    "Turn Off"
                } else {
                    "Enable Warmth"
                },
                palette,
                self.hovered_hit == Some(wt_h),
                self.model.config.dimming.enabled,
                light,
            );
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn,
                w_tune,
                "Adjust Sliders",
                palette,
                self.hovered_hit == Some(wtu_h),
                false,
                light,
            );

            // Right card: Local SQLite Eye-Health Screen Score & Streak
            let st = self.model.stats;
            let no_activity_today =
                st.today_breaks == 0 && st.today_snoozes == 0 && st.today_skips == 0;
            let score_hdr = if no_activity_today {
                "Screen Score: 100 / 100 · Ready".to_owned()
            } else {
                format!("Screen Score: {} / 100", st.today_score)
            };
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_h2,
                &score_hdr,
                D2D_RECT_F {
                    left: right_card.left + 16.0,
                    top: right_card.top + 14.0,
                    right: right_card.right - 16.0,
                    bottom: right_card.top + 36.0,
                },
                palette.accent_sage,
            );
            let stats_line = if st.today_snoozes > 0 || st.today_skips > 0 {
                format!(
                    "Today: {} breaks ({}s) · {} snooze · {} skip  ·  Streak: {}d",
                    st.today_breaks,
                    st.today_rest_secs,
                    st.today_snoozes,
                    st.today_skips,
                    st.streak_days
                )
            } else {
                format!(
                    "Today: {} breaks ({}s rest)  ·  Streak: {}d  ·  Total: {}",
                    st.today_breaks, st.today_rest_secs, st.streak_days, st.total_breaks
                )
            };
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_small,
                &stats_line,
                D2D_RECT_F {
                    left: right_card.left + 16.0,
                    top: right_card.top + 42.0,
                    right: right_card.right - 16.0,
                    bottom: right_card.top + 74.0,
                },
                palette.text_secondary,
            );
            let panic_btn = D2D_RECT_F {
                left: right_card.left + 16.0,
                top: right_card.top + 82.0,
                right: right_card.right - 16.0,
                bottom: right_card.top + 116.0,
            };
            let p_h = self.push_hit(
                panic_btn,
                HitKind::Action {
                    cmd: DASH_PANIC_RESET,
                    arg: 0,
                },
            );
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn,
                panic_btn,
                "Instant Safe Restore (Ctrl+Alt+Shift+Esc)",
                palette,
                self.hovered_hit == Some(p_h),
                false,
                light,
            );

            // Optional First-Run Onboarding Calm Banner
            if !self.model.config.onboarding_completed {
                let ob = D2D_RECT_F {
                    left: x,
                    top: left_card.bottom + 16.0,
                    right: x + w,
                    bottom: left_card.bottom + 124.0,
                };
                draw_card(
                    rt,
                    ob,
                    RADIUS_CARD,
                    palette.accent_amber.with_alpha_f32(0.11),
                    palette.accent_amber.with_alpha_f32(0.38),
                    palette.stroke_specular,
                    light,
                );
                draw_text(
                    rt,
                    &self.dwrite,
                    &self.fmt_h2,
                    "Welcome to Duskpane — 3 Calm Rules",
                    D2D_RECT_F {
                        left: ob.left + 16.0,
                        top: ob.top + 12.0,
                        right: ob.right - 130.0,
                        bottom: ob.top + 34.0,
                    },
                    palette.text_primary,
                );
                draw_text(rt, &self.dwrite, &self.fmt_small, "1. Eyes-closed breaks work in small rooms   ·   2. Auto-hide taskbar & HDR stay untouched   ·   3. Esc or Ctrl+Alt+Shift+Esc dismisses instantly.", D2D_RECT_F { left: ob.left + 16.0, top: ob.top + 40.0, right: ob.right - 16.0, bottom: ob.top + 76.0 }, palette.text_secondary);
                let dismiss_r = D2D_RECT_F {
                    left: ob.right - 126.0,
                    top: ob.top + 14.0,
                    right: ob.right - 14.0,
                    bottom: ob.top + 44.0,
                };
                let dh = self.push_hit(
                    dismiss_r,
                    HitKind::Action {
                        cmd: DASH_DISMISS_ONBOARDING,
                        arg: 0,
                    },
                );
                draw_button(
                    rt,
                    &self.dwrite,
                    &self.fmt_btn,
                    dismiss_r,
                    "Got it",
                    palette,
                    self.hovered_hit == Some(dh),
                    true,
                    light,
                );
            }
        }

        #[allow(clippy::too_many_arguments)]
        unsafe fn draw_warmth_tab(
            &mut self,
            rt: &ID2D1HwndRenderTarget,
            x: f32,
            y: f32,
            w: f32,
            palette: ThemePalette,
            spec: duskpane_compose::GlassSpec,
            light: bool,
        ) {
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_h1,
                "Warmth & Dimming Intensity",
                D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + 30.0,
                },
                palette.text_primary,
            );

            let card = D2D_RECT_F {
                left: x,
                top: y + 40.0,
                right: x + w,
                bottom: y + 312.0,
            };
            draw_card(
                rt,
                card,
                RADIUS_CARD,
                spec.surface,
                spec.stroke_outer,
                spec.stroke_specular,
                light,
            );

            // Master toggles row: Night Warmth + 24h Circadian + DDC/CI Anti-PWM
            let toggle_w = (w - 36.0 - 16.0) / 3.0;
            let toggle_r = D2D_RECT_F {
                left: card.left + 18.0,
                top: card.top + 16.0,
                right: card.left + 18.0 + toggle_w,
                bottom: card.top + 50.0,
            };
            let circ_r = D2D_RECT_F {
                left: toggle_r.right + 8.0,
                top: card.top + 16.0,
                right: toggle_r.right + 8.0 + toggle_w,
                bottom: card.top + 50.0,
            };
            let ddc_r = D2D_RECT_F {
                left: circ_r.right + 8.0,
                top: card.top + 16.0,
                right: card.right - 18.0,
                bottom: card.top + 50.0,
            };
            let th = self.push_hit(
                toggle_r,
                HitKind::Action {
                    cmd: DASH_TOGGLE_WARMTH,
                    arg: 0,
                },
            );
            let ch = self.push_hit(
                circ_r,
                HitKind::Action {
                    cmd: DASH_TOGGLE_CIRCADIAN,
                    arg: 0,
                },
            );
            let dh = self.push_hit(
                ddc_r,
                HitKind::Action {
                    cmd: DASH_TOGGLE_DDC,
                    arg: 0,
                },
            );
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn_sm,
                toggle_r,
                if self.model.config.dimming.enabled {
                    "Night Warmth: ON"
                } else {
                    "Night Warmth: OFF"
                },
                palette,
                self.hovered_hit == Some(th),
                self.model.config.dimming.enabled,
                light,
            );
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn_sm,
                circ_r,
                if self.model.config.circadian.enabled {
                    "24h Circadian: ON"
                } else {
                    "24h Circadian: OFF"
                },
                palette,
                self.hovered_hit == Some(ch),
                self.model.config.circadian.enabled,
                light,
            );
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn_sm,
                ddc_r,
                if self.model.config.dimming.ddc_enabled {
                    "DDC/CI Anti-PWM: ON"
                } else {
                    "DDC/CI Anti-PWM: OFF"
                },
                palette,
                self.hovered_hit == Some(dh),
                self.model.config.dimming.ddc_enabled,
                light,
            );

            // Slider 1: Dimming Intensity (0% - 78%)
            let dim_pct = (self.model.config.dimming.dim_opacity * 100.0).round() as i32;
            let dim_title = if self.model.config.dimming.enabled {
                "Dimming Intensity"
            } else {
                "Dimming Intensity  (enable Night Warmth to preview)"
            };
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_h2,
                dim_title,
                D2D_RECT_F {
                    left: card.left + 18.0,
                    top: card.top + 74.0,
                    right: card.right - 150.0,
                    bottom: card.top + 98.0,
                },
                palette.text_primary,
            );
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_body_right,
                &format!("{dim_pct}%  (max 78%)"),
                D2D_RECT_F {
                    left: card.right - 160.0,
                    top: card.top + 74.0,
                    right: card.right - 18.0,
                    bottom: card.top + 98.0,
                },
                palette.accent_amber,
            );

            let dim_slider = D2D_RECT_F {
                left: card.left + 18.0,
                top: card.top + 104.0,
                right: card.right - 18.0,
                bottom: card.top + 132.0,
            };
            self.slider_dim_rect = dim_slider;
            self.push_hit(dim_slider, HitKind::SliderDim);
            let dim_frac = (self.model.config.dimming.dim_opacity / 0.78).clamp(0.0, 1.0);
            draw_slider(
                rt,
                dim_slider,
                dim_frac,
                palette.accent_amber,
                palette.stroke_outer,
                palette.text_primary,
                false,
            );

            // Slider 2: Color Temperature (2700K - 6500K)
            let kelvin = self.model.config.dimming.warmth_kelvin;
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_h2,
                "Color Temperature (Warmth)",
                D2D_RECT_F {
                    left: card.left + 18.0,
                    top: card.top + 154.0,
                    right: card.right - 140.0,
                    bottom: card.top + 178.0,
                },
                palette.text_primary,
            );
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_body_right,
                &format!("{kelvin} K"),
                D2D_RECT_F {
                    left: card.right - 140.0,
                    top: card.top + 154.0,
                    right: card.right - 18.0,
                    bottom: card.top + 178.0,
                },
                palette.accent_amber,
            );

            let k_slider = D2D_RECT_F {
                left: card.left + 18.0,
                top: card.top + 184.0,
                right: card.right - 18.0,
                bottom: card.top + 212.0,
            };
            self.slider_kelvin_rect = k_slider;
            self.push_hit(k_slider, HitKind::SliderKelvin);
            let k_frac = ((f32::from(kelvin) - 2700.0) / (6500.0 - 2700.0)).clamp(0.0, 1.0);
            draw_slider(
                rt,
                k_slider,
                k_frac,
                palette.accent_amber,
                palette.stroke_outer,
                palette.text_primary,
                true,
            );

            // Quick warmth presets
            let presets = [
                ("Candlelight 3000K", 3000isize),
                ("Evening 4200K", 4200isize),
                ("Soft Dusk 5000K", 5000isize),
                ("Daylight 6500K", 6500isize),
            ];
            let pw = (w - 36.0 - 24.0) / 4.0;
            for (i, (label, k)) in presets.iter().enumerate() {
                let pr = D2D_RECT_F {
                    left: card.left + 18.0 + (i as f32) * (pw + 8.0),
                    top: card.top + 226.0,
                    right: card.left + 18.0 + (i as f32) * (pw + 8.0) + pw,
                    bottom: card.top + 258.0,
                };
                let ph = self.push_hit(
                    pr,
                    HitKind::Action {
                        cmd: DASH_SET_KELVIN,
                        arg: *k,
                    },
                );
                draw_button(
                    rt,
                    &self.dwrite,
                    &self.fmt_btn_sm,
                    pr,
                    label,
                    palette,
                    self.hovered_hit == Some(ph),
                    i32::from(kelvin) == *k as i32,
                    light,
                );
            }

            // Bottom card: Live 24-Hour Circadian Curve + Anti-PWM Floor Split
            let info = D2D_RECT_F {
                left: x,
                top: card.bottom + 14.0,
                right: x + w,
                bottom: card.bottom + 196.0,
            };
            draw_card(
                rt,
                info,
                RADIUS_CARD,
                spec.surface,
                spec.stroke_outer,
                spec.stroke_specular,
                light,
            );

            let split = split_dimming_with_anti_pwm(
                self.model.config.dimming.dim_opacity,
                self.model.config.dimming.anti_pwm_floor_percent,
            );
            let local_hh = (self.model.local_minutes % 1440) / 60;
            let local_mm = self.model.local_minutes % 60;
            let split_hdr = format!(
                "24h Circadian Curve ({local_hh:02}:{local_mm:02})  ·  HW {}% / SW {}%  ({} DDC/CI)",
                split.hardware_backlight_percent,
                (split.software_dim_opacity * 100.0).round() as i32,
                self.model.ddc_monitors
            );
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_small,
                &split_hdr,
                D2D_RECT_F {
                    left: info.left + 16.0,
                    top: info.top + 10.0,
                    right: info.right - 16.0,
                    bottom: info.top + 30.0,
                },
                palette.text_primary,
            );

            // Live 24-hour circadian curve chart with 00:00..24:00 time-axis ticks
            let chart = D2D_RECT_F {
                left: info.left + 18.0,
                top: info.top + 34.0,
                right: info.right - 18.0,
                bottom: info.top + 96.0,
            };
            if let Ok(grid_b) =
                rt.CreateSolidColorBrush(&to_d2d_color(palette.stroke_outer, 0.9), None)
            {
                rt.DrawLine(
                    D2D_POINT_2F {
                        x: chart.left,
                        y: chart.bottom,
                    },
                    D2D_POINT_2F {
                        x: chart.right,
                        y: chart.bottom,
                    },
                    &grid_b,
                    1.0,
                    None,
                );
            }
            let samples = sample_24h_curve(&self.model.config.circadian);
            if let Ok(curve_b) =
                rt.CreateSolidColorBrush(&to_d2d_color(palette.accent_amber, 0.92), None)
            {
                let cw = (chart.right - chart.left).max(1.0);
                let ch = (chart.bottom - chart.top).max(1.0);
                let mut prev = D2D_POINT_2F {
                    x: chart.left,
                    y: chart.bottom - samples[0].night_factor * (ch - 8.0) - 4.0,
                };
                for (i, s) in samples.iter().enumerate().skip(1) {
                    let px = chart.left + (i as f32 / 47.0) * cw;
                    let py = chart.bottom - s.night_factor * (ch - 8.0) - 4.0;
                    let next = D2D_POINT_2F { x: px, y: py };
                    rt.DrawLine(prev, next, &curve_b, 2.2, None);
                    prev = next;
                }
                let now_frac = f32::from(self.model.local_minutes % 1440) / 1440.0;
                let now_idx = ((now_frac * 47.0).round() as usize).min(47);
                let mx = chart.left + now_frac * cw;
                let my = chart.bottom - samples[now_idx].night_factor * (ch - 8.0) - 4.0;
                if let Ok(halo) =
                    rt.CreateSolidColorBrush(&to_d2d_color(palette.accent_amber, 0.35), None)
                {
                    rt.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: mx, y: my },
                            radiusX: 7.5,
                            radiusY: 7.5,
                        },
                        &halo,
                    );
                }
                rt.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: mx, y: my },
                        radiusX: 4.0,
                        radiusY: 4.0,
                    },
                    &curve_b,
                );
            }

            // Time-axis labels (00:00, 06:00, 12:00, 18:00, 24:00)
            let axis_marks = [
                (0.0f32, "00:00"),
                (0.25, "06:00"),
                (0.50, "12:00"),
                (0.75, "18:00"),
                (1.00, "24:00"),
            ];
            let axis_cw = (chart.right - chart.left).max(1.0);
            for (frac, label) in axis_marks {
                let lx = if frac >= 0.99 {
                    chart.right - 34.0
                } else if frac <= 0.01 {
                    chart.left
                } else {
                    chart.left + frac * axis_cw - 16.0
                };
                draw_text(
                    rt,
                    &self.dwrite,
                    &self.fmt_small,
                    label,
                    D2D_RECT_F {
                        left: lx,
                        top: chart.bottom + 2.0,
                        right: lx + 42.0,
                        bottom: chart.bottom + 18.0,
                    },
                    palette.text_muted,
                );
            }

            // Anti-PWM Floor Slider (35% - 80%)
            let floor_pct = self.model.config.dimming.anti_pwm_floor_percent;
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_small,
                &format!("Anti-PWM Backlight Floor: {floor_pct}% (flicker-free >= 35%)"),
                D2D_RECT_F {
                    left: info.left + 16.0,
                    top: info.top + 122.0,
                    right: info.right - 16.0,
                    bottom: info.top + 142.0,
                },
                palette.text_secondary,
            );
            let pwm_slider = D2D_RECT_F {
                left: info.left + 18.0,
                top: info.top + 144.0,
                right: info.right - 18.0,
                bottom: info.top + 172.0,
            };
            self.slider_pwm_rect = pwm_slider;
            self.push_hit(pwm_slider, HitKind::SliderPwmFloor);
            let pwm_frac = ((f32::from(floor_pct) - 35.0) / 45.0).clamp(0.0, 1.0);
            draw_slider(
                rt,
                pwm_slider,
                pwm_frac,
                palette.accent_sage,
                palette.stroke_outer,
                palette.text_primary,
                false,
            );
        }

        #[allow(clippy::too_many_arguments)]
        unsafe fn draw_schedule_tab(
            &mut self,
            rt: &ID2D1HwndRenderTarget,
            x: f32,
            y: f32,
            w: f32,
            palette: ThemePalette,
            spec: duskpane_compose::GlassSpec,
            light: bool,
        ) {
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_h1,
                "Schedule & Smart Pause",
                D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + 30.0,
                },
                palette.text_primary,
            );

            let card = D2D_RECT_F {
                left: x,
                top: y + 40.0,
                right: x + w,
                bottom: y + 292.0,
            };
            draw_card(
                rt,
                card,
                RADIUS_CARD,
                spec.surface,
                spec.stroke_outer,
                spec.stroke_specular,
                light,
            );

            // Profile pills
            let profiles = [
                (
                    ProfilePreset::SmallRoomEyesClosed,
                    "Small-Room (20m/25s)",
                    0isize,
                ),
                (ProfilePreset::Classic202020, "Classic 20-20-20", 1isize),
                (ProfilePreset::DeepFocus, "Deep Focus (45m/60s)", 2isize),
            ];
            let pw = (w - 36.0 - 16.0) / 3.0;
            for (i, (prof, label, arg)) in profiles.iter().enumerate() {
                let pr = D2D_RECT_F {
                    left: card.left + 18.0 + (i as f32) * (pw + 8.0),
                    top: card.top + 18.0,
                    right: card.left + 18.0 + (i as f32) * (pw + 8.0) + pw,
                    bottom: card.top + 52.0,
                };
                let ph = self.push_hit(
                    pr,
                    HitKind::Action {
                        cmd: DASH_SET_PROFILE,
                        arg: *arg,
                    },
                );
                draw_button(
                    rt,
                    &self.dwrite,
                    &self.fmt_btn,
                    pr,
                    label,
                    palette,
                    self.hovered_hit == Some(ph),
                    self.model.config.schedule.profile == *prof,
                    light,
                );
            }

            // Steppers: Work interval, Break duration, Heads-up
            let steppers = [
                (
                    "Work Interval",
                    format!("{} min", self.model.config.schedule.work_interval_secs / 60),
                    DASH_STEP_WORK_MIN,
                    5isize,
                ),
                (
                    "Eyes-Closed Break",
                    format!("{} sec", self.model.config.schedule.break_duration_secs),
                    DASH_STEP_BREAK_SEC,
                    5isize,
                ),
                (
                    "Pre-Break Heads-Up",
                    format!("{} sec", self.model.config.schedule.heads_up_secs),
                    DASH_STEP_HEADS_UP,
                    5isize,
                ),
            ];
            for (i, (label, val, cmd, step)) in steppers.iter().enumerate() {
                let row_y = card.top + 74.0 + (i as f32) * 52.0;
                draw_text(
                    rt,
                    &self.dwrite,
                    &self.fmt_body,
                    label,
                    D2D_RECT_F {
                        left: card.left + 18.0,
                        top: row_y,
                        right: card.right - 200.0,
                        bottom: row_y + 34.0,
                    },
                    palette.text_primary,
                );
                let minus_r = D2D_RECT_F {
                    left: card.right - 188.0,
                    top: row_y,
                    right: card.right - 148.0,
                    bottom: row_y + 34.0,
                };
                let val_r = D2D_RECT_F {
                    left: card.right - 144.0,
                    top: row_y,
                    right: card.right - 64.0,
                    bottom: row_y + 34.0,
                };
                let plus_r = D2D_RECT_F {
                    left: card.right - 58.0,
                    top: row_y,
                    right: card.right - 18.0,
                    bottom: row_y + 34.0,
                };
                let mh = self.push_hit(
                    minus_r,
                    HitKind::Action {
                        cmd: *cmd,
                        arg: -*step,
                    },
                );
                let ph = self.push_hit(
                    plus_r,
                    HitKind::Action {
                        cmd: *cmd,
                        arg: *step,
                    },
                );
                draw_button(
                    rt,
                    &self.dwrite,
                    &self.fmt_btn,
                    minus_r,
                    "−",
                    palette,
                    self.hovered_hit == Some(mh),
                    false,
                    light,
                );
                draw_text(
                    rt,
                    &self.dwrite,
                    &self.fmt_btn,
                    val,
                    val_r,
                    palette.text_primary,
                );
                draw_button(
                    rt,
                    &self.dwrite,
                    &self.fmt_btn,
                    plus_r,
                    "+",
                    palette,
                    self.hovered_hit == Some(ph),
                    false,
                    light,
                );
            }

            // Smart Pause & System Card
            let sp = D2D_RECT_F {
                left: x,
                top: card.bottom + 14.0,
                right: x + w,
                bottom: card.bottom + 206.0,
            };
            draw_card(
                rt,
                sp,
                RADIUS_CARD,
                spec.surface,
                spec.stroke_outer,
                spec.stroke_specular,
                light,
            );
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_h2,
                "Smart Pause & System",
                D2D_RECT_F {
                    left: sp.left + 18.0,
                    top: sp.top + 12.0,
                    right: sp.right - 18.0,
                    bottom: sp.top + 34.0,
                },
                palette.text_primary,
            );

            let half_w = (w - 46.0) * 0.5;
            let fs_r = D2D_RECT_F {
                left: sp.left + 18.0,
                top: sp.top + 42.0,
                right: sp.left + 18.0 + half_w,
                bottom: sp.top + 76.0,
            };
            let dnd_r = D2D_RECT_F {
                left: fs_r.right + 10.0,
                top: sp.top + 42.0,
                right: sp.right - 18.0,
                bottom: sp.top + 76.0,
            };
            let fsh = self.push_hit(
                fs_r,
                HitKind::Action {
                    cmd: DASH_TOGGLE_SMART_FS,
                    arg: 0,
                },
            );
            let dndh = self.push_hit(
                dnd_r,
                HitKind::Action {
                    cmd: DASH_TOGGLE_SMART_DND,
                    arg: 0,
                },
            );
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn,
                fs_r,
                if self.model.config.smart_pause.pause_on_fullscreen {
                    "Fullscreen Pause: ON"
                } else {
                    "Fullscreen Pause: OFF"
                },
                palette,
                self.hovered_hit == Some(fsh),
                self.model.config.smart_pause.pause_on_fullscreen,
                light,
            );
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn,
                dnd_r,
                if self.model.config.smart_pause.pause_on_dnd {
                    "Pause on DND: ON"
                } else {
                    "Pause on DND: OFF"
                },
                palette,
                self.hovered_hit == Some(dndh),
                self.model.config.smart_pause.pause_on_dnd,
                light,
            );

            let auto_r = D2D_RECT_F {
                left: sp.left + 18.0,
                top: sp.top + 86.0,
                right: sp.left + 18.0 + half_w,
                bottom: sp.top + 120.0,
            };
            let upd_r = D2D_RECT_F {
                left: auto_r.right + 10.0,
                top: sp.top + 86.0,
                right: sp.right - 18.0,
                bottom: sp.top + 120.0,
            };
            let ah = self.push_hit(
                auto_r,
                HitKind::Action {
                    cmd: DASH_TOGGLE_AUTOSTART,
                    arg: 0,
                },
            );
            let uh = self.push_hit(
                upd_r,
                HitKind::Action {
                    cmd: DASH_CHECK_UPDATES,
                    arg: 0,
                },
            );
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn,
                auto_r,
                if self.model.config.autostart {
                    "Launch at Startup: ON"
                } else {
                    "Launch at Startup: OFF"
                },
                palette,
                self.hovered_hit == Some(ah),
                self.model.config.autostart,
                light,
            );
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn,
                upd_r,
                "Check for Updates",
                palette,
                self.hovered_hit == Some(uh),
                false,
                light,
            );

            let third_w = (w - 36.0 - 16.0) / 3.0;
            let exp_r = D2D_RECT_F {
                left: sp.left + 18.0,
                top: sp.top + 132.0,
                right: sp.left + 18.0 + third_w,
                bottom: sp.top + 164.0,
            };
            let imp_r = D2D_RECT_F {
                left: exp_r.right + 8.0,
                top: sp.top + 132.0,
                right: exp_r.right + 8.0 + third_w,
                bottom: sp.top + 164.0,
            };
            let reset_r = D2D_RECT_F {
                left: imp_r.right + 8.0,
                top: sp.top + 132.0,
                right: sp.right - 18.0,
                bottom: sp.top + 164.0,
            };
            let eh = self.push_hit(
                exp_r,
                HitKind::Action {
                    cmd: DASH_EXPORT_CONFIG,
                    arg: 0,
                },
            );
            let ih = self.push_hit(
                imp_r,
                HitKind::Action {
                    cmd: DASH_IMPORT_CONFIG,
                    arg: 0,
                },
            );
            let rh = self.push_hit(
                reset_r,
                HitKind::Action {
                    cmd: DASH_RESET_DEFAULTS,
                    arg: 0,
                },
            );
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn_sm,
                exp_r,
                "Export JSON",
                palette,
                self.hovered_hit == Some(eh),
                false,
                light,
            );
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn_sm,
                imp_r,
                "Import JSON",
                palette,
                self.hovered_hit == Some(ih),
                false,
                light,
            );
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn_sm,
                reset_r,
                "Reset Defaults",
                palette,
                self.hovered_hit == Some(rh),
                false,
                light,
            );
        }

        #[allow(clippy::too_many_arguments)]
        unsafe fn draw_about_tab(
            &mut self,
            rt: &ID2D1HwndRenderTarget,
            x: f32,
            y: f32,
            w: f32,
            palette: ThemePalette,
            spec: duskpane_compose::GlassSpec,
            light: bool,
        ) {
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_h1,
                "About Duskpane & Safety",
                D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + 30.0,
                },
                palette.text_primary,
            );

            let card = D2D_RECT_F {
                left: x,
                top: y + 40.0,
                right: x + w,
                bottom: y + 252.0,
            };
            draw_card(
                rt,
                card,
                RADIUS_CARD,
                spec.surface,
                spec.stroke_outer,
                spec.stroke_specular,
                light,
            );

            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_h2,
                concat!("Duskpane v", env!("CARGO_PKG_VERSION")),
                D2D_RECT_F {
                    left: card.left + 18.0,
                    top: card.top + 16.0,
                    right: card.right - 18.0,
                    bottom: card.top + 38.0,
                },
                palette.text_primary,
            );
            draw_text(rt, &self.dwrite, &self.fmt_body, "Pure Rust + Win32 / DirectComposition / Direct2D / DirectWrite. Zero WebView, zero Electron, zero telemetry, zero cloud accounts.", D2D_RECT_F { left: card.left + 18.0, top: card.top + 44.0, right: card.right - 18.0, bottom: card.top + 82.0 }, palette.text_secondary);
            draw_text(rt, &self.dwrite, &self.fmt_small, "Safety: Panic Kill-Switch (Ctrl+Alt+Shift+Esc)  ·  CLI Recovery (--restore, --safe-mode, --try, --minimized)", D2D_RECT_F { left: card.left + 18.0, top: card.top + 90.0, right: card.right - 18.0, bottom: card.top + 114.0 }, palette.text_muted);
            draw_text(rt, &self.dwrite, &self.fmt_small, "Credits & Licenses: Desktop app GPL-3.0-or-later · Core/Motion/Compose MIT OR Apache-2.0 · Built with windows-rs and serde (see THIRD_PARTY_NOTICES.md).", D2D_RECT_F { left: card.left + 18.0, top: card.top + 120.0, right: card.right - 18.0, bottom: card.top + 156.0 }, palette.text_secondary);

            let guide_r = D2D_RECT_F {
                left: card.left + 18.0,
                top: card.top + 166.0,
                right: card.left + 206.0,
                bottom: card.top + 200.0,
            };
            let gh = self.push_hit(
                guide_r,
                HitKind::Action {
                    cmd: DASH_REOPEN_ONBOARDING,
                    arg: 0,
                },
            );
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn,
                guide_r,
                "Show First-Run Guide",
                palette,
                self.hovered_hit == Some(gh),
                false,
                light,
            );
        }

        unsafe fn draw_welcome_modal(
            &mut self,
            rt: &ID2D1HwndRenderTarget,
            w: f32,
            h: f32,
            palette: ThemePalette,
            light: bool,
        ) {
            // Soft dimmed scrim over Dashboard
            let scrim = if light {
                Rgba::rgb(20, 22, 28).with_alpha_f32(0.32)
            } else {
                Rgba::rgb(0, 0, 0).with_alpha_f32(0.58)
            };
            if let Ok(sb) = rt.CreateSolidColorBrush(&to_d2d_color(scrim, 1.0), None) {
                rt.FillRectangle(
                    &D2D_RECT_F {
                        left: 0.0,
                        top: 0.0,
                        right: w,
                        bottom: h,
                    },
                    &sb,
                );
            }

            let mw = 520.0_f32.min(w - 48.0);
            let mh = 296.0_f32;
            let card = D2D_RECT_F {
                left: (w - mw) * 0.5,
                top: (h - mh) * 0.5,
                right: (w + mw) * 0.5,
                bottom: (h + mh) * 0.5,
            };
            let fill = if light {
                Rgba::rgb(252, 252, 255).with_alpha_f32(0.95)
            } else {
                Rgba::rgb(22, 23, 30).with_alpha_f32(0.94)
            };
            draw_card(
                rt,
                card,
                22.0,
                fill,
                palette.accent_amber.with_alpha_f32(0.45),
                palette.stroke_specular,
                light,
            );

            let (kicker, title, body) = match self.welcome_step {
                0 => (
                    "STEP 1 OF 3  ·  SMALL-ROOM FRIENDLY",
                    "Eyes-Closed Rest, Not 20-Foot Walls",
                    "Every 20 minutes, Duskpane shows a gentle heads-up pill before dimming softly into a 25-second eyes-closed breathing break. No staring out a distant window required.",
                ),
                1 => (
                    "STEP 2 OF 3  ·  HDR-SAFE OPTICAL CARE",
                    "Warmth, Dimming & Anti-PWM Floor",
                    "Duskpane never hijacks Windows gamma LUTs, keeping HDR intact and auto-hide taskbars responsive. On DDC/CI monitors, hardware backlight stays at or above 35% to avoid flicker.",
                ),
                _ => (
                    "STEP 3 OF 3  ·  PRIVATE & ALWAYS REVERSIBLE",
                    "Instant Safe Escape & Zero Telemetry",
                    "Press Ctrl + Alt + Shift + Esc anytime to clear every overlay immediately. Your config and SQLite Screen Score live strictly on your PC with zero tracking or cloud accounts.",
                ),
            };

            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_small,
                kicker,
                D2D_RECT_F {
                    left: card.left + 28.0,
                    top: card.top + 26.0,
                    right: card.right - 28.0,
                    bottom: card.top + 48.0,
                },
                palette.accent_amber,
            );
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_h1,
                title,
                D2D_RECT_F {
                    left: card.left + 28.0,
                    top: card.top + 54.0,
                    right: card.right - 28.0,
                    bottom: card.top + 92.0,
                },
                palette.text_primary,
            );
            draw_text(
                rt,
                &self.dwrite,
                &self.fmt_body,
                body,
                D2D_RECT_F {
                    left: card.left + 28.0,
                    top: card.top + 102.0,
                    right: card.right - 28.0,
                    bottom: card.top + 206.0,
                },
                palette.text_secondary,
            );

            // Step dots
            for i in 0..3u8 {
                let cx = card.left + 34.0 + f32::from(i) * 18.0;
                let cy = card.bottom - 44.0;
                let dot_color = if i == self.welcome_step {
                    palette.accent_amber
                } else {
                    palette.stroke_outer
                };
                if let Ok(db) = rt.CreateSolidColorBrush(&to_d2d_color(dot_color, 0.9), None) {
                    rt.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: cx, y: cy },
                            radiusX: if i == self.welcome_step { 5.0 } else { 3.5 },
                            radiusY: if i == self.welcome_step { 5.0 } else { 3.5 },
                        },
                        &db,
                    );
                }
            }

            let btn_y = card.bottom - 62.0;
            let btn_h = 36.0;
            let next_r = D2D_RECT_F {
                left: card.right - 146.0,
                top: btn_y,
                right: card.right - 26.0,
                bottom: btn_y + btn_h,
            };
            let skip_r = D2D_RECT_F {
                left: next_r.left - 102.0,
                top: btn_y,
                right: next_r.left - 10.0,
                bottom: btn_y + btn_h,
            };
            let next_label = if self.welcome_step >= 2 {
                "Get Started"
            } else {
                "Next"
            };
            let nh = self.push_hit(next_r, HitKind::WelcomeNext);
            let sh = self.push_hit(
                skip_r,
                if self.welcome_step == 0 {
                    HitKind::WelcomeDismiss
                } else {
                    HitKind::WelcomeBack
                },
            );
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn,
                skip_r,
                if self.welcome_step == 0 {
                    "Skip"
                } else {
                    "Back"
                },
                palette,
                self.hovered_hit == Some(sh),
                false,
                light,
            );
            draw_button(
                rt,
                &self.dwrite,
                &self.fmt_btn,
                next_r,
                next_label,
                palette,
                self.hovered_hit == Some(nh),
                true,
                light,
            );
        }

        fn push_hit(&mut self, rect: D2D_RECT_F, kind: HitKind) -> usize {
            let idx = self.hits.len();
            self.hits.push(HitTarget { rect, kind });
            idx
        }

        unsafe fn handle_slider_drag(&mut self, x_dip: f32, kind: HitKind) {
            match kind {
                HitKind::SliderDim => {
                    let r = self.slider_dim_rect;
                    let t = ((x_dip - r.left) / (r.right - r.left).max(1.0)).clamp(0.0, 1.0);
                    let pct = (t * 78.0).round() as isize;
                    let _ = PostMessageW(
                        Some(self.owner_hwnd),
                        WM_APP_DASHBOARD_ACTION,
                        WPARAM(DASH_SET_DIM_PERCENT),
                        LPARAM(pct),
                    );
                }
                HitKind::SliderKelvin => {
                    let r = self.slider_kelvin_rect;
                    let t = ((x_dip - r.left) / (r.right - r.left).max(1.0)).clamp(0.0, 1.0);
                    let k = (2700.0 + t * (6500.0 - 2700.0)).round() as isize;
                    let _ = PostMessageW(
                        Some(self.owner_hwnd),
                        WM_APP_DASHBOARD_ACTION,
                        WPARAM(DASH_SET_KELVIN),
                        LPARAM(k),
                    );
                }
                HitKind::SliderPwmFloor => {
                    let r = self.slider_pwm_rect;
                    let t = ((x_dip - r.left) / (r.right - r.left).max(1.0)).clamp(0.0, 1.0);
                    let floor = (35.0 + t * 45.0).round() as isize;
                    let _ = PostMessageW(
                        Some(self.owner_hwnd),
                        WM_APP_DASHBOARD_ACTION,
                        WPARAM(DASH_SET_PWM_FLOOR),
                        LPARAM(floor),
                    );
                }
                _ => {}
            }
        }
    }

    fn make_fmt(
        dwrite: &IDWriteFactory,
        family: windows::core::PCWSTR,
        weight: DWRITE_FONT_WEIGHT,
        size: f32,
        align: DWRITE_TEXT_ALIGNMENT,
    ) -> Result<IDWriteTextFormat, String> {
        let fmt = unsafe {
            dwrite.CreateTextFormat(
                family,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("en-US"),
            )
        }
        .map_err(|e| format!("Dashboard CreateTextFormat failed: {e}"))?;
        unsafe {
            let _ = fmt.SetTextAlignment(align);
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        }
        Ok(fmt)
    }

    unsafe fn draw_text(
        rt: &ID2D1HwndRenderTarget,
        dwrite: &IDWriteFactory,
        fmt: &IDWriteTextFormat,
        text: &str,
        rect: D2D_RECT_F,
        color: Rgba,
    ) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let w = (rect.right - rect.left).max(1.0);
        let h = (rect.bottom - rect.top).max(1.0);
        let Ok(layout): Result<IDWriteTextLayout, _> = dwrite.CreateTextLayout(&wide, fmt, w, h)
        else {
            return;
        };
        if let Ok(typo) = dwrite.CreateTypography() {
            let _ = typo.AddFontFeature(DWRITE_FONT_FEATURE {
                nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
                parameter: 1,
            });
            let _ = layout.SetTypography(
                &typo,
                DWRITE_TEXT_RANGE {
                    startPosition: 0,
                    length: u32::try_from(wide.len()).unwrap_or(0),
                },
            );
        }
        if let Ok(brush) = rt.CreateSolidColorBrush(&to_d2d_color(color, 1.0), None) {
            rt.DrawTextLayout(
                D2D_POINT_2F {
                    x: rect.left,
                    y: rect.top,
                },
                &layout,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
        }
    }

    unsafe fn draw_card(
        rt: &ID2D1HwndRenderTarget,
        rect: D2D_RECT_F,
        radius: f32,
        fill: Rgba,
        outer_stroke: Rgba,
        specular: Rgba,
        light: bool,
    ) {
        let rr = D2D1_ROUNDED_RECT {
            rect,
            radiusX: radius,
            radiusY: radius,
        };
        if let Ok(b) = rt.CreateSolidColorBrush(&to_d2d_color(fill, 1.0), None) {
            rt.FillRoundedRectangle(&rr, &b);
        }
        // Subtle vertical top sheen
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: if light { 0.28 } else { 0.06 },
                },
            },
            D2D1_GRADIENT_STOP {
                position: 0.45,
                color: D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.0,
                },
            },
        ];
        if let Ok(col) = ID2D1RenderTarget::CreateGradientStopCollection(
            rt,
            &stops,
            D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        ) {
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F {
                    x: rect.left,
                    y: rect.top,
                },
                endPoint: D2D_POINT_2F {
                    x: rect.left,
                    y: rect.bottom,
                },
            };
            if let Ok(lb) = rt.CreateLinearGradientBrush(&props, None, &col) {
                rt.FillRoundedRectangle(&rr, &lb);
            }
        }
        if let Ok(sb) = rt.CreateSolidColorBrush(&to_d2d_color(outer_stroke, 1.0), None) {
            rt.DrawRoundedRectangle(&rr, &sb, 1.0, None);
        }
        let inset = radius.min(24.0);
        if rect.right - rect.left > inset * 2.0 {
            if let Ok(sp) = rt.CreateSolidColorBrush(&to_d2d_color(specular, 0.85), None) {
                rt.DrawLine(
                    D2D_POINT_2F {
                        x: rect.left + inset,
                        y: rect.top + 1.0,
                    },
                    D2D_POINT_2F {
                        x: rect.right - inset,
                        y: rect.top + 1.0,
                    },
                    &sp,
                    1.0,
                    None,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_button(
        rt: &ID2D1HwndRenderTarget,
        dwrite: &IDWriteFactory,
        fmt: &IDWriteTextFormat,
        rect: D2D_RECT_F,
        label: &str,
        palette: ThemePalette,
        hovered: bool,
        accent: bool,
        light: bool,
    ) {
        let fill = if accent {
            palette.accent_amber.with_alpha_f32(match (light, hovered) {
                (false, true) => 0.34,
                (false, false) => 0.22,
                (true, true) => 0.30,
                (true, false) => 0.19,
            })
        } else if light {
            Rgba::rgb(255, 255, 255).with_alpha_f32(if hovered { 0.94 } else { 0.72 })
        } else {
            Rgba::rgb(255, 255, 255).with_alpha_f32(if hovered { 0.14 } else { 0.065 })
        };
        let border = if accent {
            palette
                .accent_amber
                .with_alpha_f32(if hovered { 0.92 } else { 0.72 })
        } else if light {
            Rgba::rgb(15, 15, 18).with_alpha_f32(if hovered { 0.24 } else { 0.14 })
        } else {
            Rgba::rgb(255, 255, 255).with_alpha_f32(if hovered { 0.32 } else { 0.14 })
        };
        let specular = if light {
            Rgba::rgb(255, 255, 255).with_alpha_f32(0.95)
        } else {
            Rgba::rgb(255, 255, 255).with_alpha_f32(if hovered { 0.38 } else { 0.24 })
        };
        let pill_r = ((rect.bottom - rect.top) * 0.5).max(RADIUS_BUTTON);
        draw_card(rt, rect, pill_r, fill, border, specular, light);
        let pad_x = ((rect.right - rect.left) * 0.08).clamp(3.0, 10.0);
        let text_rect = D2D_RECT_F {
            left: rect.left + pad_x,
            top: rect.top,
            right: rect.right - pad_x,
            bottom: rect.bottom,
        };
        draw_text(rt, dwrite, fmt, label, text_rect, palette.text_primary);
    }

    unsafe fn draw_slider(
        rt: &ID2D1HwndRenderTarget,
        rect: D2D_RECT_F,
        frac: f32,
        accent: Rgba,
        track_color: Rgba,
        knob_color: Rgba,
        kelvin_gradient: bool,
    ) {
        let cy = (rect.top + rect.bottom) * 0.5;
        let track = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: rect.left,
                top: cy - 3.5,
                right: rect.right,
                bottom: cy + 3.5,
            },
            radiusX: 3.5,
            radiusY: 3.5,
        };
        if kelvin_gradient {
            let stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: to_d2d_color(Rgba::rgb(0xE0, 0x86, 0x3C), 0.95),
                },
                D2D1_GRADIENT_STOP {
                    position: 0.55,
                    color: to_d2d_color(Rgba::rgb(0xF0, 0xC8, 0x98), 0.95),
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: to_d2d_color(Rgba::rgb(0xD8, 0xE6, 0xF8), 0.95),
                },
            ];
            if let Ok(col) = ID2D1RenderTarget::CreateGradientStopCollection(
                rt,
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) {
                let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: D2D_POINT_2F {
                        x: rect.left,
                        y: cy,
                    },
                    endPoint: D2D_POINT_2F {
                        x: rect.right,
                        y: cy,
                    },
                };
                if let Ok(lb) = rt.CreateLinearGradientBrush(&props, None, &col) {
                    rt.FillRoundedRectangle(&track, &lb);
                }
            }
        } else {
            if let Ok(tb) = rt.CreateSolidColorBrush(&to_d2d_color(track_color, 1.4), None) {
                rt.FillRoundedRectangle(&track, &tb);
            }
            let active_w = (rect.right - rect.left) * frac.clamp(0.0, 1.0);
            let active = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: rect.left,
                    top: cy - 3.5,
                    right: rect.left + active_w,
                    bottom: cy + 3.5,
                },
                radiusX: 3.5,
                radiusY: 3.5,
            };
            if let Ok(ab) = rt.CreateSolidColorBrush(&to_d2d_color(accent, 0.95), None) {
                rt.FillRoundedRectangle(&active, &ab);
            }
        }

        let kx = rect.left + (rect.right - rect.left) * frac.clamp(0.0, 1.0);
        if let Ok(halo) = rt.CreateSolidColorBrush(&to_d2d_color(accent, 0.35), None) {
            rt.FillEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: kx, y: cy },
                    radiusX: 11.0,
                    radiusY: 11.0,
                },
                &halo,
            );
        }
        if let Ok(kb) = rt.CreateSolidColorBrush(&to_d2d_color(knob_color, 1.0), None) {
            rt.FillEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: kx, y: cy },
                    radiusX: 7.5,
                    radiusY: 7.5,
                },
                &kb,
            );
        }
    }

    unsafe fn draw_arc(
        rt: &ID2D1HwndRenderTarget,
        cx: f32,
        cy: f32,
        radius: f32,
        fraction: f32,
        brush: &ID2D1SolidColorBrush,
        width: f32,
    ) {
        let count = (72.0 * fraction.clamp(0.0, 1.0)).ceil() as usize;
        if count == 0 {
            return;
        }
        let sweep = fraction.clamp(0.0, 1.0) * 2.0 * PI;
        let start = -PI * 0.5;
        let mut prev = D2D_POINT_2F {
            x: cx + radius * start.cos(),
            y: cy + radius * start.sin(),
        };
        for i in 1..=count {
            let a = start + sweep * (i as f32 / count as f32);
            let next = D2D_POINT_2F {
                x: cx + radius * a.cos(),
                y: cy + radius * a.sin(),
            };
            rt.DrawLine(prev, next, brush, width, None);
            prev = next;
        }
    }

    unsafe fn create_dashboard_grain_brush(
        rt: &ID2D1HwndRenderTarget,
        light_mode: bool,
    ) -> Result<ID2D1BitmapBrush, String> {
        const SIZE: u32 = 128;
        let mut bgra = vec![0u8; (SIZE * SIZE * 4) as usize];
        let mut seed: u32 = 0x9E37_79B9;
        for chunk in bgra.chunks_exact_mut(4) {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let n = (seed & 0xFF) as u8;
            let shade: u8 = if light_mode {
                if n > 140 {
                    24
                } else {
                    0
                }
            } else if n > 128 {
                255
            } else {
                0
            };
            let alpha = ((u32::from(n) * 210) / 255) as u8;
            let premul = ((u32::from(shade) * u32::from(alpha)) / 255) as u8;
            chunk[0] = premul;
            chunk[1] = premul;
            chunk[2] = premul;
            chunk[3] = alpha;
        }
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let bitmap = ID2D1RenderTarget::CreateBitmap(
            rt,
            D2D_SIZE_U {
                width: SIZE,
                height: SIZE,
            },
            Some(bgra.as_ptr().cast()),
            SIZE * 4,
            &props,
        )
        .map_err(|e| format!("grain bitmap: {e}"))?;
        let bb_props = D2D1_BITMAP_BRUSH_PROPERTIES {
            extendModeX: D2D1_EXTEND_MODE_WRAP,
            extendModeY: D2D1_EXTEND_MODE_WRAP,
            interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
        };
        let b_props = D2D1_BRUSH_PROPERTIES {
            opacity: 0.04,
            transform: windows_numerics::Matrix3x2::identity(),
        };
        ID2D1RenderTarget::CreateBitmapBrush(rt, &bitmap, Some(&bb_props), Some(&b_props))
            .map_err(|e| format!("grain brush: {e}"))
    }

    unsafe fn create_radial_glow(
        rt: &ID2D1HwndRenderTarget,
        cx: f32,
        cy: f32,
        radius: f32,
        color: Rgba,
        alpha: f32,
    ) -> Result<ID2D1Brush, String> {
        let inner = to_d2d_color(color, alpha);
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: inner,
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: D2D1_COLOR_F { a: 0.0, ..inner },
            },
        ];
        let col = ID2D1RenderTarget::CreateGradientStopCollection(
            rt,
            &stops,
            D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        )
        .map_err(|e| format!("glow stops: {e}"))?;
        let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center: D2D_POINT_2F { x: cx, y: cy },
            gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
            radiusX: radius,
            radiusY: radius,
        };
        let b: ID2D1RadialGradientBrush = rt
            .CreateRadialGradientBrush(&props, None, &col)
            .map_err(|e| format!("glow radial: {e}"))?;
        b.cast().map_err(|e| format!("cast glow: {e}"))
    }

    fn px_to_dip(px: f32, dpi: f32) -> f32 {
        px * 96.0 / dpi.max(96.0)
    }

    fn format_mm_ss(total_secs: u64) -> String {
        format!("{:02}:{:02}", total_secs / 60, total_secs % 60)
    }

    unsafe extern "system" fn dashboard_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DashboardInner;
        if !ptr.is_null() {
            let inner = &mut *ptr;
            match msg {
                WM_ERASEBKGND => return LRESULT(1),
                WM_SIZE => {
                    let w = (lparam.0 & 0xFFFF) as u32;
                    let h = ((lparam.0 >> 16) & 0xFFFF) as u32;
                    inner.resize(w, h);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    return LRESULT(0);
                }
                WM_PAINT => {
                    let mut ps = PAINTSTRUCT::default();
                    let _ = BeginPaint(hwnd, &mut ps);
                    inner.render();
                    let _ = EndPaint(hwnd, &ps);
                    return LRESULT(0);
                }
                WM_SETCURSOR => {
                    let hit_code = (lparam.0 & 0xFFFF) as u32;
                    if hit_code == 1 {
                        let cursor_id =
                            if inner.hovered_hit.is_some() || inner.dragging_slider.is_some() {
                                IDC_HAND
                            } else {
                                IDC_ARROW
                            };
                        if let Ok(cursor) = LoadCursorW(None, cursor_id) {
                            let _ = SetCursor(Some(cursor));
                            return LRESULT(1);
                        }
                    }
                }
                WM_MOUSEMOVE => {
                    let x = px_to_dip((lparam.0 & 0xFFFF) as i16 as f32, inner.dpi);
                    let y = px_to_dip(((lparam.0 >> 16) & 0xFFFF) as i16 as f32, inner.dpi);
                    if let Some(slider) = inner.dragging_slider {
                        inner.handle_slider_drag(x, slider);
                        return LRESULT(0);
                    }
                    let next = inner.hits.iter().position(|h| h.contains(x, y));
                    if next != inner.hovered_hit {
                        inner.hovered_hit = next;
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                    return LRESULT(0);
                }
                WM_KEYDOWN => {
                    if wparam.0 == usize::from(VK_ESCAPE.0) && inner.show_welcome_modal {
                        inner.show_welcome_modal = false;
                        let _ = PostMessageW(
                            Some(inner.owner_hwnd),
                            WM_APP_DASHBOARD_ACTION,
                            WPARAM(DASH_DISMISS_ONBOARDING),
                            LPARAM(0),
                        );
                        let _ = InvalidateRect(Some(hwnd), None, false);
                        return LRESULT(0);
                    }
                }
                WM_LBUTTONDBLCLK => {
                    let x = px_to_dip((lparam.0 & 0xFFFF) as i16 as f32, inner.dpi);
                    let y = px_to_dip(((lparam.0 >> 16) & 0xFFFF) as i16 as f32, inner.dpi);
                    if y <= TITLEBAR_H_DIP && !inner.hits.iter().any(|h| h.contains(x, y)) {
                        inner.toggle_maximize();
                        return LRESULT(0);
                    }
                }
                WM_LBUTTONDOWN => {
                    let x = px_to_dip((lparam.0 & 0xFFFF) as i16 as f32, inner.dpi);
                    let y = px_to_dip(((lparam.0 >> 16) & 0xFFFF) as i16 as f32, inner.dpi);
                    if let Some(hit) = inner.hits.iter().find(|h| h.contains(x, y)).copied() {
                        match hit.kind {
                            HitKind::Tab(tab) => {
                                inner.tab = tab;
                                inner.hovered_hit = None;
                                let _ = InvalidateRect(Some(hwnd), None, false);
                            }
                            HitKind::SliderDim
                            | HitKind::SliderKelvin
                            | HitKind::SliderPwmFloor => {
                                inner.dragging_slider = Some(hit.kind);
                                SetCapture(hwnd);
                                inner.handle_slider_drag(x, hit.kind);
                            }
                            HitKind::WindowMinimize => {
                                let _ = ShowWindow(hwnd, SW_MINIMIZE);
                            }
                            HitKind::WindowMaximize => {
                                inner.toggle_maximize();
                            }
                            HitKind::WindowClose => {
                                inner.rt = None;
                                inner.grain_brush = None;
                                let _ = ShowWindow(hwnd, SW_HIDE);
                            }
                            HitKind::WelcomeNext => {
                                if inner.welcome_step >= 2 {
                                    inner.show_welcome_modal = false;
                                    let _ = PostMessageW(
                                        Some(inner.owner_hwnd),
                                        WM_APP_DASHBOARD_ACTION,
                                        WPARAM(DASH_DISMISS_ONBOARDING),
                                        LPARAM(0),
                                    );
                                } else {
                                    inner.welcome_step += 1;
                                }
                                let _ = InvalidateRect(Some(hwnd), None, false);
                            }
                            HitKind::WelcomeBack => {
                                inner.welcome_step = inner.welcome_step.saturating_sub(1);
                                let _ = InvalidateRect(Some(hwnd), None, false);
                            }
                            HitKind::WelcomeDismiss => {
                                inner.show_welcome_modal = false;
                                let _ = PostMessageW(
                                    Some(inner.owner_hwnd),
                                    WM_APP_DASHBOARD_ACTION,
                                    WPARAM(DASH_DISMISS_ONBOARDING),
                                    LPARAM(0),
                                );
                                let _ = InvalidateRect(Some(hwnd), None, false);
                            }
                            HitKind::Action { cmd, arg } => {
                                let _ = PostMessageW(
                                    Some(inner.owner_hwnd),
                                    WM_APP_DASHBOARD_ACTION,
                                    WPARAM(cmd),
                                    LPARAM(arg),
                                );
                            }
                        }
                    } else if y <= TITLEBAR_H_DIP {
                        // Native drag support anywhere on the custom Duskpane title bar.
                        let _ = ReleaseCapture();
                        let _ = SendMessageW(
                            hwnd,
                            WM_NCLBUTTONDOWN,
                            Some(WPARAM(HTCAPTION as usize)),
                            Some(LPARAM(0)),
                        );
                    }
                    return LRESULT(0);
                }
                WM_LBUTTONUP => {
                    if inner.dragging_slider.is_some() {
                        inner.dragging_slider = None;
                        let _ = ReleaseCapture();
                    }
                    return LRESULT(0);
                }
                WM_CLOSE => {
                    // Closing the Dashboard releases its D2D render target and hides to tray.
                    inner.rt = None;
                    inner.grain_brush = None;
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    return LRESULT(0);
                }
                _ => {}
            }
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

pub use imp::{
    DashboardModel, DashboardWindow, DASH_CHECK_UPDATES, DASH_CYCLE_GLASS, DASH_DISMISS_ONBOARDING,
    DASH_EXPORT_CONFIG, DASH_IMPORT_CONFIG, DASH_PANIC_RESET, DASH_PREVIEW_PILL,
    DASH_REOPEN_ONBOARDING, DASH_RESET_DEFAULTS, DASH_SET_DIM_PERCENT, DASH_SET_KELVIN,
    DASH_SET_PROFILE, DASH_SET_PWM_FLOOR, DASH_STEP_BREAK_SEC, DASH_STEP_HEADS_UP,
    DASH_STEP_WORK_MIN, DASH_TAKE_BREAK, DASH_TOGGLE_AUTOSTART, DASH_TOGGLE_CIRCADIAN,
    DASH_TOGGLE_DDC, DASH_TOGGLE_PAUSE, DASH_TOGGLE_SMART_DND, DASH_TOGGLE_SMART_FS,
    DASH_TOGGLE_THEME, DASH_TOGGLE_WARMTH, WM_APP_DASHBOARD_ACTION,
};
