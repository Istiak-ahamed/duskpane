//! Configuration schema, defaults, validation, and JSON serialization.

use serde::{Deserialize, Serialize};

use crate::curve::CircadianConfig;

/// Current configuration schema version.
pub const CONFIG_SCHEMA_VERSION: u32 = 1;

/// Maximum allowed software dimming opacity so the screen never becomes unusable.
pub const MAX_SAFE_DIM_OPACITY: f32 = 0.78;

/// Minimum hardware backlight percentage to avoid low-duty PWM panel flicker.
pub const MIN_ANTI_PWM_FLOOR_PERCENT: u8 = 35;

/// Built-in break cadence profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProfilePreset {
    /// Engineered for small rooms: eyes-closed rest and gentle blink pacing.
    #[default]
    SmallRoomEyesClosed,
    /// Traditional 20-minute interval with 20-second break.
    Classic202020,
    /// Longer deep-work blocks with a 60-second rest.
    DeepFocus,
    /// User-customized intervals.
    Custom,
}

/// Visual theme mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreset {
    #[default]
    DarkObsidian,
    LightDaytime,
}

/// Surface translucency preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GlassPreset {
    Clear,
    #[default]
    Default,
    Tinted,
}

/// Break timing and snooze behavior.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScheduleConfig {
    pub profile: ProfilePreset,
    pub work_interval_secs: u64,
    pub break_duration_secs: u64,
    pub heads_up_secs: u64,
    pub cooldown_secs: u64,
    pub snooze_duration_secs: u64,
    pub max_snoozes_per_cycle: u8,
    pub blink_pacing_enabled: bool,
}

impl ScheduleConfig {
    /// Returns the recommended defaults for a given profile preset.
    #[must_use]
    pub fn for_profile(profile: ProfilePreset) -> Self {
        match profile {
            ProfilePreset::SmallRoomEyesClosed | ProfilePreset::Custom => Self {
                profile,
                work_interval_secs: 20 * 60,
                break_duration_secs: 25,
                heads_up_secs: 15,
                cooldown_secs: 5,
                snooze_duration_secs: 3 * 60,
                max_snoozes_per_cycle: 2,
                blink_pacing_enabled: true,
            },
            ProfilePreset::Classic202020 => Self {
                profile,
                work_interval_secs: 20 * 60,
                break_duration_secs: 20,
                heads_up_secs: 10,
                cooldown_secs: 5,
                snooze_duration_secs: 3 * 60,
                max_snoozes_per_cycle: 2,
                blink_pacing_enabled: false,
            },
            ProfilePreset::DeepFocus => Self {
                profile,
                work_interval_secs: 45 * 60,
                break_duration_secs: 60,
                heads_up_secs: 20,
                cooldown_secs: 10,
                snooze_duration_secs: 5 * 60,
                max_snoozes_per_cycle: 2,
                blink_pacing_enabled: true,
            },
        }
    }
}

impl Default for ScheduleConfig {
    fn default() -> Self {
        Self::for_profile(ProfilePreset::SmallRoomEyesClosed)
    }
}

/// HDR-safe software dim/warmth settings and DDC/CI Anti-PWM floor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DimmingConfig {
    pub enabled: bool,
    /// Software overlay attenuation in `0.0..=MAX_SAFE_DIM_OPACITY`.
    pub dim_opacity: f32,
    /// Color temperature target in Kelvin (`2700..=6500`).
    pub warmth_kelvin: u16,
    /// Enable physical DDC/CI monitor brightness control alongside Anti-PWM clamping.
    pub ddc_enabled: bool,
    /// Minimum physical monitor backlight percentage (`35..=100`) for DDC/CI.
    pub anti_pwm_floor_percent: u8,
}

impl Default for DimmingConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            dim_opacity: 0.22,
            warmth_kelvin: 4200,
            ddc_enabled: false,
            anti_pwm_floor_percent: 40,
        }
    }
}

/// Conditions under which Duskpane automatically pauses break overlays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SmartPauseConfig {
    pub pause_on_fullscreen: bool,
    pub pause_on_dnd: bool,
    /// Idle seconds after which the active work timer resets cleanly.
    pub idle_reset_secs: u64,
}

impl Default for SmartPauseConfig {
    fn default() -> Self {
        Self {
            pause_on_fullscreen: true,
            // Opt-in because many Windows 11 users keep Focus Assist / DND enabled all day.
            pause_on_dnd: false,
            idle_reset_secs: 180,
        }
    }
}

