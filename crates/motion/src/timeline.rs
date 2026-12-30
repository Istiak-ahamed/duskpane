//! Multi-beat transition timelines for Duskpane overlays.

/// Interpolated optical values consumed by the compositor each frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OpticalFrame {
    pub backdrop_opacity: f32,
    pub blur_radius_px: f32,
    pub specular_sweep: f32,
    pub content_opacity: f32,
    pub scale: f32,
    pub slide_y_px: f32,
}

/// Smooth cubic ease-in-out in `0.0..=1.0`.
#[must_use]
pub fn ease_in_out_cubic(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    if x < 0.5 {
        4.0 * x * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(3) / 2.0
    }
}

/// Evaluates the 420ms calm break-overlay bloom ramp (or 120ms reduced-motion fade).
///
/// Order of beats:
/// 1. Backdrop frost thickens (`0..220ms`)
/// 2. Specular rim sweeps across once (`120..340ms`)
/// 3. Centered eyes-closed timer fades in (`200..420ms`)
#[must_use]
pub fn sample_break_bloom(
    elapsed_ms: f32,
    target_blur_px: f32,
    reduced_motion: bool,
) -> OpticalFrame {
    if reduced_motion {
        let t = (elapsed_ms / 120.0).clamp(0.0, 1.0);
        return OpticalFrame {
            backdrop_opacity: t,
            blur_radius_px: target_blur_px * t,
            specular_sweep: 0.0,
            content_opacity: t,
            scale: 1.0,
            slide_y_px: 0.0,
        };
    }

    let frost_t = ease_in_out_cubic(elapsed_ms / 220.0);
    let sweep_t = ease_in_out_cubic((elapsed_ms - 120.0) / 220.0);
    let content_t = ease_in_out_cubic((elapsed_ms - 200.0) / 220.0);

    OpticalFrame {
        backdrop_opacity: frost_t,
        blur_radius_px: target_blur_px * frost_t,
        specular_sweep: sweep_t,
        content_opacity: content_t,
        scale: 0.98 + 0.02 * content_t,
        slide_y_px: (1.0 - content_t) * 8.0,
    }
}

/// Evaluates the heads-up pill enter transform from a normalized spring value `p`.
#[must_use]
pub fn sample_heads_up_pill(spring_p: f32, reduced_motion: bool) -> OpticalFrame {
    let p = spring_p.clamp(0.0, 1.05);
    if reduced_motion {
        let alpha = p.clamp(0.0, 1.0);
        return OpticalFrame {
            backdrop_opacity: alpha,
            blur_radius_px: 18.0 * alpha,
            specular_sweep: 0.0,
            content_opacity: alpha,
            scale: 1.0,
            slide_y_px: 0.0,
        };
    }

    OpticalFrame {
        backdrop_opacity: p.clamp(0.0, 1.0),
        blur_radius_px: 18.0 * p.clamp(0.0, 1.0),
        specular_sweep: 0.0,
        content_opacity: p.clamp(0.0, 1.0),
        scale: 0.94 + 0.06 * p,
        slide_y_px: (1.0 - p) * 12.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn break_bloom_completes_at_420ms() {
        let start = sample_break_bloom(0.0, 28.0, false);
        assert_eq!(start.backdrop_opacity, 0.0);
        assert_eq!(start.content_opacity, 0.0);

        let mid = sample_break_bloom(180.0, 28.0, false);
        assert!(mid.blur_radius_px > 20.0);
        assert_eq!(mid.content_opacity, 0.0);

        let end = sample_break_bloom(420.0, 28.0, false);
        assert!((end.backdrop_opacity - 1.0).abs() < 1e-5);
        assert!((end.blur_radius_px - 28.0).abs() < 1e-4);
        assert!((end.content_opacity - 1.0).abs() < 1e-5);
        assert!((end.scale - 1.0).abs() < 1e-5);
    }

    #[test]
    fn reduced_motion_finishes_in_120ms_without_slide() {
        let f = sample_break_bloom(120.0, 28.0, true);
        assert!((f.content_opacity - 1.0).abs() < 1e-5);
        assert_eq!(f.slide_y_px, 0.0);
        assert_eq!(f.scale, 1.0);
    }
}
