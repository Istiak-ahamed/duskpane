//! Adaptive 5-state system tray icon specifications.

use crate::tokens::{Rgba, ACCENT_AMBER, ACCENT_CINNABAR, ACCENT_SAGE};

/// Uniform vector stroke width in logical pixels.
pub const UI_STROKE_WIDTH_PX: f32 = 1.5;

/// The 5 adaptive system tray icon states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayIconState {
    Active,
    Paused,
    NightWarmth,
    BreakDue,
    SafeMode,
}

/// Visual descriptor for rendering or selecting a tray icon state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrayIconDescriptor {
    pub state: TrayIconState,
    pub accent: Option<Rgba>,
    pub hollow_outline: bool,
    pub pulsing_rim: bool,
    pub slash_indicator: bool,
    pub tooltip: &'static str,
}

impl TrayIconState {
    #[must_use]
    pub const fn descriptor(self) -> TrayIconDescriptor {
        match self {
            Self::Active => TrayIconDescriptor {
                state: self,
                accent: Some(ACCENT_SAGE),
                hollow_outline: false,
                pulsing_rim: false,
                slash_indicator: false,
                tooltip: "Duskpane — Active",
            },
            Self::Paused => TrayIconDescriptor {
                state: self,
                accent: None,
                hollow_outline: true,
                pulsing_rim: false,
                slash_indicator: false,
                tooltip: "Duskpane — Paused",
            },
            Self::NightWarmth => TrayIconDescriptor {
                state: self,
                accent: Some(ACCENT_AMBER),
                hollow_outline: false,
                pulsing_rim: false,
                slash_indicator: false,
                tooltip: "Duskpane — Night Warmth Active",
            },
            Self::BreakDue => TrayIconDescriptor {
                state: self,
                accent: Some(ACCENT_AMBER),
                hollow_outline: false,
                pulsing_rim: true,
                slash_indicator: false,
                tooltip: "Duskpane — Break Coming Up",
            },
            Self::SafeMode => TrayIconDescriptor {
                state: self,
                accent: Some(ACCENT_CINNABAR),
                hollow_outline: true,
                pulsing_rim: false,
                slash_indicator: true,
                tooltip: "Duskpane — Safe / Restore Mode",
            },
        }
    }
}
