//! OS-agnostic core domain logic for Duskpane.
//!
//! Zero Windows dependencies so future native platforms can share scheduling,
//! configuration, and circadian curve logic directly.

pub mod config;
pub mod scheduler;

pub use config::{
    DimmingConfig, DuskpaneConfig, GlassPreset, ProfilePreset, ScheduleConfig, SmartPauseConfig,
    ThemePreset, CONFIG_SCHEMA_VERSION, MAX_SAFE_DIM_OPACITY, MIN_ANTI_PWM_FLOOR_PERCENT,
};
pub use scheduler::{ActivitySnapshot, BreakPhase, BreakScheduler, PauseReason, SchedulerEvent};
