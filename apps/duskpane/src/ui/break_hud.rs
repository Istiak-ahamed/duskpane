//! Choreographed iOS 27 Liquid Glass Break Overlay & Pre-Break Heads-Up Pill.
//!
//! Rendered natively with DirectComposition + Direct2D + DirectWrite + Windows 11 DWM
//! transient backdrop blur (zero WebView, zero Electron, zero idle CPU).

#[allow(unsafe_code)]
mod imp {
    use std::f32::consts::PI;

    use duskpane_compose::{
        resolve_glass_spec, AccessibilityFlags, GlassMaterial, GlassSpec, Rgba, ThemeMode,
        ThemePalette, RADIUS_BUTTON, RADIUS_PILL, RADIUS_WINDOW,
    };
    use duskpane_core::BreakPhase;
    use duskpane_motion::{sample_break_bloom, sample_heads_up_pill, SpringConfig, SpringState};
    use windows::core::{w, Interface};
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Direct2D::Common::{
        D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D_RECT_F,
    };
    use windows::Win32::Graphics::Direct2D::{
        ID2D1Brush, ID2D1DeviceContext, ID2D1LinearGradientBrush, ID2D1RadialGradientBrush,
        ID2D1RenderTarget, ID2D1SolidColorBrush, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE,
        D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
        D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
    };
    use windows::Win32::Graphics::DirectWrite::{
        IDWriteTextFormat, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
        DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, GetWindowLongPtrW,
        PostMessageW, RegisterClassExW, SetWindowLongPtrW, SetWindowPos, ShowWindow,
        SystemParametersInfoW, GWLP_USERDATA, HWND_TOPMOST, SM_CXSCREEN, SM_CYSCREEN,
        SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WM_APP, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEMOVE,
        WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_POPUP,
    };
    use windows_numerics::Vector2 as D2D_POINT_2F;

    use crate::platform::overlay::taskbar_safe_virtual_rect;
    use crate::ui::dcomp::{
        create_grain_brush, to_d2d_color, window_dpi, GpuCompositor, WindowSurface,
    };

    const PILL_CLASS: windows::core::PCWSTR = w!("DuskpaneHeadsUpPillWindow");
    const BREAK_CLASS: windows::core::PCWSTR = w!("DuskpaneBreakOverlayWindow");

    /// Custom message sent from HUD windows back to the main controller window.
    pub const WM_APP_HUD_ACTION: u32 = WM_APP + 0x21;

    /// Interactive actions triggered by clicking HUD controls or pressing Esc.
    pub const HUD_ACTION_SNOOZE: usize = 1;
    pub const HUD_ACTION_SKIP: usize = 2;
    pub const HUD_ACTION_START_NOW: usize = 3;

    const PILL_W_DIP: f32 = 324.0;
    const PILL_H_DIP: f32 = 66.0;
    const PILL_BODY_H_DIP: f32 = 50.0;

    #[derive(Debug, Clone, Copy, Default)]
    struct HitRect {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        action: usize,
        enabled: bool,
    }

    impl HitRect {
        fn contains(&self, x: f32, y: f32) -> bool {
            self.enabled && x >= self.left && x <= self.right && y >= self.top && y <= self.bottom
        }
    }

    struct HudInputState {
        owner_hwnd: HWND,
        allow_escape_skip: bool,
        dpi: f32,
        buttons: [HitRect; 2],
        hovered_idx: Option<usize>,
    }

    /// Snapshot of app state rendered by the Liquid Glass HUD.
    #[derive(Debug, Clone, Copy)]
    pub struct HudRenderParams {
        pub phase: BreakPhase,
        pub total_break_secs: u64,
        pub snooze_mins: u64,
        pub can_snooze: bool,
        pub theme: ThemeMode,
        pub material: GlassMaterial,
        pub a11y: AccessibilityFlags,
    }

    /// Manages both the floating pre-break heads-up pill and the full-screen calm break sanctuary.
    pub struct BreakHudController {
        gpu: GpuCompositor,
        pill_hwnd: HWND,
        pill_surface: WindowSurface,
        pill_input: *mut HudInputState,
        pill_visible: bool,
        pill_spring: SpringState,

        break_hwnd: HWND,
        break_surface: WindowSurface,
        break_input: *mut HudInputState,
        break_visible: bool,
        break_elapsed_ms: f32,
        breath_clock_secs: f32,

        last_theme: Option<ThemeMode>,
        last_reduce_transparency: Option<bool>,

        fmt_title: IDWriteTextFormat,
        fmt_subtitle: IDWriteTextFormat,
        fmt_timer: IDWriteTextFormat,
        fmt_button: IDWriteTextFormat,
        fmt_caption: IDWriteTextFormat,
        fmt_pill: IDWriteTextFormat,
        fmt_pill_btn: IDWriteTextFormat,
    }

    impl BreakHudController {
        pub fn new(owner_hwnd: HWND) -> Result<Self, String> {
            let gpu = GpuCompositor::new()?;
            let hmodule = unsafe { GetModuleHandleW(None) }
                .map_err(|e| format!("GetModuleHandleW failed: {e}"))?;
            let hinstance: HINSTANCE = hmodule.into();

            register_hud_class(hinstance, PILL_CLASS);
            register_hud_class(hinstance, BREAK_CLASS);

            let (pill_x, pill_y, pill_w, pill_h) = compute_pill_rect_px(96.0);
            let pill_hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                    PILL_CLASS,
                    w!("Duskpane Heads-Up"),
                    WS_POPUP,
                    pill_x,
                    pill_y,
                    pill_w,
                    pill_h,
                    None,
                    None,
                    Some(hinstance),
                    None,
                )
            }
            .map_err(|e| format!("CreateWindowExW pill failed: {e}"))?;

