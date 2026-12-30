//! Local-only SQLite persistence for Screen Score and daily eye-health streaks.
//!
//! Stored strictly under `%APPDATA%\Duskpane\stats.db` with zero cloud sync or telemetry.

use std::path::PathBuf;

use duskpane_core::{compute_screen_score, compute_streak_days, ScreenScoreSummary};
use rusqlite::{params, Connection};

/// Local SQLite eye-health statistics store.
pub struct StatsStore {
    conn: Connection,
}

impl StatsStore {
    /// Opens or initializes `%APPDATA%\Duskpane\stats.db`.
    pub fn open_default() -> Result<Self, String> {
        let path = default_db_path().ok_or_else(|| "APPDATA unavailable".to_owned())?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create Duskpane data dir: {e}"))?;
        }
        Self::open_path(path)
    }

    /// Opens or initializes a SQLite store at `path` (used by tests and custom paths).
    pub fn open_path(path: PathBuf) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|e| format!("sqlite open failed: {e}"))?;
        Self::init_schema(conn)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| format!("sqlite mem failed: {e}"))?;
        Self::init_schema(conn)
    }

    fn init_schema(conn: Connection) -> Result<Self, String> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS daily_stats (
                 date_key TEXT PRIMARY KEY,
                 breaks_completed INTEGER NOT NULL DEFAULT 0,
                 breaks_snoozed INTEGER NOT NULL DEFAULT 0,
                 breaks_skipped INTEGER NOT NULL DEFAULT 0,
                 rest_seconds INTEGER NOT NULL DEFAULT 0
             );",
        )
        .map_err(|e| format!("sqlite schema init failed: {e}"))?;
        Ok(Self { conn })
    }

    pub fn record_break_completed(&self, date_key: &str, rest_secs: u64) {
        let _ = self.conn.execute(
            "INSERT INTO daily_stats (date_key, breaks_completed, rest_seconds)
             VALUES (?1, 1, ?2)
             ON CONFLICT(date_key) DO UPDATE SET
                 breaks_completed = breaks_completed + 1,
                 rest_seconds = rest_seconds + excluded.rest_seconds;",
            params![date_key, rest_secs as i64],
        );
    }

    pub fn record_snooze(&self, date_key: &str) {
        let _ = self.conn.execute(
            "INSERT INTO daily_stats (date_key, breaks_snoozed)
             VALUES (?1, 1)
             ON CONFLICT(date_key) DO UPDATE SET
                 breaks_snoozed = breaks_snoozed + 1;",
            params![date_key],
        );
    }

    pub fn record_skip(&self, date_key: &str) {
        let _ = self.conn.execute(
            "INSERT INTO daily_stats (date_key, breaks_skipped)
             VALUES (?1, 1)
             ON CONFLICT(date_key) DO UPDATE SET
                 breaks_skipped = breaks_skipped + 1;",
            params![date_key],
        );
    }

    /// Loads today's Screen Score, break counts, and consecutive healthy streak days.
    #[must_use]
    pub fn load_summary(&self, today_key: &str) -> ScreenScoreSummary {
        let (today_breaks, today_snoozed, today_skipped, today_rest_secs) = self
            .conn
            .query_row(
                "SELECT breaks_completed, breaks_snoozed, breaks_skipped, rest_seconds
                 FROM daily_stats WHERE date_key = ?1",
                params![today_key],
                |row| {
                    Ok((
                        row.get::<_, i64>(0).unwrap_or(0).max(0) as u32,
                        row.get::<_, i64>(1).unwrap_or(0).max(0) as u32,
                        row.get::<_, i64>(2).unwrap_or(0).max(0) as u32,
                        row.get::<_, i64>(3).unwrap_or(0).max(0) as u64,
                    ))
                },
            )
            .unwrap_or((0, 0, 0, 0));

        let total_breaks: u32 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(breaks_completed), 0) FROM daily_stats",
                [],
                |row| Ok(row.get::<_, i64>(0).unwrap_or(0).max(0) as u32),
            )
            .unwrap_or(0);

        let mut active_dates = Vec::new();
        if let Ok(mut stmt) = self
            .conn
            .prepare("SELECT date_key FROM daily_stats WHERE breaks_completed > 0")
        {
            if let Ok(rows) = stmt.query_map([], |row| row.get::<_, String>(0)) {
                for date in rows.flatten() {
                    active_dates.push(date);
                }
            }
        }

        let today_score = compute_screen_score(today_breaks, today_snoozed, today_skipped);
        let streak_days = compute_streak_days(&active_dates, today_key);

        ScreenScoreSummary {
            today_score,
            today_breaks,
            today_snoozes: today_snoozed,
            today_skips: today_skipped,
            today_rest_secs,
            streak_days,
            total_breaks,
        }
    }
}

fn default_db_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("Duskpane").join("stats.db"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_records_breaks_and_computes_streak() {
        let store = StatsStore::open_in_memory().expect("open in memory");
        store.record_break_completed("2026-12-29", 25);
        store.record_break_completed("2026-12-30", 25);
        store.record_break_completed("2026-12-30", 25);
        store.record_snooze("2026-12-30");

        let summary = store.load_summary("2026-12-30");
        assert_eq!(summary.today_breaks, 2);
        assert_eq!(summary.today_rest_secs, 50);
        assert_eq!(summary.total_breaks, 3);
        assert_eq!(summary.streak_days, 2);
        assert!(summary.today_score >= 80);
    }
}
