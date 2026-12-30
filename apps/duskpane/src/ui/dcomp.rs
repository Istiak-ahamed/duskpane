//! Direct3D 11 + Direct2D 1 + DirectWrite + DirectComposition GPU pipeline
//! and Windows 11 DWM backdrop/corner helpers.

#[allow(unsafe_code)]
mod imp {
    use duskpane_compose::{AccessibilityFlags, Rgba, ThemeMode};
    use windows::core::{w, Interface, BOOL, PCWSTR};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Direct2D::Common::{
        D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
    };
    use windows::Win32::Graphics::Direct2D::{
        D2D1CreateFactory, ID2D1Bitmap, ID2D1BitmapBrush, ID2D1Device, ID2D1DeviceContext,
        ID2D1Factory1, ID2D1RenderTarget, D2D1_BITMAP_BRUSH_PROPERTIES,
        D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_BITMAP_PROPERTIES,
        D2D1_BRUSH_PROPERTIES, D2D1_EXTEND_MODE_WRAP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    };
    use windows::Win32::Graphics::Direct3D::{
        D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_10_0,
        D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
    };
    use windows::Win32::Graphics::Direct3D11::{
        D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
    };
    use windows::Win32::Graphics::DirectComposition::{
        DCompositionCreateDevice2, IDCompositionDesktopDevice, IDCompositionSurface,
        IDCompositionTarget, IDCompositionVisual,
    };
    use windows::Win32::Graphics::DirectWrite::{
        DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout,
        DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
        DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_RANGE,
    };
    use windows::Win32::Graphics::Dwm::{
        DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMSBT_NONE, DWMSBT_TRANSIENTWINDOW,
        DWMWA_BORDER_COLOR, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND,
    };
    use windows::Win32::Graphics::Dxgi::Common::{
        DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM,
    };
    use windows::Win32::Graphics::Dxgi::IDXGIDevice;
    use windows::Win32::UI::Controls::MARGINS;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;

    /// Shared GPU devices for DirectComposition + Direct2D + DirectWrite rendering.
    pub struct GpuCompositor {
        _d3d_device: ID3D11Device,
        _d2d_factory: ID2D1Factory1,
        _d2d_device: ID2D1Device,
        pub dcomp: IDCompositionDesktopDevice,
        pub dwrite: IDWriteFactory,
    }

    impl GpuCompositor {
        /// Initializes a BGRA-capable D3D11 + Direct2D1 + DirectComposition + DirectWrite stack.
        /// Falls back automatically to WARP if no hardware GPU adapter is available.
        pub fn new() -> Result<Self, String> {
            let d3d_device = create_d3d11_device()?;
            let dxgi_device: IDXGIDevice = d3d_device
                .cast()
                .map_err(|e| format!("IDXGIDevice cast failed: {e}"))?;

            let d2d_factory: ID2D1Factory1 =
                unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
                    .map_err(|e| format!("D2D1CreateFactory failed: {e}"))?;

            let d2d_device = unsafe { d2d_factory.CreateDevice(&dxgi_device) }
                .map_err(|e| format!("ID2D1Factory1::CreateDevice failed: {e}"))?;

            let dcomp: IDCompositionDesktopDevice =
                unsafe { DCompositionCreateDevice2(&d2d_device) }
                    .map_err(|e| format!("DCompositionCreateDevice2 failed: {e}"))?;

            let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }
                .map_err(|e| format!("DWriteCreateFactory failed: {e}"))?;

            Ok(Self {
                _d3d_device: d3d_device,
                _d2d_factory: d2d_factory,
                _d2d_device: d2d_device,
                dcomp,
                dwrite,
            })
        }

        /// Binds a DirectComposition visual tree and surface to `hwnd`.
        pub fn bind_window(
            &self,
            hwnd: HWND,
            width_px: u32,
            height_px: u32,
        ) -> Result<WindowSurface, String> {
            let w = width_px.max(1);
            let h = height_px.max(1);
            let target = unsafe { self.dcomp.CreateTargetForHwnd(hwnd, true) }
                .map_err(|e| format!("CreateTargetForHwnd failed: {e}"))?;
            let visual = unsafe { self.dcomp.CreateVisual() }
                .map_err(|e| format!("CreateVisual failed: {e}"))?;
            let surface = unsafe {
                self.dcomp.CreateSurface(
                    w,
                    h,
                    DXGI_FORMAT_B8G8R8A8_UNORM,
                    DXGI_ALPHA_MODE_PREMULTIPLIED,
                )
            }
            .map_err(|e| format!("CreateSurface failed: {e}"))?;

            unsafe {
                visual
                    .SetContent(&surface)
                    .map_err(|e| format!("SetContent failed: {e}"))?;
                target
                    .SetRoot(&visual)
                    .map_err(|e| format!("SetRoot failed: {e}"))?;
                self.dcomp
                    .Commit()
                    .map_err(|e| format!("DirectComposition Commit failed: {e}"))?;
            }

            Ok(WindowSurface {
                _target: target,
                visual: visual.into(),
                surface,
                width_px: w,
                height_px: h,
            })
        }

