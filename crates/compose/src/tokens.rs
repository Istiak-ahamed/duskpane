//! Color tokens, radii, spacing, and accessibility overrides for Duskpane.

/// sRGB color with 8-bit channels (`0..=255`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    #[must_use]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Converts a floating alpha (`0.0..=1.0`) into an 8-bit alpha channel.
    #[must_use]
    pub fn with_alpha_f32(self, alpha: f32) -> Self {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        Self { a, ..self }
    }

    /// Returns normalized `[r, g, b, a]` floats in `0.0..=1.0` for Direct2D/DirectComposition.
    #[must_use]
    pub fn to_f32_array(self) -> [f32; 4] {
        [
            f32::from(self.r) / 255.0,
            f32::from(self.g) / 255.0,
            f32::from(self.b) / 255.0,
            f32::from(self.a) / 255.0,
        ]
    }
}

/// Active color theme preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    DarkObsidian,
    LightDaytime,
}

/// Windows accessibility overrides honored by Duskpane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AccessibilityFlags {
    pub reduce_transparency: bool,
    pub increase_contrast: bool,
    pub reduced_motion: bool,
}

/// Shared semantic accent palette.
pub const ACCENT_AMBER: Rgba = Rgba::rgb(0xE0, 0x9A, 0x5C);
pub const ACCENT_SAGE: Rgba = Rgba::rgb(0x6E, 0xA9, 0x91);
pub const ACCENT_CINNABAR: Rgba = Rgba::rgb(0xDC, 0x4C, 0x2E);

/// Corner radii in logical pixels.
pub const RADIUS_WINDOW: f32 = 20.0;
pub const RADIUS_CARD: f32 = 16.0;
pub const RADIUS_PILL: f32 = 999.0;
pub const RADIUS_BUTTON: f32 = 10.0;
pub const RADIUS_INPUT: f32 = 10.0;

/// Resolved palette for a given theme + accessibility state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePalette {
    pub canvas: Rgba,
    pub surface_clear: Rgba,
    pub surface_default: Rgba,
    pub surface_tinted: Rgba,
    pub stroke_outer: Rgba,
    pub stroke_specular: Rgba,
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub chrome_silver: Rgba,
    pub accent_amber: Rgba,
    pub accent_sage: Rgba,
    pub accent_cinnabar: Rgba,
}

impl ThemePalette {
    #[must_use]
    pub fn resolve(mode: ThemeMode, a11y: AccessibilityFlags) -> Self {
        let mut p = match mode {
            ThemeMode::DarkObsidian => Self {
                canvas: Rgba::rgb(0x0D, 0x0D, 0x0F),
                surface_clear: Rgba::rgb(18, 18, 22).with_alpha_f32(0.48),
                surface_default: Rgba::rgb(20, 20, 24).with_alpha_f32(0.72),
                surface_tinted: Rgba::rgb(22, 22, 28).with_alpha_f32(0.88),
                stroke_outer: Rgba::rgb(255, 255, 255).with_alpha_f32(0.10),
                stroke_specular: Rgba::rgb(255, 255, 255).with_alpha_f32(0.22),
                text_primary: Rgba::rgb(245, 245, 247).with_alpha_f32(0.96),
                text_secondary: Rgba::rgb(210, 210, 218).with_alpha_f32(0.70),
                text_muted: Rgba::rgb(170, 170, 182).with_alpha_f32(0.50),
                chrome_silver: Rgba::rgb(0xD4, 0xD4, 0xD8),
                accent_amber: ACCENT_AMBER,
                accent_sage: ACCENT_SAGE,
                accent_cinnabar: ACCENT_CINNABAR,
            },
            ThemeMode::LightDaytime => Self {
                canvas: Rgba::rgb(0xF5, 0xF5, 0xF7),
                surface_clear: Rgba::rgb(255, 255, 255).with_alpha_f32(0.52),
                surface_default: Rgba::rgb(255, 255, 255).with_alpha_f32(0.76),
                surface_tinted: Rgba::rgb(255, 255, 255).with_alpha_f32(0.92),
                stroke_outer: Rgba::rgb(15, 15, 20).with_alpha_f32(0.08),
                stroke_specular: Rgba::rgb(255, 255, 255).with_alpha_f32(0.85),
                text_primary: Rgba::rgb(18, 18, 22).with_alpha_f32(0.94),
                text_secondary: Rgba::rgb(60, 60, 68).with_alpha_f32(0.72),
                text_muted: Rgba::rgb(96, 96, 108).with_alpha_f32(0.52),
                chrome_silver: Rgba::rgb(0x3F, 0x3F, 0x46),
                accent_amber: ACCENT_AMBER,
                accent_sage: ACCENT_SAGE,
                accent_cinnabar: ACCENT_CINNABAR,
            },
        };

        if a11y.reduce_transparency {
            let solid = match mode {
                ThemeMode::DarkObsidian => Rgba::rgb(0x14, 0x14, 0x18),
                ThemeMode::LightDaytime => Rgba::rgb(0xFF, 0xFF, 0xFF),
            };
            p.surface_clear = solid;
            p.surface_default = solid;
            p.surface_tinted = solid;
        }

        if a11y.increase_contrast {
            p.stroke_outer = match mode {
                ThemeMode::DarkObsidian => Rgba::rgb(255, 255, 255).with_alpha_f32(0.35),
                ThemeMode::LightDaytime => Rgba::rgb(15, 15, 20).with_alpha_f32(0.28),
            };
        }

        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduce_transparency_produces_opaque_surfaces() {
        let p = ThemePalette::resolve(
            ThemeMode::DarkObsidian,
            AccessibilityFlags {
                reduce_transparency: true,
                ..AccessibilityFlags::default()
            },
        );
        assert_eq!(p.surface_clear.a, 255);
        assert_eq!(p.surface_default, Rgba::rgb(0x14, 0x14, 0x18));
    }

    #[test]
    fn increase_contrast_bumps_outer_stroke() {
        let normal = ThemePalette::resolve(ThemeMode::DarkObsidian, AccessibilityFlags::default());
        let high = ThemePalette::resolve(
            ThemeMode::DarkObsidian,
            AccessibilityFlags {
                increase_contrast: true,
                ..AccessibilityFlags::default()
            },
        );
        assert!(high.stroke_outer.a > normal.stroke_outer.a);
    }
}
