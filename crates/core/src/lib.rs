//! OS-agnostic core domain logic for Duskpane.
//!
//! Zero Windows dependencies so future native platforms can share scheduling,
//! configuration, circadian curves, and statistics models directly.

pub mod config;
pub mod curve;
pub mod scheduler;
pub mod stats;

pub use config::{
    DimmingConfig, DuskpaneConfig, GlassPreset, ProfilePreset, ScheduleConfig, SmartPauseConfig,
    ThemePreset, CONFIG_SCHEMA_VERSION, MAX_SAFE_DIM_OPACITY, MIN_ANTI_PWM_FLOOR_PERCENT,
};
pub use curve::{
    evaluate_circadian_curve, sample_24h_curve, split_dimming_with_anti_pwm, AntiPwmSplit,
    CircadianConfig, CircadianSample,
};
pub use scheduler::{ActivitySnapshot, BreakPhase, BreakScheduler, PauseReason, SchedulerEvent};
pub use stats::{
    compute_screen_score, compute_streak_days, parse_date_serial, DailyStats, ScreenScoreSummary,
};