/// Root user configuration persisted as JSON.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DuskpaneConfig {
    pub schema_version: u32,
    pub schedule: ScheduleConfig,
    pub theme: ThemePreset,
    pub glass: GlassPreset,
    pub dimming: DimmingConfig,
    pub circadian: CircadianConfig,
    pub smart_pause: SmartPauseConfig,
    pub panic_hotkey: String,
    pub autostart: bool,
    pub opt_in_update_check: bool,
    pub onboarding_completed: bool,
}

impl Default for DuskpaneConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            schedule: ScheduleConfig::default(),
            theme: ThemePreset::DarkObsidian,
            glass: GlassPreset::Default,
            dimming: DimmingConfig::default(),
            circadian: CircadianConfig::default(),
            smart_pause: SmartPauseConfig::default(),
            panic_hotkey: "Ctrl+Alt+Shift+Escape".to_owned(),
            autostart: false,
            opt_in_update_check: false,
            onboarding_completed: false,
        }
    }
}

impl DuskpaneConfig {
    /// Clamps out-of-range fields to safe operational bounds.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.schema_version = CONFIG_SCHEMA_VERSION;
        self.schedule.work_interval_secs = self.schedule.work_interval_secs.clamp(60, 4 * 3600);
        self.schedule.break_duration_secs = self.schedule.break_duration_secs.clamp(10, 15 * 60);
        self.schedule.heads_up_secs = self
            .schedule
            .heads_up_secs
            .min(self.schedule.work_interval_secs / 2)
            .clamp(5, 120);
        self.schedule.cooldown_secs = self.schedule.cooldown_secs.clamp(0, 60);
        self.schedule.snooze_duration_secs = self.schedule.snooze_duration_secs.clamp(30, 30 * 60);
        self.schedule.max_snoozes_per_cycle = self.schedule.max_snoozes_per_cycle.min(10);

        self.dimming.dim_opacity = if self.dimming.dim_opacity.is_finite() {
            self.dimming.dim_opacity.clamp(0.0, MAX_SAFE_DIM_OPACITY)
        } else {
            0.0
        };
        self.dimming.warmth_kelvin = self.dimming.warmth_kelvin.clamp(2700, 6500);
        self.dimming.anti_pwm_floor_percent = self
            .dimming
            .anti_pwm_floor_percent
            .clamp(MIN_ANTI_PWM_FLOOR_PERCENT, 100);
        self.circadian = self.circadian.sanitized();

        self.smart_pause.idle_reset_secs = self.smart_pause.idle_reset_secs.clamp(30, 3600);

        if self.panic_hotkey.trim().is_empty() {
            self.panic_hotkey = "Ctrl+Alt+Shift+Escape".to_owned();
        }
        self
    }

    /// Serializes configuration to pretty-printed JSON.
    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Parses JSON configuration and sanitizes all fields into safe bounds.
    pub fn from_json_str(raw: &str) -> Result<Self, serde_json::Error> {
        let parsed: Self = serde_json::from_str(raw)?;
        Ok(parsed.sanitized())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_round_trips_json() {
        let cfg = DuskpaneConfig::default();
        let json = cfg.to_json_pretty().expect("serialize");
        let parsed = DuskpaneConfig::from_json_str(&json).expect("deserialize");
        assert_eq!(parsed, cfg);
        assert_eq!(parsed.schedule.profile, ProfilePreset::SmallRoomEyesClosed);
        assert_eq!(parsed.theme, ThemePreset::DarkObsidian);
        assert!(!parsed.opt_in_update_check);
    }

    #[test]
    fn sanitize_clamps_unsafe_values() {
        let mut cfg = DuskpaneConfig::default();
        cfg.dimming.dim_opacity = 0.99;
        cfg.dimming.warmth_kelvin = 1000;
        cfg.dimming.anti_pwm_floor_percent = 5;
        cfg.schedule.work_interval_secs = 5;
        cfg.panic_hotkey = "   ".to_owned();

        let safe = cfg.sanitized();
        assert!((safe.dimming.dim_opacity - MAX_SAFE_DIM_OPACITY).abs() < f32::EPSILON);
        assert_eq!(safe.dimming.warmth_kelvin, 2700);
        assert_eq!(
            safe.dimming.anti_pwm_floor_percent,
            MIN_ANTI_PWM_FLOOR_PERCENT
        );
        assert_eq!(safe.schedule.work_interval_secs, 60);
        assert_eq!(safe.panic_hotkey, "Ctrl+Alt+Shift+Escape");
    }

    #[test]
    fn partial_json_uses_defaults() {
        let parsed = DuskpaneConfig::from_json_str(r#"{"theme":"light_daytime"}"#).expect("parse");
        assert_eq!(parsed.theme, ThemePreset::LightDaytime);
        assert_eq!(parsed.schedule.work_interval_secs, 20 * 60);
    }
}
