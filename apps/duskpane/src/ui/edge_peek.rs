//! Subtle right-edge hover-peek status overlay.
//!
//! Renders a tiny translucent vertical status line flush against the right edge
//! of the primary monitor work area. Moving the cursor over the line expands a
//! compact frosted status card with the live countdown and quick Break / Pause /
//! Open actions. Automatically collapses on mouse leave and hides during
//! fullscreen apps or active break overlays.

#[allow(unsafe_code)]
mod imp {
    use duskpane_compose::{AccessibilityFlags, Rgba, ThemeMode, ThemePalette};
    use duskpane_core::{BreakPhase, PauseReason};
    use windows::core::w;
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Direct2D::Common::{
        D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_U,
    };
    use windows::Win32::Graphics::Direct2D::{
        D2D1CreateFactory, ID2D1Factory1, ID2D1HwndRenderTarget, D2D1_DRAW_TEXT_OPTIONS_NONE,
        D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_HWND_RENDER_TARGET_PROPERTIES,
        D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
        D2D1_ROUNDED_RECT,
    };
    use windows::Win32::Graphics::DirectWrite::{
        DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout,
        DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
        DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_MEDIUM,
        DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT,
        DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_RANGE,
    };
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, CreateRoundRectRgn, CreateSolidBrush, DeleteObject, EndPaint, FillRect,
        GetMonitorInfoW, InvalidateRect, MonitorFromPoint, SetWindowRgn, MONITORINFO,
        MONITOR_DEFAULTTOPRIMARY, PAINTSTRUCT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Controls::WM_MOUSELEAVE;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, LoadCursorW,
        PostMessageW, RegisterClassExW, SetCursor, SetWindowLongPtrW, SetWindowPos, ShowWindow,
        GWLP_USERDATA, HWND_TOPMOST, IDC_ARROW, IDC_HAND, SWP_NOACTIVATE, SW_HIDE,
        SW_SHOWNOACTIVATE, WM_APP, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT,
        WM_SETCURSOR, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };
    use windows_numerics::Vector2 as D2D_POINT_2F;

    use crate::ui::dcomp::{configure_dwm_glass, to_d2d_color, window_dpi};

    const PEEK_CLASS: windows::core::PCWSTR = w!("DuskpaneEdgePeekWindow");

    /// Custom message posted when a user clicks a quick action inside the hover-peek card.
    pub const WM_APP_PEEK_ACTION: u32 = WM_APP + 0x24;

    pub const PEEK_ACTION_BREAK: usize = 1;
    pub const PEEK_ACTION_TOGGLE_PAUSE: usize = 2;
    pub const PEEK_ACTION_OPEN_DASH: usize = 3;

    const COLLAPSED_W: i32 = 10;
    const COLLAPSED_H: i32 = 64;
    const EXPANDED_W: i32 = 228;
    const EXPANDED_H: i32 = 106;

    #[derive(Debug, Clone, Copy)]
    pub struct EdgePeekModel {
        pub phase: BreakPhase,
        pub warmth_enabled: bool,
        pub theme: ThemeMode,
        pub a11y: AccessibilityFlags,
    }

    #[derive(Debug, Clone, Copy)]
    struct PeekHit {
        rect: D2D_RECT_F,
        action: usize,
    }

    impl PeekHit {
        fn contains(&self, x: f32, y: f32) -> bool {
            x >= self.rect.left
                && x <= self.rect.right
                && y >= self.rect.top
                && y <= self.rect.bottom
        }
    }

    struct EdgePeekInner {
        owner_hwnd: HWND,
        hwnd: HWND,
        d2d_factory: ID2D1Factory1,
        dwrite: IDWriteFactory,
        rt: Option<ID2D1HwndRenderTarget>,
        fmt_label: IDWriteTextFormat,
        fmt_timer: IDWriteTextFormat,
        fmt_btn: IDWriteTextFormat,
        model: EdgePeekModel,
        expanded: bool,
        tracking_leave: bool,
        hits: Vec<PeekHit>,
        hovered_hit: Option<usize>,
        last_theme: Option<ThemeMode>,
        visible: bool,
    }

    /// Owns the ambient right-edge hover-peek window.
    pub struct EdgePeekWindow {
        hwnd: HWND,
        inner: *mut EdgePeekInner,
    }

    impl EdgePeekWindow {
        pub fn new(owner_hwnd: HWND, initial: EdgePeekModel) -> Result<Self, String> {
            let d2d_factory: ID2D1Factory1 =
                unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
                    .map_err(|e| format!("EdgePeek D2D1CreateFactory failed: {e}"))?;
            let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }
                .map_err(|e| format!("EdgePeek DWriteCreateFactory failed: {e}"))?;

            let hmodule = unsafe { GetModuleHandleW(None) }
                .map_err(|e| format!("GetModuleHandleW failed: {e}"))?;
            let hinstance: HINSTANCE = hmodule.into();

            let wc = WNDCLASSEXW {
                cbSize: u32::try_from(std::mem::size_of::<WNDCLASSEXW>()).unwrap_or(80),
                lpfnWndProc: Some(peek_wnd_proc),
                hInstance: hinstance,
                lpszClassName: PEEK_CLASS,
                ..Default::default()
            };
            unsafe {
                let _ = RegisterClassExW(&wc);
            }

            let work = primary_work_area();
            let x = work.right - COLLAPSED_W;
            let y = work.top + (work.bottom - work.top - COLLAPSED_H) / 2;

            let hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    PEEK_CLASS,
                    w!("Duskpane Status"),
                    WS_POPUP,
                    x,
                    y,
                    COLLAPSED_W,
                    COLLAPSED_H,
                    None,
                    None,
                    Some(hinstance),
                    None,
                )
            }
            .map_err(|e| format!("CreateWindowExW EdgePeek failed: {e}"))?;

            let text = w!("Segoe UI Variable Text");
            let display = w!("Segoe UI Variable Display");

            let inner = Box::into_raw(Box::new(EdgePeekInner {
                owner_hwnd,
                hwnd,
                d2d_factory,
                fmt_label: make_fmt(
                    &dwrite,
                    text,
                    DWRITE_FONT_WEIGHT_SEMI_BOLD,
                    12.5,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                )?,
                fmt_timer: make_fmt(
                    &dwrite,
                    display,
                    DWRITE_FONT_WEIGHT_SEMI_BOLD,
                    16.0,
                    DWRITE_TEXT_ALIGNMENT_TRAILING,
                )?,
                fmt_btn: make_fmt(
                    &dwrite,
                    text,
                    DWRITE_FONT_WEIGHT_MEDIUM,
                    11.8,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                )?,
                dwrite,
                rt: None,
                model: initial,
                expanded: false,
                tracking_leave: false,
                hits: Vec::with_capacity(4),
                hovered_hit: None,
                last_theme: None,
                visible: false,
            }));

            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, inner as isize);
                (*inner).sync_dwm();
            }

            Ok(Self { hwnd, inner })
        }

        /// Updates live phase/theme state and hides during fullscreen apps or active breaks.
        pub fn update(&self, model: EdgePeekModel) {
            unsafe {
                let inner = &mut *self.inner;
                inner.model = model;
                let should_hide = matches!(
                    model.phase,
                    BreakPhase::BreakActive { .. }
                        | BreakPhase::Paused {
                            reason: PauseReason::SmartFullscreen
                        }
                );

                if should_hide {
                    if inner.visible {
                        inner.expanded = false;
                        inner.rt = None;
                        inner.visible = false;
                        let _ = ShowWindow(self.hwnd, SW_HIDE);
                    }
                    return;
                }

                if !inner.visible {
                    inner.visible = true;
                    inner.apply_geometry();
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                }

                inner.sync_dwm();
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
        }
    }

    impl Drop for EdgePeekWindow {
        fn drop(&mut self) {
            unsafe {
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                let _ = DestroyWindow(self.hwnd);
                if !self.inner.is_null() {
                    drop(Box::from_raw(self.inner));
                    self.inner = core::ptr::null_mut();
                }
            }
        }
    }

    impl EdgePeekInner {
        fn sync_dwm(&mut self) {
            if self.last_theme == Some(self.model.theme) {
                return;
            }
            configure_dwm_glass(self.hwnd, self.model.theme, self.model.a11y, true);
            self.last_theme = Some(self.model.theme);
        }

        unsafe fn apply_geometry(&mut self) {
            let work = primary_work_area();
            let (w, h) = if self.expanded {
                (EXPANDED_W, EXPANDED_H)
            } else {
                (COLLAPSED_W, COLLAPSED_H)
            };
            let margin = if self.expanded { 10 } else { 0 };
            let x = work.right - w - margin;
            let y = work.top + (work.bottom - work.top - h) / 2;
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
            let r = if self.expanded { 14 } else { 8 };
            let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, r, r);
            if !rgn.is_invalid() {
                let _ = SetWindowRgn(self.hwnd, Some(rgn), true);
            }
            if let Some(rt) = &self.rt {
                let _ = rt.Resize(&D2D_SIZE_U {
                    width: w.max(1) as u32,
                    height: h.max(1) as u32,
                });
            }
        }

        unsafe fn set_expanded(&mut self, expanded: bool) {
            if self.expanded == expanded {
                return;
            }
            self.expanded = expanded;
            self.hovered_hit = None;
            if !expanded {
                // Release Direct2D GPU context immediately when collapsed back to the edge line.
                self.rt = None;
            }
            self.apply_geometry();
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }

        unsafe fn ensure_rt(&mut self) -> Result<(), String> {
            if self.rt.is_some() {
                return Ok(());
            }
            let dpi = window_dpi(self.hwnd);
            let (w, h) = if self.expanded {
                (EXPANDED_W, EXPANDED_H)
            } else {
                (COLLAPSED_W, COLLAPSED_H)
            };
            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: dpi,
                dpiY: dpi,
                ..Default::default()
            };
            let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd: self.hwnd,
                pixelSize: D2D_SIZE_U {
                    width: w.max(1) as u32,
                    height: h.max(1) as u32,
                },
                presentOptions: D2D1_PRESENT_OPTIONS_NONE,
            };
            let rt = self
                .d2d_factory
                .CreateHwndRenderTarget(&rt_props, &hwnd_props)
                .map_err(|e| format!("EdgePeek CreateHwndRenderTarget: {e}"))?;
            self.rt = Some(rt);
            Ok(())
        }

        unsafe fn render_collapsed_gdi(&self, hdc: windows::Win32::Graphics::Gdi::HDC) {
            let palette = ThemePalette::resolve(self.model.theme, self.model.a11y);
            let light = matches!(self.model.theme, ThemeMode::LightDaytime);
            let status_color = match self.model.phase {
                BreakPhase::Working { .. } if self.model.warmth_enabled => palette.accent_amber,
                BreakPhase::Working { .. } | BreakPhase::Cooldown { .. } => palette.accent_sage,
                BreakPhase::HeadsUp { .. } | BreakPhase::BreakActive { .. } => palette.accent_amber,
                BreakPhase::Paused {
                    reason: PauseReason::SafeMode,
                } => palette.accent_cinnabar,
                BreakPhase::Paused { .. } => palette.chrome_silver,
            };
            let bg_ref = if light {
                0x00FA_F5F5u32
            } else {
                0x0018_1312u32
            };
            let dot_ref = u32::from(status_color.r)
                | (u32::from(status_color.g) << 8)
                | (u32::from(status_color.b) << 16);
            let bg_brush = CreateSolidBrush(windows::Win32::Foundation::COLORREF(bg_ref));
            let dot_brush = CreateSolidBrush(windows::Win32::Foundation::COLORREF(dot_ref));
            let bg_rc = RECT {
                left: 0,
                top: 0,
                right: COLLAPSED_W,
                bottom: COLLAPSED_H,
            };
            let _ = FillRect(hdc, &bg_rc, bg_brush);
            let bar_rc = RECT {
                left: 3,
                top: 10,
                right: COLLAPSED_W - 3,
                bottom: COLLAPSED_H - 10,
            };
            let _ = FillRect(hdc, &bar_rc, dot_brush);
            let _ = DeleteObject(bg_brush.into());
            let _ = DeleteObject(dot_brush.into());
        }

        unsafe fn render(&mut self) {
            if self.ensure_rt().is_err() {
                return;
            }
            let Some(rt) = self.rt.clone() else {
                return;
            };
            let size = rt.GetSize();
            let w = size.width.max(4.0);
            let h = size.height.max(16.0);
            let light = matches!(self.model.theme, ThemeMode::LightDaytime);
            let palette = ThemePalette::resolve(self.model.theme, self.model.a11y);

            let (status_label, status_color, countdown) = match self.model.phase {
                BreakPhase::Working { remaining_secs, .. } => {
                    let label = if self.model.warmth_enabled {
                        "Warmth Active"
                    } else {
                        "Protecting Eyes"
                    };
                    let color = if self.model.warmth_enabled {
                        palette.accent_amber
                    } else {
                        palette.accent_sage
                    };
                    (
                        label,
                        color,
                        format!("{:02}:{:02}", remaining_secs / 60, remaining_secs % 60),
                    )
                }
                BreakPhase::HeadsUp { remaining_secs, .. } => (
                    "Break Soon",
                    palette.accent_amber,
                    format!("00:{:02}", remaining_secs),
                ),
                BreakPhase::Cooldown { remaining_secs } => (
                    "Cooldown",
                    palette.accent_sage,
                    format!("00:{:02}", remaining_secs),
                ),
                BreakPhase::Paused {
                    reason: PauseReason::SafeMode,
                } => ("Safe Mode", palette.accent_cinnabar, "Paused".to_owned()),
                BreakPhase::Paused { .. } => ("Paused", palette.chrome_silver, "Paused".to_owned()),
                BreakPhase::BreakActive { remaining_secs, .. } => (
                    "Resting",
                    palette.accent_amber,
                    format!("00:{:02}", remaining_secs),
                ),
            };

            self.hits.clear();
            rt.BeginDraw();

            if !self.expanded {
                let bg = if light {
                    Rgba::rgb(245, 245, 250).with_alpha_f32(0.86)
                } else {
                    Rgba::rgb(18, 19, 24).with_alpha_f32(0.88)
                };
                rt.Clear(Some(&to_d2d_color(bg, 1.0)));

                // Subtle vertical glowing indicator line
                let bar = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: (w - 4.0) * 0.5,
                        top: 10.0,
                        right: (w + 4.0) * 0.5,
                        bottom: h - 10.0,
                    },
                    radiusX: 2.0,
                    radiusY: 2.0,
                };
                if let Ok(b) = rt.CreateSolidColorBrush(&to_d2d_color(status_color, 0.95), None) {
                    rt.FillRoundedRectangle(&bar, &b);
                }
            } else {
                let bg = if light {
                    Rgba::rgb(248, 249, 253).with_alpha_f32(0.95)
                } else {
                    Rgba::rgb(18, 19, 26).with_alpha_f32(0.94)
                };
                rt.Clear(Some(&to_d2d_color(bg, 1.0)));

                let border = if light {
                    Rgba::rgb(15, 15, 18).with_alpha_f32(0.14)
                } else {
                    Rgba::rgb(255, 255, 255).with_alpha_f32(0.16)
                };
                if let Ok(sb) = rt.CreateSolidColorBrush(&to_d2d_color(border, 1.0), None) {
                    rt.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: 1.0,
                                top: 1.0,
                                right: w - 1.0,
                                bottom: h - 1.0,
                            },
                            radiusX: 12.0,
                            radiusY: 12.0,
                        },
                        &sb,
                        1.0,
                        None,
                    );
                }

                // Status dot
                if let Ok(db) = rt.CreateSolidColorBrush(&to_d2d_color(status_color, 1.0), None) {
                    rt.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: 18.0, y: 24.0 },
                            radiusX: 4.5,
                            radiusY: 4.5,
                        },
                        &db,
                    );
                }
                draw_text(
                    &rt,
                    &self.dwrite,
                    &self.fmt_label,
                    status_label,
                    D2D_RECT_F {
                        left: 30.0,
                        top: 10.0,
                        right: w - 76.0,
                        bottom: 38.0,
                    },
                    palette.text_primary,
                );
                draw_text(
                    &rt,
                    &self.dwrite,
                    &self.fmt_timer,
                    &countdown,
                    D2D_RECT_F {
                        left: w - 82.0,
                        top: 10.0,
                        right: w - 14.0,
                        bottom: 38.0,
                    },
                    status_color,
                );

                // Quick action pills
                let paused = matches!(self.model.phase, BreakPhase::Paused { .. });
                let bw = (w - 28.0 - 12.0) / 3.0;
                let by = 56.0;
                let bh = 32.0;
                let buttons = [
                    ("Break", PEEK_ACTION_BREAK, true),
                    (
                        if paused { "Resume" } else { "Pause" },
                        PEEK_ACTION_TOGGLE_PAUSE,
                        false,
                    ),
                    ("Open", PEEK_ACTION_OPEN_DASH, false),
                ];
                for (i, (label, action, accent)) in buttons.iter().enumerate() {
                    let r = D2D_RECT_F {
                        left: 14.0 + (i as f32) * (bw + 6.0),
                        top: by,
                        right: 14.0 + (i as f32) * (bw + 6.0) + bw,
                        bottom: by + bh,
                    };
                    let idx = self.hits.len();
                    self.hits.push(PeekHit {
                        rect: r,
                        action: *action,
                    });
                    let hov = self.hovered_hit == Some(idx);
                    let fill = if *accent {
                        palette
                            .accent_amber
                            .with_alpha_f32(if hov { 0.34 } else { 0.22 })
                    } else if light {
                        Rgba::rgb(255, 255, 255).with_alpha_f32(if hov { 0.96 } else { 0.78 })
                    } else {
                        Rgba::rgb(255, 255, 255).with_alpha_f32(if hov { 0.16 } else { 0.08 })
                    };
                    let stroke = if *accent {
                        palette.accent_amber.with_alpha_f32(0.80)
                    } else if light {
                        Rgba::rgb(15, 15, 18).with_alpha_f32(0.16)
                    } else {
                        Rgba::rgb(255, 255, 255).with_alpha_f32(0.16)
                    };
                    let rr = D2D1_ROUNDED_RECT {
                        rect: r,
                        radiusX: bh * 0.5,
                        radiusY: bh * 0.5,
                    };
                    if let Ok(fb) = rt.CreateSolidColorBrush(&to_d2d_color(fill, 1.0), None) {
                        rt.FillRoundedRectangle(&rr, &fb);
                    }
                    if let Ok(sb) = rt.CreateSolidColorBrush(&to_d2d_color(stroke, 1.0), None) {
                        rt.DrawRoundedRectangle(&rr, &sb, 1.0, None);
                    }
                    draw_text(
                        &rt,
                        &self.dwrite,
                        &self.fmt_btn,
                        label,
                        r,
                        palette.text_primary,
                    );
                }
            }

            if rt.EndDraw(None, None).is_err() {
                self.rt = None;
            }
        }
    }

    fn primary_work_area() -> RECT {
        let mon = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
        let mut mi = MONITORINFO {
            cbSize: u32::try_from(std::mem::size_of::<MONITORINFO>()).unwrap_or(40),
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(mon, &mut mi) }.as_bool() {
            mi.rcWork
        } else {
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            }
        }
    }

    fn make_fmt(
        dwrite: &IDWriteFactory,
        family: windows::core::PCWSTR,
        weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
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
        .map_err(|e| format!("EdgePeek CreateTextFormat: {e}"))?;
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

    unsafe extern "system" fn peek_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut EdgePeekInner;
        if !ptr.is_null() {
            let inner = &mut *ptr;
            match msg {
                WM_ERASEBKGND => return LRESULT(1),
                WM_PAINT => {
                    let mut ps = PAINTSTRUCT::default();
                    let hdc = BeginPaint(hwnd, &mut ps);
                    if inner.expanded {
                        inner.render();
                    } else {
                        inner.render_collapsed_gdi(hdc);
                    }
                    let _ = EndPaint(hwnd, &ps);
                    return LRESULT(0);
                }
                WM_SETCURSOR => {
                    let hit_code = (lparam.0 & 0xFFFF) as u32;
                    if hit_code == 1 {
                        let cid = if !inner.expanded || inner.hovered_hit.is_some() {
                            IDC_HAND
                        } else {
                            IDC_ARROW
                        };
                        if let Ok(c) = LoadCursorW(None, cid) {
                            let _ = SetCursor(Some(c));
                            return LRESULT(1);
                        }
                    }
                }
                WM_MOUSEMOVE => {
                    if !inner.tracking_leave {
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: u32::try_from(std::mem::size_of::<TRACKMOUSEEVENT>())
                                .unwrap_or(24),
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        if TrackMouseEvent(&mut tme).is_ok() {
                            inner.tracking_leave = true;
                        }
                    }
                    if !inner.expanded {
                        inner.set_expanded(true);
                        return LRESULT(0);
                    }
                    let dpi = window_dpi(hwnd);
                    let x = ((lparam.0 & 0xFFFF) as i16 as f32) * 96.0 / dpi.max(96.0);
                    let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as f32) * 96.0 / dpi.max(96.0);
                    let next = inner.hits.iter().position(|h| h.contains(x, y));
                    if next != inner.hovered_hit {
                        inner.hovered_hit = next;
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                    return LRESULT(0);
                }
                WM_MOUSELEAVE => {
                    inner.tracking_leave = false;
                    inner.set_expanded(false);
                    return LRESULT(0);
                }
                WM_LBUTTONDOWN => {
                    if !inner.expanded {
                        inner.set_expanded(true);
                        return LRESULT(0);
                    }
                    let dpi = window_dpi(hwnd);
                    let x = ((lparam.0 & 0xFFFF) as i16 as f32) * 96.0 / dpi.max(96.0);
                    let y = (((lparam.0 >> 16) & 0xFFFF) as i16 as f32) * 96.0 / dpi.max(96.0);
                    if let Some(hit) = inner.hits.iter().find(|h| h.contains(x, y)).copied() {
                        let _ = PostMessageW(
                            Some(inner.owner_hwnd),
                            WM_APP_PEEK_ACTION,
                            WPARAM(hit.action),
                            LPARAM(0),
                        );
                    }
                    return LRESULT(0);
                }
                _ => {}
            }
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

pub use imp::{
    EdgePeekModel, EdgePeekWindow, PEEK_ACTION_BREAK, PEEK_ACTION_OPEN_DASH,
    PEEK_ACTION_TOGGLE_PAUSE, WM_APP_PEEK_ACTION,
};
