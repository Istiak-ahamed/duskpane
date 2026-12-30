//! OS-agnostic core domain logic for Duskpane.
//!
//! Covers small-room/eyes-closed break scheduling, configuration schema,
//! and future circadian curve / local statistics models.

use serde::{Deserialize, Serialize};

/// Represents the current phase of the break cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BreakPhase {
    Working,
    HeadsUp,
    BreakActive,
    Cooldown,
    Paused,
}

#[cfg(test)]
mod tests {
    use super::BreakPhase;

    #[test]
    fn phase_equality_works() {
        assert_eq!(BreakPhase::Working, BreakPhase::Working);
        assert_ne!(BreakPhase::Working, BreakPhase::BreakActive);
    }

    #[test]
    fn phase_json_round_trip() {
        let json = serde_json::to_string(&BreakPhase::BreakActive).expect("serialize");
        assert_eq!(json, "\"break_active\"");
        let parsed: BreakPhase = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, BreakPhase::BreakActive);
    }
}