            let pill_dpi = window_dpi(pill_hwnd);
            let (px, py, pw, ph) = compute_pill_rect_px(pill_dpi);
            unsafe {
                let _ = SetWindowPos(
                    pill_hwnd,
                    Some(HWND_TOPMOST),
                    px,
                    py,
                    pw,
                    ph,
                    SWP_NOACTIVATE,
                );
            }

            let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
            let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1);
            let break_hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                    BREAK_CLASS,
                    w!("Duskpane Eyes-Closed Rest"),
                    WS_POPUP,
                    0,
                    0,
                    screen_w,
                    screen_h,
                    None,
                    None,
                    Some(hinstance),
                    None,
                )
            }
            .map_err(|e| format!("CreateWindowExW break overlay failed: {e}"))?;

            let pill_input = Box::into_raw(Box::new(HudInputState {
                owner_hwnd,
                allow_escape_skip: false,
                dpi: pill_dpi,
                buttons: [HitRect::default(); 2],
                hovered_idx: None,
            }));
            let break_input = Box::into_raw(Box::new(HudInputState {
                owner_hwnd,
                allow_escape_skip: true,
                dpi: window_dpi(break_hwnd),
                buttons: [HitRect::default(); 2],
                hovered_idx: None,
            }));
            unsafe {
                SetWindowLongPtrW(pill_hwnd, GWLP_USERDATA, pill_input as isize);
                SetWindowLongPtrW(break_hwnd, GWLP_USERDATA, break_input as isize);
            }

            let pill_surface = gpu.bind_window(pill_hwnd, pw as u32, ph as u32)?;
            let break_surface = gpu.bind_window(break_hwnd, screen_w as u32, screen_h as u32)?;

            let display_font = w!("Segoe UI Variable Display");
            let text_font = w!("Segoe UI Variable Text");

            let fmt_title = gpu.create_text_format(
                display_font,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                22.0,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            let fmt_subtitle = gpu.create_text_format(
                text_font,
                DWRITE_FONT_WEIGHT_NORMAL,
                13.5,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            let fmt_timer = gpu.create_text_format(
                display_font,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                34.0,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            let fmt_button = gpu.create_text_format(
                text_font,
                DWRITE_FONT_WEIGHT_MEDIUM,
                13.0,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            let fmt_caption = gpu.create_text_format(
                text_font,
                DWRITE_FONT_WEIGHT_NORMAL,
                11.5,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            let fmt_pill = gpu.create_text_format(
                text_font,
                DWRITE_FONT_WEIGHT_MEDIUM,
                13.0,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
            let fmt_pill_btn = gpu.create_text_format(
                text_font,
                DWRITE_FONT_WEIGHT_MEDIUM,
                12.0,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;

            Ok(Self {
                gpu,
                pill_hwnd,
                pill_surface,
                pill_input,
                pill_visible: false,
                pill_spring: SpringState::new(0.0),

                break_hwnd,
                break_surface,
                break_input,
                break_visible: false,
                break_elapsed_ms: 0.0,
                breath_clock_secs: 0.0,

                last_theme: None,
                last_reduce_transparency: None,

                fmt_title,
                fmt_subtitle,
                fmt_timer,
                fmt_button,
                fmt_caption,
                fmt_pill,
                fmt_pill_btn,
            })
        }

        /// Returns `true` while any HUD surface requires 60fps animation frames.
        /// Returning `false` allows the message pump to kill the animation timer (0% idle CPU).
        #[must_use]
        pub fn needs_animation(&self) -> bool {
            self.pill_visible || self.break_visible
        }

        /// Immediately hides all HUD surfaces (used by panic kill-switch & safe mode).
        pub fn hide_all(&mut self) {
            self.hide_pill();
            self.hide_break();
        }

        /// Synchronizes visibility, springs, bloom ramp, and renders the active HUD frame.
        pub fn update_and_render(&mut self, dt_secs: f32, params: HudRenderParams) {
            self.sync_dwm_attributes(params.theme, params.a11y);

            match params.phase {
                BreakPhase::HeadsUp { remaining_secs, .. } => {
                    self.hide_break();
                    self.ensure_pill_visible();
                    self.pill_spring.set_target(1.0);
                    let spring_p = if params.a11y.reduced_motion {
                        self.pill_spring.snap_to(1.0);
                        1.0
                    } else {
                        self.pill_spring
                            .step(SpringConfig::heads_up_enter(), dt_secs)
                    };
                    self.breath_clock_secs = (self.breath_clock_secs + dt_secs) % 60.0;
                    let _ = self.render_pill(spring_p, remaining_secs, params);
                }
                BreakPhase::BreakActive {
                    elapsed_secs,
                    remaining_secs,
                } => {
                    self.hide_pill();
                    self.ensure_break_visible();
                    self.break_elapsed_ms =
                        (self.break_elapsed_ms + dt_secs * 1000.0).min(10_000.0);
                    self.breath_clock_secs = (self.breath_clock_secs + dt_secs) % 60.0;
                    let _ = self.render_break_overlay(elapsed_secs, remaining_secs, params);
                }
                BreakPhase::Working { .. }
                | BreakPhase::Cooldown { .. }
                | BreakPhase::Paused { .. } => {
                    self.hide_all();
                }
            }
        }

        fn sync_dwm_attributes(&mut self, theme: ThemeMode, a11y: AccessibilityFlags) {
            if self.last_theme == Some(theme)
                && self.last_reduce_transparency == Some(a11y.reduce_transparency)
            {
                return;
            }
            // Borderless DirectComposition (`WS_EX_NOREDIRECTIONBITMAP`) surfaces composite
            // directly with premultiplied alpha without conflicting DWM system backdrop styles.
            self.last_theme = Some(theme);
            self.last_reduce_transparency = Some(a11y.reduce_transparency);
        }

        fn ensure_pill_visible(&mut self) {
            if !self.pill_visible {
                self.pill_spring.snap_to(0.0);
                let dpi = window_dpi(self.pill_hwnd);
                let (x, y, w, h) = compute_pill_rect_px(dpi);
                let _ = self
                    .gpu
                    .resize_surface(&mut self.pill_surface, w as u32, h as u32);
                unsafe {
                    (*self.pill_input).dpi = dpi;
                    (*self.pill_input).hovered_idx = None;
                    let _ = SetWindowPos(
                        self.pill_hwnd,
                        Some(HWND_TOPMOST),
                        x,
                        y,
                        w,
                        h,
                        SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                    let _ = ShowWindow(self.pill_hwnd, SW_SHOWNOACTIVATE);
                }
                self.pill_visible = true;
            }
        }

        fn hide_pill(&mut self) {
            if self.pill_visible {
                unsafe {
                    let _ = ShowWindow(self.pill_hwnd, SW_HIDE);
                }
                self.pill_visible = false;
                self.pill_spring.snap_to(0.0);
            }
        }

        fn ensure_break_visible(&mut self) {
            if !self.break_visible {
                self.break_elapsed_ms = 0.0;
                self.breath_clock_secs = 0.0;
                let (vx, vy, vw, vh) = taskbar_safe_virtual_rect();
                let _ = self
                    .gpu
                    .resize_surface(&mut self.break_surface, vw as u32, vh as u32);
                let dpi = window_dpi(self.break_hwnd);
                unsafe {
                    (*self.break_input).dpi = dpi;
                    (*self.break_input).hovered_idx = None;
                    let _ = SetWindowPos(
                        self.break_hwnd,
                        Some(HWND_TOPMOST),
                        vx,
                        vy,
                        vw,
                        vh,
                        SWP_SHOWWINDOW,
                    );
                    let _ = ShowWindow(self.break_hwnd, SW_SHOW);
                }
                self.break_visible = true;
            }
        }

        fn hide_break(&mut self) {
            if self.break_visible {
                unsafe {
                    let _ = ShowWindow(self.break_hwnd, SW_HIDE);
                }
                self.break_visible = false;
                self.break_elapsed_ms = 0.0;
            }
        }

        fn render_pill(
            &mut self,
            spring_p: f32,
            remaining_secs: u64,
            params: HudRenderParams,
        ) -> Result<(), String> {
            let dpi = window_dpi(self.pill_hwnd);
            let frame = sample_heads_up_pill(spring_p, params.a11y.reduced_motion);
            let palette = ThemePalette::resolve(params.theme, params.a11y);
            let spec =
                resolve_glass_spec(params.theme, GlassMaterial::Clear, params.a11y, RADIUS_PILL);

            let mut offset = POINT::default();
            let dc: ID2D1DeviceContext =
                unsafe { self.pill_surface.surface.BeginDraw(None, &mut offset) }
                    .map_err(|e| format!("pill BeginDraw failed: {e}"))?;

            unsafe {
                dc.SetDpi(dpi, dpi);
                dc.SetTransform(&translation_matrix(
                    px_to_dip(offset.x as f32, dpi),
                    px_to_dip(offset.y as f32, dpi),
                ));
                dc.Clear(Some(&D2D1_COLOR_F {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                }));

                let top = 4.0 + frame.slide_y_px;
                let left = 6.0;
                let width = PILL_W_DIP - 12.0;
                let height = PILL_BODY_H_DIP;
                let rect = D2D_RECT_F {
                    left,
                    top,
                    right: left + width,
                    bottom: top + height,
                };
                let pill_radius = height * 0.5;
                let rrect = D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: pill_radius,
                    radiusY: pill_radius,
                };

                // Soft depth shadow
                let shadow_rect = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: rect.left,
                        top: rect.top + 3.0,
                        right: rect.right,
                        bottom: rect.bottom + 3.0,
                    },
                    radiusX: pill_radius,
                    radiusY: pill_radius,
                };
                if let Ok(shadow_brush) = dc.CreateSolidColorBrush(
                    &D2D1_COLOR_F {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.28 * frame.backdrop_opacity,
                    },
                    None,
                ) {
                    dc.FillRoundedRectangle(&shadow_rect, &shadow_brush);
                }

                // Liquid Glass capsule fill + subtle top refraction sheen + grain + specular rim
                draw_glass_surface(
                    &dc,
                    rrect,
                    spec,
                    palette,
                    frame.backdrop_opacity,
                    0.0,
                    matches!(params.theme, ThemeMode::LightDaytime),
                );

                // Pulsing Amber status dot
                let pulse = if params.a11y.reduced_motion {
                    0.85
                } else {
                    0.65 + 0.35 * (self.breath_clock_secs * 2.4).sin()
                };
                let dot_cx = rect.left + 22.0;
                let dot_cy = rect.top + height * 0.5;
                if let Ok(halo) = dc.CreateSolidColorBrush(
                    &to_d2d_color(palette.accent_amber, 0.26 * pulse * frame.content_opacity),
                    None,
                ) {
                    dc.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F {
                                x: dot_cx,
                                y: dot_cy,
                            },
                            radiusX: 8.5,
                            radiusY: 8.5,
                        },
                        &halo,
                    );
                }
                if let Ok(dot) = dc.CreateSolidColorBrush(
                    &to_d2d_color(palette.accent_amber, frame.content_opacity),
                    None,
                ) {
                    dc.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F {
                                x: dot_cx,
                                y: dot_cy,
                            },
                            radiusX: 4.0,
                            radiusY: 4.0,
                        },
                        &dot,
                    );
                }

                // Tabular countdown text
                let label = format!("Break in {}", format_mm_ss(remaining_secs));
                if let (Ok(layout), Ok(text_brush)) = (
                    self.gpu
                        .create_tabular_layout(&label, &self.fmt_pill, 136.0, height),
                    dc.CreateSolidColorBrush(
                        &to_d2d_color(palette.text_primary, frame.content_opacity),
                        None,
                    ),
                ) {
                    dc.DrawTextLayout(
                        D2D_POINT_2F {
                            x: rect.left + 38.0,
                            y: rect.top,
                        },
                        &layout,
                        &text_brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                    );
                }

                // Interactive micro-pills: Snooze + Now
                let hovered = (*self.pill_input).hovered_idx;
                let btn_h = 30.0;
                let btn_top = rect.top + (height - btn_h) * 0.5;
                let now_rect = HitRect {
                    left: rect.right - 56.0,
                    top: btn_top,
                    right: rect.right - 10.0,
                    bottom: btn_top + btn_h,
                    action: HUD_ACTION_START_NOW,
                    enabled: true,
                };
                let snooze_rect = HitRect {
                    left: now_rect.left - 68.0,
                    top: btn_top,
                    right: now_rect.left - 6.0,
                    bottom: btn_top + btn_h,
                    action: HUD_ACTION_SNOOZE,
                    enabled: params.can_snooze,
                };
                (*self.pill_input).buttons = [snooze_rect, now_rect];

                draw_glass_button(
                    &dc,
                    &self.gpu,
                    &self.fmt_pill_btn,
                    snooze_rect,
                    "Snooze",
                    palette,
                    hovered == Some(0),
                    false,
                    frame.content_opacity,
                    RADIUS_PILL.min(btn_h * 0.5),
                );
                draw_glass_button(
                    &dc,
                    &self.gpu,
                    &self.fmt_pill_btn,
                    now_rect,
                    "Now",
                    palette,
                    hovered == Some(1),
                    true,
                    frame.content_opacity,
                    RADIUS_PILL.min(btn_h * 0.5),
                );

                let _ = self.pill_surface.surface.EndDraw();
                let _ = self.gpu.dcomp.Commit();
            }

            Ok(())
        }

        fn render_break_overlay(
            &mut self,
            elapsed_secs: u64,
            remaining_secs: u64,
            params: HudRenderParams,
        ) -> Result<(), String> {
            let dpi = window_dpi(self.break_hwnd);
            let width_dip = px_to_dip(self.break_surface.width_px as f32, dpi);
            let height_dip = px_to_dip(self.break_surface.height_px as f32, dpi);

            let palette = ThemePalette::resolve(params.theme, params.a11y);
            let spec =
                resolve_glass_spec(params.theme, params.material, params.a11y, RADIUS_WINDOW);
            let frame = sample_break_bloom(
                self.break_elapsed_ms,
                spec.blur_radius_px,
                params.a11y.reduced_motion,
            );
            let light_mode = matches!(params.theme, ThemeMode::LightDaytime);

            let mut offset = POINT::default();
            let dc: ID2D1DeviceContext =
                unsafe { self.break_surface.surface.BeginDraw(None, &mut offset) }
                    .map_err(|e| format!("break BeginDraw failed: {e}"))?;

            unsafe {
                dc.SetDpi(dpi, dpi);
                dc.SetTransform(&translation_matrix(
                    px_to_dip(offset.x as f32, dpi),
                    px_to_dip(offset.y as f32, dpi),
                ));
                dc.Clear(Some(&D2D1_COLOR_F {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                }));

                let full_rect = D2D_RECT_F {
                    left: 0.0,
                    top: 0.0,
                    right: width_dip,
                    bottom: height_dip,
                };

                // Beat 1: Atmospheric backdrop frost + calm radial vignette (never harsh white flash)
                let backdrop_alpha = if params.a11y.reduce_transparency {
                    0.96
                } else if light_mode {
                    0.68
                } else {
                    0.76
                } * frame.backdrop_opacity;

                if let Ok(bg_brush) = create_radial_backdrop_brush(
                    &dc,
                    width_dip * 0.5,
                    height_dip * 0.46,
                    width_dip.max(height_dip) * 0.72,
                    palette.canvas,
                    palette.accent_amber,
                    backdrop_alpha,
                    light_mode,
                ) {
                    dc.FillRectangle(&full_rect, &bg_brush);
                }

                // Centered Liquid Glass Sanctuary Card anchored on the primary monitor
                // even when the frosted dim veil spans multiple displays.
                let (vx, vy, _, _) = taskbar_safe_virtual_rect();
                let prim_w = px_to_dip(GetSystemMetrics(SM_CXSCREEN).max(1) as f32, dpi);
                let prim_h = px_to_dip(GetSystemMetrics(SM_CYSCREEN).max(1) as f32, dpi);
                let prim_left = px_to_dip((-vx) as f32, dpi);
                let prim_top = px_to_dip((-vy) as f32, dpi);

                let card_w = 460.0_f32.min(prim_w - 48.0);
                let card_h = 372.0_f32.min(prim_h - 48.0);
                let cx = prim_left + prim_w * 0.5;
                let cy = prim_top + prim_h * 0.5 + frame.slide_y_px;
                let card_rect = D2D_RECT_F {
                    left: cx - card_w * 0.5,
                    top: cy - card_h * 0.5,
                    right: cx + card_w * 0.5,
                    bottom: cy + card_h * 0.5,
                };
                let card_rrect = D2D1_ROUNDED_RECT {
                    rect: card_rect,
                    radiusX: spec.corner_radius_px,
                    radiusY: spec.corner_radius_px,
                };

                // Soft ambient card lift shadow
                let shadow_rrect = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: card_rect.left - 4.0,
                        top: card_rect.top + 10.0,
                        right: card_rect.right + 4.0,
                        bottom: card_rect.bottom + 18.0,
                    },
                    radiusX: spec.corner_radius_px + 4.0,
                    radiusY: spec.corner_radius_px + 4.0,
                };
                if let Ok(shadow) = dc.CreateSolidColorBrush(
                    &D2D1_COLOR_F {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: (if light_mode { 0.12 } else { 0.42 }) * frame.backdrop_opacity,
                    },
                    None,
                ) {
                    dc.FillRoundedRectangle(&shadow_rrect, &shadow);
                }

                // Beat 2: Glass surface + monochrome grain + outer hairline + specular sweep
                draw_glass_surface(
                    &dc,
                    card_rrect,
                    spec,
                    palette,
                    frame.backdrop_opacity,
                    frame.specular_sweep,
                    light_mode,
                );

                // Beat 3: Eyes-Closed Breathing Ring + Tabular Countdown
                let ring_cx = cx;
                let ring_cy = card_rect.top + 114.0;
                let breath_wave = if params.a11y.reduced_motion {
                    0.5
                } else {
                    0.5 - 0.5 * (self.breath_clock_secs * (2.0 * PI / 6.0)).cos()
                };
                let ring_radius = 52.0 + breath_wave * 6.0;

                // Soft amber breathing halo
                if let Ok(halo_brush) = create_amber_halo_brush(
                    &dc,
                    ring_cx,
                    ring_cy,
                    ring_radius + 32.0,
                    palette.accent_amber,
                    (0.14 + 0.12 * breath_wave) * frame.content_opacity,
                ) {
                    dc.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F {
                                x: ring_cx,
                                y: ring_cy,
                            },
                            radiusX: ring_radius + 32.0,
                            radiusY: ring_radius + 32.0,
                        },
                        &halo_brush,
                    );
                }

                // Subtle track ring
                if let Ok(track_brush) = dc.CreateSolidColorBrush(
                    &to_d2d_color(palette.stroke_outer, 1.4 * frame.content_opacity),
                    None,
                ) {
                    dc.DrawEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F {
                                x: ring_cx,
                                y: ring_cy,
                            },
                            radiusX: ring_radius,
                            radiusY: ring_radius,
                        },
                        &track_brush,
                        2.5,
                        None,
                    );
                }

                // Breathing amber progress ring (drawn as crisp segmented arc)
                let progress = if params.total_break_secs > 0 {
                    (elapsed_secs as f32 / params.total_break_secs as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let remaining_frac = (1.0 - progress).clamp(0.02, 1.0);
                if let Ok(amber_brush) = dc.CreateSolidColorBrush(
                    &to_d2d_color(palette.accent_amber, 0.95 * frame.content_opacity),
                    None,
                ) {
                    draw_progress_arc(
                        &dc,
                        ring_cx,
                        ring_cy,
                        ring_radius,
                        remaining_frac,
                        &amber_brush,
                        3.0,
                    );
                }

                // Tabular countdown centered inside ring
                let countdown = format_mm_ss(remaining_secs);
                if let (Ok(layout), Ok(brush)) = (
                    self.gpu
                        .create_tabular_layout(&countdown, &self.fmt_timer, 140.0, 48.0),
                    dc.CreateSolidColorBrush(
                        &to_d2d_color(palette.text_primary, frame.content_opacity),
                        None,
                    ),
                ) {
                    dc.DrawTextLayout(
                        D2D_POINT_2F {
                            x: ring_cx - 70.0,
                            y: ring_cy - 24.0,
                        },
                        &layout,
                        &brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                    );
                }

                // Small-room calm typography
                let title_text = "Close your eyes";
                if let (Ok(layout), Ok(brush)) = (
                    self.gpu.create_tabular_layout(
                        title_text,
                        &self.fmt_title,
                        card_w - 48.0,
                        32.0,
                    ),
                    dc.CreateSolidColorBrush(
                        &to_d2d_color(palette.text_primary, frame.content_opacity),
                        None,
                    ),
                ) {
                    dc.DrawTextLayout(
                        D2D_POINT_2F {
                            x: card_rect.left + 24.0,
                            y: card_rect.top + 190.0,
                        },
                        &layout,
                        &brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                    );
                }

                let breath_cue = if params.a11y.reduced_motion {
                    "Rest your eyelids — no 20 ft wall needed"
                } else if (self.breath_clock_secs % 6.0) < 3.0 {
                    "Breathe in slowly · no 20 ft wall needed"
                } else {
                    "Exhale softly · let your eyes unfocus"
                };
                if let (Ok(layout), Ok(brush)) = (
                    self.gpu.create_tabular_layout(
                        breath_cue,
                        &self.fmt_subtitle,
                        card_w - 48.0,
                        26.0,
                    ),
                    dc.CreateSolidColorBrush(
                        &to_d2d_color(palette.text_secondary, frame.content_opacity),
                        None,
                    ),
                ) {
                    dc.DrawTextLayout(
                        D2D_POINT_2F {
                            x: card_rect.left + 24.0,
                            y: card_rect.top + 226.0,
                        },
                        &layout,
                        &brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                    );
                }

                // Calm non-hostile action buttons: Snooze + Skip break
                let hovered = (*self.break_input).hovered_idx;
                let btn_w = 136.0;
                let btn_h = 38.0;
                let gap = 12.0;
                let btn_top = card_rect.top + 272.0;
                let group_left = cx - (btn_w * 2.0 + gap) * 0.5;

                let snooze_btn = HitRect {
                    left: group_left,
                    top: btn_top,
                    right: group_left + btn_w,
                    bottom: btn_top + btn_h,
                    action: HUD_ACTION_SNOOZE,
                    enabled: params.can_snooze,
                };
                let skip_btn = HitRect {
                    left: group_left + btn_w + gap,
                    top: btn_top,
                    right: group_left + btn_w * 2.0 + gap,
                    bottom: btn_top + btn_h,
                    action: HUD_ACTION_SKIP,
                    enabled: true,
                };
                (*self.break_input).buttons = [snooze_btn, skip_btn];

                let snooze_label = if params.can_snooze {
                    format!("Snooze {}m", params.snooze_mins.max(1))
                } else {
                    "Snooze limit".to_owned()
                };
                draw_glass_button(
                    &dc,
                    &self.gpu,
                    &self.fmt_button,
                    snooze_btn,
                    &snooze_label,
                    palette,
                    hovered == Some(0),
                    false,
                    frame.content_opacity,
                    RADIUS_BUTTON,
                );
                draw_glass_button(
                    &dc,
                    &self.gpu,
                    &self.fmt_button,
                    skip_btn,
                    "Skip break",
                    palette,
                    hovered == Some(1),
                    false,
                    frame.content_opacity,
                    RADIUS_BUTTON,
                );

                // Quiet safety footer
                let footer = "Esc to dismiss  ·  Ctrl+Alt+Shift+Esc safe restore";
                if let (Ok(layout), Ok(brush)) = (
                    self.gpu
                        .create_tabular_layout(footer, &self.fmt_caption, card_w - 32.0, 22.0),
                    dc.CreateSolidColorBrush(
                        &to_d2d_color(palette.text_muted, frame.content_opacity),
                        None,
                    ),
                ) {
                    dc.DrawTextLayout(
                        D2D_POINT_2F {
                            x: card_rect.left + 16.0,
                            y: card_rect.bottom - 34.0,
                        },
                        &layout,
                        &brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                    );
                }

                let _ = self.break_surface.surface.EndDraw();
                let _ = self.gpu.dcomp.Commit();
            }

            Ok(())
        }
    }

    impl Drop for BreakHudController {
        fn drop(&mut self) {
            self.hide_all();
            unsafe {
                SetWindowLongPtrW(self.pill_hwnd, GWLP_USERDATA, 0);
                SetWindowLongPtrW(self.break_hwnd, GWLP_USERDATA, 0);
                let _ = DestroyWindow(self.pill_hwnd);
                let _ = DestroyWindow(self.break_hwnd);
                if !self.pill_input.is_null() {
                    drop(Box::from_raw(self.pill_input));
                    self.pill_input = core::ptr::null_mut();
                }
                if !self.break_input.is_null() {
                    drop(Box::from_raw(self.break_input));
                    self.break_input = core::ptr::null_mut();
                }
            }
        }
    }

    unsafe fn draw_glass_surface(
        dc: &ID2D1DeviceContext,
        rrect: D2D1_ROUNDED_RECT,
        spec: GlassSpec,
        palette: ThemePalette,
        opacity: f32,
        specular_sweep: f32,
        light_mode: bool,
    ) {
        // 1. Base frosted glass tint
        if let Ok(base_brush) = dc.CreateSolidColorBrush(&to_d2d_color(spec.surface, opacity), None)
        {
            dc.FillRoundedRectangle(&rrect, &base_brush);
        }

        // 2. Subtle vertical refractive luminance sheen (top edge catches ambient light)
        let sheen_stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: (if light_mode { 0.34 } else { 0.075 }) * opacity,
                },
            },
            D2D1_GRADIENT_STOP {
                position: 0.42,
                color: D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.0,
                },
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: D2D1_COLOR_F {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: (if light_mode { 0.03 } else { 0.10 }) * opacity,
                },
            },
        ];
        if let Ok(sheen_brush) = create_linear_brush(
            dc,
            D2D_POINT_2F {
                x: rrect.rect.left,
                y: rrect.rect.top,
            },
            D2D_POINT_2F {
                x: rrect.rect.left,
                y: rrect.rect.bottom,
            },
            &sheen_stops,
        ) {
            dc.FillRoundedRectangle(&rrect, &sheen_brush);
        }

        // 3. Monochrome tactile grain (2.5% opacity when transparency enabled)
        if spec.grain_opacity > 0.0 {
            if let Ok(grain_brush) =
                create_grain_brush(dc, spec.grain_opacity * opacity, light_mode)
            {
                dc.FillRoundedRectangle(&rrect, &grain_brush);
            }
        }

        // 4. Outer 1px refractive hairline border
        if let Ok(outer_brush) =
            dc.CreateSolidColorBrush(&to_d2d_color(spec.stroke_outer, opacity), None)
        {
            dc.DrawRoundedRectangle(&rrect, &outer_brush, 1.0, None);
        }

        // 5. Inner 1px top specular highlight (plus optional animated sweep across top rim)
        let inner = D2D_RECT_F {
            left: rrect.rect.left + rrect.radiusX.min(28.0),
            top: rrect.rect.top + 1.0,
            right: rrect.rect.right - rrect.radiusX.min(28.0),
            bottom: rrect.rect.top + 1.0,
        };
        if inner.right > inner.left {
            let sweep_center = if specular_sweep > 0.0 && specular_sweep < 1.0 {
                specular_sweep
            } else {
                0.5
            };
            let peak_mul = if specular_sweep > 0.0 && specular_sweep < 1.0 {
                1.65
            } else {
                1.0
            };
            let spec_color = to_d2d_color(palette.stroke_specular, opacity * peak_mul);
            let rim_stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: D2D1_COLOR_F {
                        a: 0.0,
                        ..spec_color
                    },
                },
                D2D1_GRADIENT_STOP {
                    position: sweep_center.clamp(0.15, 0.85),
                    color: spec_color,
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: D2D1_COLOR_F {
                        a: 0.0,
                        ..spec_color
                    },
                },
            ];
            if let Ok(rim_brush) = create_linear_brush(
                dc,
                D2D_POINT_2F {
                    x: inner.left,
                    y: inner.top,
                },
                D2D_POINT_2F {
                    x: inner.right,
                    y: inner.top,
                },
                &rim_stops,
            ) {
                dc.DrawLine(
                    D2D_POINT_2F {
                        x: inner.left,
                        y: inner.top,
                    },
                    D2D_POINT_2F {
                        x: inner.right,
                        y: inner.top,
                    },
                    &rim_brush,
                    1.0,
                    None,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_glass_button(
        dc: &ID2D1DeviceContext,
        gpu: &GpuCompositor,
        fmt: &IDWriteTextFormat,
        btn: HitRect,
        label: &str,
        palette: ThemePalette,
        hovered: bool,
        accent: bool,
        opacity: f32,
        radius: f32,
    ) {
        let rect = D2D_RECT_F {
            left: btn.left,
            top: btn.top,
            right: btn.right,
            bottom: btn.bottom,
        };
        let rrect = D2D1_ROUNDED_RECT {
            rect,
            radiusX: radius,
            radiusY: radius,
        };

        let fill_color = if !btn.enabled {
            to_d2d_color(palette.stroke_outer, 0.35 * opacity)
        } else if accent {
            to_d2d_color(
                palette.accent_amber,
                (if hovered { 0.34 } else { 0.22 }) * opacity,
            )
        } else if hovered {
            to_d2d_color(palette.stroke_specular, 0.45 * opacity)
        } else {
            to_d2d_color(palette.stroke_outer, 0.85 * opacity)
        };

        if let Ok(fill) = dc.CreateSolidColorBrush(&fill_color, None) {
            dc.FillRoundedRectangle(&rrect, &fill);
        }

        let border_rgba = if accent && btn.enabled {
            palette.accent_amber
        } else if hovered && btn.enabled {
            palette.stroke_specular
        } else {
            palette.stroke_outer
        };
        if let Ok(stroke) = dc.CreateSolidColorBrush(&to_d2d_color(border_rgba, opacity), None) {
            dc.DrawRoundedRectangle(&rrect, &stroke, 1.0, None);
        }

        let text_rgba = if !btn.enabled {
            palette.text_muted
        } else {
            palette.text_primary
        };
        let w = (btn.right - btn.left).max(1.0);
        let h = (btn.bottom - btn.top).max(1.0);
        if let (Ok(layout), Ok(brush)) = (
            gpu.create_tabular_layout(label, fmt, w, h),
            dc.CreateSolidColorBrush(&to_d2d_color(text_rgba, opacity), None),
        ) {
            dc.DrawTextLayout(
                D2D_POINT_2F {
                    x: btn.left,
                    y: btn.top,
                },
                &layout,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
        }
    }

    unsafe fn draw_progress_arc(
        dc: &ID2D1DeviceContext,
        cx: f32,
        cy: f32,
        radius: f32,
        fraction: f32,
        brush: &ID2D1SolidColorBrush,
        stroke_width: f32,
    ) {
        let segments = 72usize;
        let sweep = fraction.clamp(0.0, 1.0) * 2.0 * PI;
        let count = ((segments as f32) * fraction.clamp(0.0, 1.0)).ceil() as usize;
        if count == 0 {
            return;
        }
        let start_angle = -PI * 0.5;
        let mut prev = D2D_POINT_2F {
            x: cx + radius * start_angle.cos(),
            y: cy + radius * start_angle.sin(),
        };
        for i in 1..=count {
            let t = i as f32 / count as f32;
            let angle = start_angle + sweep * t;
            let next = D2D_POINT_2F {
                x: cx + radius * angle.cos(),
                y: cy + radius * angle.sin(),
            };
            dc.DrawLine(prev, next, brush, stroke_width, None);
            prev = next;
        }
    }

    unsafe fn create_linear_brush(
        dc: &ID2D1DeviceContext,
        start: D2D_POINT_2F,
        end: D2D_POINT_2F,
        stops: &[D2D1_GRADIENT_STOP],
    ) -> Result<ID2D1Brush, String> {
        let collection = ID2D1RenderTarget::CreateGradientStopCollection(
            dc,
            stops,
            D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        )
        .map_err(|e| format!("CreateGradientStopCollection failed: {e}"))?;
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: start,
            endPoint: end,
        };
        let brush: ID2D1LinearGradientBrush = dc
            .CreateLinearGradientBrush(&props, None, &collection)
            .map_err(|e| format!("CreateLinearGradientBrush failed: {e}"))?;
        brush.cast().map_err(|e| format!("cast linear brush: {e}"))
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn create_radial_backdrop_brush(
        dc: &ID2D1DeviceContext,
        cx: f32,
        cy: f32,
        radius: f32,
        canvas: Rgba,
        accent: Rgba,
        alpha: f32,
        light_mode: bool,
    ) -> Result<ID2D1Brush, String> {
        let center_c = to_d2d_color(canvas, alpha * if light_mode { 0.90 } else { 0.84 });
        let accent_c = to_d2d_color(accent, alpha * if light_mode { 0.08 } else { 0.11 });
        let edge_c = to_d2d_color(canvas, (alpha * 1.12).min(0.96));
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: D2D1_COLOR_F {
                    r: (center_c.r + accent_c.r * 0.16).min(1.0),
                    g: (center_c.g + accent_c.g * 0.14).min(1.0),
                    b: (center_c.b + accent_c.b * 0.10).min(1.0),
                    a: center_c.a,
                },
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: edge_c,
            },
        ];
        let collection = ID2D1RenderTarget::CreateGradientStopCollection(
            dc,
            &stops,
            D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        )
        .map_err(|e| format!("CreateGradientStopCollection failed: {e}"))?;
        let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center: D2D_POINT_2F { x: cx, y: cy },
            gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
            radiusX: radius,
            radiusY: radius,
        };
        let brush: ID2D1RadialGradientBrush = dc
            .CreateRadialGradientBrush(&props, None, &collection)
            .map_err(|e| format!("CreateRadialGradientBrush failed: {e}"))?;
        brush.cast().map_err(|e| format!("cast radial brush: {e}"))
    }

    unsafe fn create_amber_halo_brush(
        dc: &ID2D1DeviceContext,
        cx: f32,
        cy: f32,
        radius: f32,
        amber: Rgba,
        alpha: f32,
    ) -> Result<ID2D1Brush, String> {
        let inner = to_d2d_color(amber, alpha);
        let outer = D2D1_COLOR_F { a: 0.0, ..inner };
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: inner,
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: outer,
            },
        ];
        let collection = ID2D1RenderTarget::CreateGradientStopCollection(
            dc,
            &stops,
            D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        )
        .map_err(|e| format!("halo stops failed: {e}"))?;
        let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center: D2D_POINT_2F { x: cx, y: cy },
            gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
            radiusX: radius,
            radiusY: radius,
        };
        let brush: ID2D1RadialGradientBrush = dc
            .CreateRadialGradientBrush(&props, None, &collection)
            .map_err(|e| format!("halo radial brush failed: {e}"))?;
        brush.cast().map_err(|e| format!("cast halo brush: {e}"))
    }

    fn compute_pill_rect_px(dpi: f32) -> (i32, i32, i32, i32) {
        let scale = dpi / 96.0;
        let w = (PILL_W_DIP * scale).round() as i32;
        let h = (PILL_H_DIP * scale).round() as i32;
        let margin = (20.0 * scale).round() as i32;

        let mut work = RECT::default();
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some(std::ptr::from_mut(&mut work).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .is_ok();

        if ok && work.right > work.left && work.bottom > work.top {
            (work.right - w - margin, work.bottom - h - margin, w, h)
        } else {
            let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(w);
            let sh = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(h);
            (sw - w - margin, sh - h - margin - 48, w, h)
        }
    }

    fn px_to_dip(px: f32, dpi: f32) -> f32 {
        px * 96.0 / dpi.max(96.0)
    }

    fn translation_matrix(x: f32, y: f32) -> windows_numerics::Matrix3x2 {
        windows_numerics::Matrix3x2::translation(x, y)
    }

    fn format_mm_ss(total_secs: u64) -> String {
        let mins = total_secs / 60;
        let secs = total_secs % 60;
        format!("{mins:02}:{secs:02}")
    }

    fn register_hud_class(hinstance: HINSTANCE, name: windows::core::PCWSTR) {
        let wc = WNDCLASSEXW {
            cbSize: u32::try_from(std::mem::size_of::<WNDCLASSEXW>()).unwrap_or(80),
            lpfnWndProc: Some(hud_wnd_proc),
            hInstance: hinstance,
            lpszClassName: name,
            ..Default::default()
        };
        unsafe {
            let _ = RegisterClassExW(&wc);
        }
    }

    unsafe extern "system" fn hud_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HudInputState;
        if !ptr.is_null() {
            let state = &mut *ptr;
            match msg {
                WM_MOUSEMOVE => {
                    let x_px = (lparam.0 & 0xFFFF) as i16 as f32;
                    let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
                    let x_dip = px_to_dip(x_px, state.dpi);
                    let y_dip = px_to_dip(y_px, state.dpi);
                    state.hovered_idx = state.buttons.iter().position(|b| b.contains(x_dip, y_dip));
                    return LRESULT(0);
                }
                WM_LBUTTONDOWN => {
                    let x_px = (lparam.0 & 0xFFFF) as i16 as f32;
                    let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
                    let x_dip = px_to_dip(x_px, state.dpi);
                    let y_dip = px_to_dip(y_px, state.dpi);
                    if let Some(btn) = state.buttons.iter().find(|b| b.contains(x_dip, y_dip)) {
                        let _ = PostMessageW(
                            Some(state.owner_hwnd),
                            WM_APP_HUD_ACTION,
                            WPARAM(btn.action),
                            LPARAM(0),
                        );
                    }
                    return LRESULT(0);
                }
                WM_KEYDOWN if state.allow_escape_skip && wparam.0 == usize::from(VK_ESCAPE.0) => {
                    let _ = PostMessageW(
                        Some(state.owner_hwnd),
                        WM_APP_HUD_ACTION,
                        WPARAM(HUD_ACTION_SKIP),
                        LPARAM(0),
                    );
                    return LRESULT(0);
                }
                _ => {}
            }
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

pub use imp::{
    BreakHudController, HudRenderParams, HUD_ACTION_SKIP, HUD_ACTION_SNOOZE, HUD_ACTION_START_NOW,
    WM_APP_HUD_ACTION,
};