        /// Recreates the DirectComposition surface when window physical size changes.
        pub fn resize_surface(
            &self,
            ws: &mut WindowSurface,
            width_px: u32,
            height_px: u32,
        ) -> Result<(), String> {
            let w = width_px.max(1);
            let h = height_px.max(1);
            if ws.width_px == w && ws.height_px == h {
                return Ok(());
            }
            let surface = unsafe {
                self.dcomp.CreateSurface(
                    w,
                    h,
                    DXGI_FORMAT_B8G8R8A8_UNORM,
                    DXGI_ALPHA_MODE_PREMULTIPLIED,
                )
            }
            .map_err(|e| format!("CreateSurface resize failed: {e}"))?;

            unsafe {
                ws.visual
                    .SetContent(&surface)
                    .map_err(|e| format!("SetContent resize failed: {e}"))?;
            }
            ws.surface = surface;
            ws.width_px = w;
            ws.height_px = h;
            Ok(())
        }

        /// Creates a DirectWrite text format using `Segoe UI Variable Display` (with natural fallback).
        pub fn create_text_format(
            &self,
            family: PCWSTR,
            weight: DWRITE_FONT_WEIGHT,
            size_dip: f32,
            alignment: DWRITE_TEXT_ALIGNMENT,
        ) -> Result<IDWriteTextFormat, String> {
            let fmt = unsafe {
                self.dwrite.CreateTextFormat(
                    family,
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size_dip,
                    w!("en-US"),
                )
            }
            .map_err(|e| format!("CreateTextFormat failed: {e}"))?;

            unsafe {
                let _ = fmt.SetTextAlignment(alignment);
                let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            }
            Ok(fmt)
        }

