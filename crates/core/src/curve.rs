//! OS-agnostic 24-hour circadian warmth/dimming curve and Anti-PWM brightness splitter.

use std::f32::consts::PI;

use serde::{Deserialize, Serialize};

use crate::config::{MAX_SAFE_DIM_OPACITY, MIN_ANTI_PWM_FLOOR_PERCENT};

/// User parameters for the 24-hour circadian warmth & dimming schedule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CircadianConfig {
    pub enabled: bool,
    pub sunrise_hour: f32,
    pub sunset_hour: f32,
    pub transition_hours: f32,
    pub day_kelvin: u16,
    pub night_kelvin: u16,
    pub day_dim_opacity: f32,
    pub night_dim_opacity: f32,
}

impl Default for CircadianConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            sunrise_hour: 7.0,
            sunset_hour: 19.0,
            transition_hours: 2.0,
            day_kelvin: 6500,
            night_kelvin: 3400,
            day_dim_opacity: 0.0,
            night_dim_opacity: 0.28,
        }
    }
}

impl CircadianConfig {
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.sunrise_hour = self.sunrise_hour.clamp(4.0, 10.0);
        self.sunset_hour = self.sunset_hour.clamp(16.0, 22.5);
        self.transition_hours = self.transition_hours.clamp(0.5, 4.0);
        self.day_kelvin = self.day_kelvin.clamp(4500, 6500);
        self.night_kelvin = self.night_kelvin.clamp(2700, self.day_kelvin);
        self.day_dim_opacity = self.day_dim_opacity.clamp(0.0, MAX_SAFE_DIM_OPACITY);
        self.night_dim_opacity = self.night_dim_opacity.clamp(0.0, MAX_SAFE_DIM_OPACITY);
        self
    }
}

/// Evaluated circadian target at a specific time of day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircadianSample {
    pub night_factor: f32,
    pub kelvin: u16,
    pub dim_opacity: f32,
}

/// Smoothly evaluates the circadian curve for `minutes_since_midnight` (`0..1440`).
#[must_use]
pub fn evaluate_circadian_curve(
    minutes_since_midnight: u16,
    cfg: &CircadianConfig,
) -> CircadianSample {
    let hour = f32::from(minutes_since_midnight % 1440) / 60.0;
    let half_t = (cfg.transition_hours * 0.5).max(0.25);

    let sunrise_start = cfg.sunrise_hour - half_t;
    let sunrise_end = cfg.sunrise_hour + half_t;
    let sunset_start = cfg.sunset_hour - half_t;
    let sunset_end = cfg.sunset_hour + half_t;

    let night_factor = if hour < sunrise_start || hour >= sunset_end {
        1.0
    } else if hour <= sunrise_end {
        let t = (hour - sunrise_start) / (sunrise_end - sunrise_start);
        0.5 * (1.0 + (PI * t).cos())
    } else if hour < sunset_start {
        0.0
    } else {
        let t = (hour - sunset_start) / (sunset_end - sunset_start);
        0.5 * (1.0 - (PI * t).cos())
    };

    let day_k = f32::from(cfg.day_kelvin);
    let night_k = f32::from(cfg.night_kelvin);
    let kelvin = (day_k + (night_k - day_k) * night_factor).round() as u16;
    let dim_opacity = (cfg.day_dim_opacity
        + (cfg.night_dim_opacity - cfg.day_dim_opacity) * night_factor)
        .clamp(0.0, MAX_SAFE_DIM_OPACITY);

    CircadianSample {
        night_factor,
        kelvin,
        dim_opacity,
    }
}

/// Samples 48 evenly spaced points across 24 hours (every 30 minutes) for UI curve charts.
#[must_use]
pub fn sample_24h_curve(cfg: &CircadianConfig) -> [CircadianSample; 48] {
    let mut out = [CircadianSample {
        night_factor: 0.0,
        kelvin: cfg.day_kelvin,
        dim_opacity: 0.0,
    }; 48];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = evaluate_circadian_curve((i as u16) * 30, cfg);
    }
    out
}

/// Hardware + software attenuation split honoring the Anti-PWM Floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AntiPwmSplit {
    /// Physical DDC/CI monitor backlight level (`anti_pwm_floor..=100`).
    pub hardware_backlight_percent: u8,
    /// Additional HDR-safe software overlay attenuation (`0.0..=MAX_SAFE_DIM_OPACITY`).
    pub software_dim_opacity: f32,
}

/// Splits a desired perceived luminance reduction (`dim_opacity: 0.0..=0.78`) into:
/// - Physical DDC/CI backlight clamped strictly at `>= anti_pwm_floor_percent` (`>= 35%`)
/// - Seamless HDR-safe software overlay attenuation for any dimming deeper than the PWM floor.
#[must_use]
pub fn split_dimming_with_anti_pwm(dim_opacity: f32, anti_pwm_floor_percent: u8) -> AntiPwmSplit {
    let floor = anti_pwm_floor_percent.clamp(MIN_ANTI_PWM_FLOOR_PERCENT, 100);
    let dim = dim_opacity.clamp(0.0, MAX_SAFE_DIM_OPACITY);
    let desired_luminance = (1.0 - dim) * 100.0;

    if desired_luminance >= f32::from(floor) {
        AntiPwmSplit {
            hardware_backlight_percent: desired_luminance.round().clamp(f32::from(floor), 100.0)
                as u8,
            software_dim_opacity: 0.0,
        }
    } else {
        let ratio = (desired_luminance / f32::from(floor)).clamp(0.0, 1.0);
        AntiPwmSplit {
            hardware_backlight_percent: floor,
            software_dim_opacity: (1.0 - ratio).clamp(0.0, MAX_SAFE_DIM_OPACITY),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circadian_curve_is_day_at_noon_and_warm_at_midnight() {
        let cfg = CircadianConfig::default();
        let noon = evaluate_circadian_curve(12 * 60, &cfg);
        assert_eq!(noon.kelvin, 6500);
        assert!((noon.dim_opacity - 0.0).abs() < 1e-5);

        let midnight = evaluate_circadian_curve(0, &cfg);
        assert_eq!(midnight.kelvin, 3400);
        assert!((midnight.dim_opacity - 0.28).abs() < 1e-4);

        let sunset = evaluate_circadian_curve(19 * 60, &cfg);
        assert!((sunset.night_factor - 0.5).abs() < 0.02);
    }

    #[test]
    fn anti_pwm_split_never_drops_hardware_below_floor() {
        let mild = split_dimming_with_anti_pwm(0.30, 40);
        assert_eq!(mild.hardware_backlight_percent, 70);
        assert!((mild.software_dim_opacity - 0.0).abs() < 1e-5);

        let deep = split_dimming_with_anti_pwm(0.70, 40);
        assert_eq!(deep.hardware_backlight_percent, 40);
        assert!((deep.software_dim_opacity - 0.25).abs() < 0.01);

        let extreme = split_dimming_with_anti_pwm(0.78, 10);
        assert_eq!(
            extreme.hardware_backlight_percent,
            MIN_ANTI_PWM_FLOOR_PERCENT
        );
    }
}
