//! OS-agnostic Screen Score and healthy break streak calculations.

use serde::{Deserialize, Serialize};

/// Daily local eye-health activity counters.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DailyStats {
    pub date_key: String,
    pub breaks_completed: u32,
    pub breaks_snoozed: u32,
    pub breaks_skipped: u32,
    pub rest_seconds: u64,
}

/// Summary rendered in the Duskpane Dashboard Overview.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ScreenScoreSummary {
    pub today_score: u8,
    pub today_breaks: u32,
    pub today_snoozes: u32,
    pub today_skips: u32,
    pub today_rest_secs: u64,
    pub streak_days: u32,
    pub total_breaks: u32,
}

/// Computes a calm, non-punishing daily eye-health Screen Score in `0..=100`.
#[must_use]
pub fn compute_screen_score(completed: u32, snoozed: u32, skipped: u32) -> u8 {
    let total_events = completed + skipped;
    let snooze_penalty = (snoozed.min(6) as f32) * 2.5;
    if total_events == 0 {
        return (100.0 - snooze_penalty).round().clamp(15.0, 100.0) as u8;
    }
    let completion_ratio = (completed as f32) / (total_events as f32);
    let volume_bonus = (completed.min(8) as f32 / 8.0) * 18.0;
    let raw = 20.0 + completion_ratio * 62.0 + volume_bonus - snooze_penalty;
    raw.round().clamp(15.0, 100.0) as u8
}

/// Parses a `YYYY-MM-DD` date key into a serial day index for streak calculation.
#[must_use]
pub fn parse_date_serial(date_key: &str) -> Option<i64> {
    let mut parts = date_key.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Howard Hinnant civil-from-days algorithm.
    let y_adj = y - i64::from(m <= 2);
    let era = y_adj.div_euclid(400);
    let yoe = y_adj.rem_euclid(400);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// Computes the active consecutive-day healthy break streak ending today (or yesterday).
#[must_use]
pub fn compute_streak_days(active_dates: &[String], today_key: &str) -> u32 {
    let Some(today) = parse_date_serial(today_key) else {
        return 0;
    };
    let mut days: Vec<i64> = active_dates
        .iter()
        .filter_map(|s| parse_date_serial(s))
        .collect();
    days.sort_unstable();
    days.dedup();
    if days.is_empty() {
        return 0;
    }

    let mut expected = if days.contains(&today) {
        today
    } else if days.contains(&(today - 1)) {
        today - 1
    } else {
        return 0;
    };

    let mut streak = 0u32;
    for &day in days.iter().rev() {
        if day > expected {
            continue;
        }
        if day == expected {
            streak += 1;
            expected -= 1;
        } else {
            break;
        }
    }
    streak
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_score_rewards_completed_breaks() {
        assert_eq!(compute_screen_score(0, 0, 0), 100);
        assert_eq!(compute_screen_score(8, 0, 0), 100);
        let with_skips = compute_screen_score(4, 1, 2);
        assert!(with_skips < 90 && with_skips > 50);
    }

    #[test]
    fn streak_counts_consecutive_days_across_month_boundary() {
        let dates = vec![
            "2026-11-29".to_owned(),
            "2026-11-30".to_owned(),
            "2026-12-01".to_owned(),
            "2026-12-02".to_owned(),
        ];
        assert_eq!(compute_streak_days(&dates, "2026-12-02"), 4);
        assert_eq!(compute_streak_days(&dates, "2026-12-03"), 4);
        assert_eq!(compute_streak_days(&dates, "2026-12-05"), 0);
    }
}