        /// Creates a DirectWrite text layout with OpenType tabular figures (`tnum`) enabled
        /// so countdown timers never jitter horizontally.
        pub fn create_tabular_layout(
            &self,
            text: &str,
            format: &IDWriteTextFormat,
            max_width: f32,
            max_height: f32,
        ) -> Result<IDWriteTextLayout, String> {
            let wide: Vec<u16> = text.encode_utf16().collect();
            let layout = unsafe {
                self.dwrite
                    .CreateTextLayout(&wide, format, max_width, max_height)
            }
            .map_err(|e| format!("CreateTextLayout failed: {e}"))?;

            if let Ok(typography) = unsafe { self.dwrite.CreateTypography() } {
                let _ = unsafe {
                    typography.AddFontFeature(DWRITE_FONT_FEATURE {
                        nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
                        parameter: 1,
                    })
                };
                let _ = unsafe {
                    layout.SetTypography(
                        &typography,
                        DWRITE_TEXT_RANGE {
                            startPosition: 0,
                            length: u32::try_from(wide.len()).unwrap_or(0),
                        },
                    )
                };
            }

            Ok(layout)
        }
    }

    /// Per-window DirectComposition target, root visual, and premultiplied surface.
    pub struct WindowSurface {
        _target: IDCompositionTarget,
        pub visual: IDCompositionVisual,
        pub surface: IDCompositionSurface,
        pub width_px: u32,
        pub height_px: u32,
    }

    /// Applies Windows 11 DWM backdrop blur (`DWMSBT_TRANSIENTWINDOW`), dark mode,
    /// corner rounding, and full-bleed glass frame extension.
    #[allow(dead_code)]
    pub fn configure_dwm_glass(
        hwnd: HWND,
        theme: ThemeMode,
        a11y: AccessibilityFlags,
        rounded: bool,
    ) {
        let dark_mode = BOOL(i32::from(matches!(theme, ThemeMode::DarkObsidian)));
        let backdrop = if a11y.reduce_transparency {
            DWMSBT_NONE
        } else {
            DWMSBT_TRANSIENTWINDOW
        };
        let corners = if rounded {
            DWMWCP_ROUND
        } else {
            DWMWCP_DONOTROUND
        };
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };

        unsafe {
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                std::ptr::from_ref(&dark_mode).cast(),
                u32::try_from(std::mem::size_of::<BOOL>()).unwrap_or(4),
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                std::ptr::from_ref(&backdrop).cast(),
                u32::try_from(std::mem::size_of_val(&backdrop)).unwrap_or(4),
            );
            let border_color: u32 = match theme {
                ThemeMode::DarkObsidian => 0x0032_2C2A, // subtle neutral obsidian rim (COLORREF 0x00BBGGRR)
                ThemeMode::LightDaytime => 0x00DF_D8D4, // subtle frosted light rim
            };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                std::ptr::from_ref(&border_color).cast(),
                u32::try_from(std::mem::size_of::<u32>()).unwrap_or(4),
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                std::ptr::from_ref(&corners).cast(),
                u32::try_from(std::mem::size_of_val(&corners)).unwrap_or(4),
            );
        }
    }

    /// Returns the window DPI (defaulting to 96.0).
    #[must_use]
    pub fn window_dpi(hwnd: HWND) -> f32 {
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        if dpi == 0 {
            96.0
        } else {
            dpi as f32
        }
    }

    /// Converts a [`Rgba`] token into Direct2D's `D2D1_COLOR_F` scaled by `opacity_mul`.
    #[must_use]
    pub fn to_d2d_color(rgba: Rgba, opacity_mul: f32) -> D2D1_COLOR_F {
        let [r, g, b, a] = rgba.to_f32_array();
        D2D1_COLOR_F {
            r,
            g,
            b,
            a: (a * opacity_mul).clamp(0.0, 1.0),
        }
    }

    /// Generates a deterministic 128x128 monochrome tactile grain bitmap brush for Direct2D.
    /// Prevents dark gradient banding on OLED/IPS panels at minimal memory cost.
    pub fn create_grain_brush(
        dc: &ID2D1DeviceContext,
        opacity: f32,
        light_mode: bool,
    ) -> Result<ID2D1BitmapBrush, String> {
        const SIZE: u32 = 128;
        let mut bgra = vec![0u8; (SIZE * SIZE * 4) as usize];
        let mut seed: u32 = 0x51A7_9D23;

        for chunk in bgra.chunks_exact_mut(4) {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let n = (seed & 0xFF) as u8;
            // Premultiplied subtle monochrome sparkle/grain.
            let shade: u8 = if light_mode {
                if n > 128 {
                    16
                } else {
                    0
                }
            } else if n > 128 {
                255
            } else {
                0
            };
            let alpha = ((u32::from(n) * 200) / 255) as u8;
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

        let bitmap: ID2D1Bitmap = unsafe {
            ID2D1RenderTarget::CreateBitmap(
                dc,
                windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U {
                    width: SIZE,
                    height: SIZE,
                },
                Some(bgra.as_ptr().cast()),
                SIZE * 4,
                &props,
            )
        }
        .map_err(|e| format!("CreateBitmap grain failed: {e}"))?;

        let bitmap_props = D2D1_BITMAP_BRUSH_PROPERTIES {
            extendModeX: D2D1_EXTEND_MODE_WRAP,
            extendModeY: D2D1_EXTEND_MODE_WRAP,
            interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
        };
        let brush_props = D2D1_BRUSH_PROPERTIES {
            opacity: opacity.clamp(0.0, 0.08),
            transform: windows_numerics::Matrix3x2::identity(),
        };

        unsafe {
            ID2D1RenderTarget::CreateBitmapBrush(
                dc,
                &bitmap,
                Some(&bitmap_props),
                Some(&brush_props),
            )
        }
        .map_err(|e| format!("CreateBitmapBrush grain failed: {e}"))
    }

    fn create_d3d11_device() -> Result<ID3D11Device, String> {
        let levels: [D3D_FEATURE_LEVEL; 4] = [
            D3D_FEATURE_LEVEL_11_1,
            D3D_FEATURE_LEVEL_11_0,
            D3D_FEATURE_LEVEL_10_1,
            D3D_FEATURE_LEVEL_10_0,
        ];

        let mut device: Option<ID3D11Device> = None;
        let hw = unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                Default::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )
        };

        if hw.is_ok() {
            if let Some(dev) = device {
                return Ok(dev);
            }
        }

        let mut warp_device: Option<ID3D11Device> = None;
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                Default::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut warp_device),
                None,
                None,
            )
        }
        .map_err(|e| format!("D3D11CreateDevice hardware and WARP fallback failed: {e}"))?;

        warp_device.ok_or_else(|| "D3D11CreateDevice returned null device".to_owned())
    }
}

#[allow(unused_imports)]
pub use imp::{
    configure_dwm_glass, create_grain_brush, to_d2d_color, window_dpi, GpuCompositor, WindowSurface,
};
