//! Visual tokens, glass material presets, and vector geometry helpers.

/// Surface translucency presets for Duskpane overlays and panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassMaterial {
    Clear,
    Default,
    Tinted,
}

/// Active color theme preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    DarkObsidian,
    LightDaytime,
}
