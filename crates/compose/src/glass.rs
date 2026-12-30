//! Glass material state resolution and HDR-safe warmth tint math.

use crate::tokens::{AccessibilityFlags, Rgba, ThemeMode, ThemePalette};

/// Surface translucency presets for Duskpane overlays and panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GlassMaterial {
    Clear,
    #[default]
    Default,
    Tinted,
}

/// Concrete optical parameters passed to the Windows DirectComposition/Direct2D renderer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassSpec {
    pub surface: Rgba,
    pub stroke_outer: Rgba,
    pub stroke_specular: Rgba,
    pub blur_radius_px: f32,
    pub grain_opacity: f32,
    pub corner_radius_px: f32,
}

/// Resolves glass surface tokens, blur radius, and monochrome grain opacity.
#[must_use]
pub fn resolve_glass_spec(
    mode: ThemeMode,
    material: GlassMaterial,
    a11y: AccessibilityFlags,
    corner_radius_px: f32,
) -> GlassSpec {
    let palette = ThemePalette::resolve(mode, a11y);
    let (surface, base_blur) = match material {
        GlassMaterial::Clear => (palette.surface_clear, 18.0),
        GlassMaterial::Default => (palette.surface_default, 28.0),
        GlassMaterial::Tinted => (palette.surface_tinted, 40.0),
    };

    let blur_radius_px = if a11y.reduce_transparency {
        0.0
    } else {
        base_blur
    };
    let grain_opacity = if a11y.reduce_transparency { 0.0 } else { 0.025 };

    GlassSpec {
        surface,
        stroke_outer: palette.stroke_outer,
        stroke_specular: palette.stroke_specular,
        blur_radius_px,
        grain_opacity,
        corner_radius_px,
    }
}

/// Computes an HDR-safe software dim/warmth overlay color from Kelvin (`2700..=6500`)
/// and dim opacity (`0.0..=0.78`).
#[must_use]
pub fn warmth_overlay_rgba(kelvin: u16, dim_opacity: f32) -> Rgba {
    let k = f32::from(kelvin.clamp(2700, 6500));
    let warmth_t = ((6500.0 - k) / (6500.0 - 2700.0)).clamp(0.0, 1.0);
    let dim = dim_opacity.clamp(0.0, 0.78);

    // Blend from neutral dark obsidian dim toward soft amber warmth.
    let r = (12.0 + warmth_t * 212.0).round() as u8;
    let g = (12.0 + warmth_t * 116.0).round() as u8;
    let b = (16.0 + warmth_t * 24.0).round() as u8;

    let combined_alpha = (dim + warmth_t * 0.16 * (1.0 - dim)).clamp(0.0, 0.80);
    Rgba::rgb(r, g, b).with_alpha_f32(combined_alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_spec_respects_reduce_transparency() {
        let normal = resolve_glass_spec(
            ThemeMode::DarkObsidian,
            GlassMaterial::Default,
            AccessibilityFlags::default(),
            20.0,
        );
        assert_eq!(normal.blur_radius_px, 28.0);
        assert!(normal.grain_opacity > 0.0);

        let solid = resolve_glass_spec(
            ThemeMode::DarkObsidian,
            GlassMaterial::Default,
            AccessibilityFlags {
                reduce_transparency: true,
                ..AccessibilityFlags::default()
            },
            20.0,
        );
        assert_eq!(solid.blur_radius_px, 0.0);
        assert_eq!(solid.grain_opacity, 0.0);
    }

    #[test]
    fn warmth_overlay_shifts_amber_at_lower_kelvin() {
        let neutral = warmth_overlay_rgba(6500, 0.25);
        let warm = warmth_overlay_rgba(2700, 0.25);
        assert!(warm.r > neutral.r);
        assert!(warm.r > warm.b);
    }
}
