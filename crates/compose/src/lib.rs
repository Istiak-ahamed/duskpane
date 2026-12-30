//! Visual tokens, glass material specs, and adaptive tray icon descriptors.

pub mod glass;
pub mod icons;
pub mod tokens;

pub use glass::{resolve_glass_spec, warmth_overlay_rgba, GlassMaterial, GlassSpec};
pub use icons::{TrayIconDescriptor, TrayIconState, UI_STROKE_WIDTH_PX};
pub use tokens::{
    AccessibilityFlags, Rgba, ThemeMode, ThemePalette, ACCENT_AMBER, ACCENT_CINNABAR, ACCENT_SAGE,
    RADIUS_BUTTON, RADIUS_CARD, RADIUS_INPUT, RADIUS_PILL, RADIUS_WINDOW,
};
