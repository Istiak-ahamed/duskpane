//! Deterministic, OS-agnostic break scheduler state machine.

use serde::{Deserialize, Serialize};

use crate::config::{ScheduleConfig, SmartPauseConfig};

/// Live user/system activity reported by the platform layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ActivitySnapshot {
    pub fullscreen_or_presentation: bool,
    pub do_not_disturb: bool,
    pub screen_locked: bool,
    pub idle_secs: u64,
}

/// Reason why the break scheduler is currently paused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PauseReason {
    Manual,
    SmartFullscreen,
    SmartDnd,
    UserIdle,
    ScreenLocked,
    SafeMode,
}

/// Current phase of the Duskpane break lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BreakPhase {
    Working {
        elapsed_secs: u64,
        remaining_secs: u64,
    },
    HeadsUp {
        remaining_secs: u64,
        snoozes_used: u8,
    },
    BreakActive {
        elapsed_secs: u64,
        remaining_secs: u64,
    },
    Cooldown {
        remaining_secs: u64,
    },
    Paused {
        reason: PauseReason,
    },
}

/// High-level transitions emitted by [`BreakScheduler::tick`] and user actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchedulerEvent {
    HeadsUpStarted {
        remaining_secs: u64,
    },
    BreakStarted {
        duration_secs: u64,
    },
    BreakCompleted,
    BreakSkipped,
    Snoozed {
        duration_secs: u64,
        snoozes_used: u8,
    },
    Paused {
        reason: PauseReason,
    },
    Resumed,
    PanicReset,
}

/// Pure-logic break timer for small-room/eyes-closed eye care.
#[derive(Debug, Clone)]
pub struct BreakScheduler {
    schedule: ScheduleConfig,
    smart_pause: SmartPauseConfig,
    phase: BreakPhase,
    work_elapsed_secs: u64,
    snoozes_used: u8,
    manual_paused: bool,
    manual_break_active: bool,
    safe_mode: bool,
}

impl BreakScheduler {
    #[must_use]
    pub fn new(schedule: ScheduleConfig, smart_pause: SmartPauseConfig) -> Self {
        let work_secs = schedule.work_interval_secs;
        Self {
            schedule,
            smart_pause,
            phase: BreakPhase::Working {
                elapsed_secs: 0,
                remaining_secs: work_secs,
            },
            work_elapsed_secs: 0,
            snoozes_used: 0,
            manual_paused: false,
            manual_break_active: false,
            safe_mode: false,
        }
    }

    #[must_use]
    pub fn phase(&self) -> BreakPhase {
        self.phase
    }

    #[must_use]
    pub fn snoozes_used(&self) -> u8 {
        self.snoozes_used
    }

    #[must_use]
    pub fn can_snooze(&self) -> bool {
        self.snoozes_used < self.schedule.max_snoozes_per_cycle
    }

    /// Updates schedule/smart-pause settings without breaking current state.
    pub fn update_config(&mut self, schedule: ScheduleConfig, smart_pause: SmartPauseConfig) {
        self.schedule = schedule;
        self.smart_pause = smart_pause;
    }

    /// Advances the scheduler by `dt_secs` given the latest platform activity.
    pub fn tick(&mut self, dt_secs: u64, activity: ActivitySnapshot) -> Vec<SchedulerEvent> {
        let mut events = Vec::new();

        if self.safe_mode {
            return events;
        }

        // Never let background DND / fullscreen / idle checks cancel a break that the
        // user explicitly triggered from the tray or dashboard.
        if !self.manual_break_active {
            if let Some(reason) = self.evaluate_pause_reason(activity) {
                if !matches!(self.phase, BreakPhase::Paused { reason: r } if r == reason) {
                    if matches!(reason, PauseReason::UserIdle | PauseReason::ScreenLocked) {
                        self.work_elapsed_secs = 0;
                        self.snoozes_used = 0;
                    }
                    self.phase = BreakPhase::Paused { reason };
                    events.push(SchedulerEvent::Paused { reason });
                }
                return events;
            }
        }

        if matches!(self.phase, BreakPhase::Paused { .. }) {
            self.phase = self.working_phase();
            events.push(SchedulerEvent::Resumed);
        }

        if dt_secs == 0 {
            return events;
        }

        match self.phase {
            BreakPhase::Working { .. } => {
                self.work_elapsed_secs = self.work_elapsed_secs.saturating_add(dt_secs);
                let total = self.schedule.work_interval_secs;
                let heads_up_start = total.saturating_sub(self.schedule.heads_up_secs);

                if self.work_elapsed_secs >= total {
                    self.enter_break(&mut events);
                } else if self.work_elapsed_secs >= heads_up_start {
                    let rem = total.saturating_sub(self.work_elapsed_secs);
                    self.phase = BreakPhase::HeadsUp {
                        remaining_secs: rem,
                        snoozes_used: self.snoozes_used,
                    };
                    events.push(SchedulerEvent::HeadsUpStarted {
                        remaining_secs: rem,
                    });
                } else {
                    self.phase = self.working_phase();
                }
            }
            BreakPhase::HeadsUp { remaining_secs, .. } => {
                self.work_elapsed_secs = self.work_elapsed_secs.saturating_add(dt_secs);
                if dt_secs >= remaining_secs {
                    self.enter_break(&mut events);
                } else {
                    self.phase = BreakPhase::HeadsUp {
                        remaining_secs: remaining_secs - dt_secs,
                        snoozes_used: self.snoozes_used,
                    };
                }
            }
            BreakPhase::BreakActive {
                elapsed_secs,
                remaining_secs,
            } => {
                if dt_secs >= remaining_secs {
                    events.push(SchedulerEvent::BreakCompleted);
                    self.manual_break_active = false;
                    self.work_elapsed_secs = 0;
                    self.snoozes_used = 0;
                    if self.schedule.cooldown_secs > 0 {
                        self.phase = BreakPhase::Cooldown {
                            remaining_secs: self.schedule.cooldown_secs,
                        };
                    } else {
                        self.phase = self.working_phase();
                    }
                } else {
                    self.phase = BreakPhase::BreakActive {
                        elapsed_secs: elapsed_secs.saturating_add(dt_secs),
                        remaining_secs: remaining_secs - dt_secs,
                    };
                }
            }
            BreakPhase::Cooldown { remaining_secs } => {
                if dt_secs >= remaining_secs {
                    self.phase = self.working_phase();
                } else {
                    self.phase = BreakPhase::Cooldown {
                        remaining_secs: remaining_secs - dt_secs,
                    };
                }
            }
            BreakPhase::Paused { .. } => {}
        }

        events
    }

    /// Delays an upcoming or active break by `snooze_duration_secs` if under the cap.
    pub fn snooze(&mut self) -> Option<SchedulerEvent> {
        if !self.can_snooze() {
            return None;
        }
        if !matches!(
            self.phase,
            BreakPhase::HeadsUp { .. } | BreakPhase::BreakActive { .. }
        ) {
            return None;
        }

        self.manual_break_active = false;
        self.snoozes_used = self.snoozes_used.saturating_add(1);
        let snooze_secs = self.schedule.snooze_duration_secs;
        self.work_elapsed_secs = self.schedule.work_interval_secs.saturating_sub(snooze_secs);
        self.phase = self.working_phase();

        Some(SchedulerEvent::Snoozed {
            duration_secs: snooze_secs,
            snoozes_used: self.snoozes_used,
        })
    }

    /// Gently dismisses the current heads-up or active break and starts a fresh cycle.
    pub fn skip_break(&mut self) -> Option<SchedulerEvent> {
        if !matches!(
            self.phase,
            BreakPhase::HeadsUp { .. } | BreakPhase::BreakActive { .. }
        ) {
            return None;
        }
        self.manual_break_active = false;
        self.work_elapsed_secs = 0;
        self.snoozes_used = 0;
        self.phase = self.working_phase();
        Some(SchedulerEvent::BreakSkipped)
    }

    /// Manually starts a break immediately (e.g., from tray menu or dashboard).
    pub fn trigger_break_now(&mut self) -> SchedulerEvent {
        self.manual_paused = false;
        self.safe_mode = false;
        self.manual_break_active = true;
        let duration = self.schedule.break_duration_secs;
        self.phase = BreakPhase::BreakActive {
            elapsed_secs: 0,
            remaining_secs: duration,
        };
        SchedulerEvent::BreakStarted {
            duration_secs: duration,
        }
    }

    /// Triggers the floating pre-break heads-up pill immediately (for live previews).
    pub fn trigger_heads_up_preview(&mut self) -> SchedulerEvent {
        self.manual_paused = false;
        self.safe_mode = false;
        self.manual_break_active = true;
        let heads_up = self.schedule.heads_up_secs.clamp(5, 15);
        self.work_elapsed_secs = self.schedule.work_interval_secs.saturating_sub(heads_up);
        self.phase = BreakPhase::HeadsUp {
            remaining_secs: heads_up,
            snoozes_used: self.snoozes_used,
        };
        SchedulerEvent::HeadsUpStarted {
            remaining_secs: heads_up,
        }
    }

    /// Toggles manual pause.
    pub fn set_manual_pause(&mut self, paused: bool) -> Option<SchedulerEvent> {
        if self.manual_paused == paused {
            return None;
        }
        self.manual_paused = paused;
        if paused {
            self.manual_break_active = false;
            self.phase = BreakPhase::Paused {
                reason: PauseReason::Manual,
            };
            Some(SchedulerEvent::Paused {
                reason: PauseReason::Manual,
            })
        } else {
            self.safe_mode = false;
            self.phase = self.working_phase();
            Some(SchedulerEvent::Resumed)
        }
    }

    /// Toggles pause/resume deterministically regardless of whether the current pause
    /// came from manual action, Safe Mode, or automatic Smart Pause.
    pub fn toggle_pause_resume(&mut self) -> SchedulerEvent {
        match self.phase {
            BreakPhase::Paused { .. } => {
                self.manual_paused = false;
                self.safe_mode = false;
                self.manual_break_active = false;
                self.phase = self.working_phase();
                SchedulerEvent::Resumed
            }
            _ => {
                self.manual_paused = true;
                self.manual_break_active = false;
                self.phase = BreakPhase::Paused {
                    reason: PauseReason::Manual,
                };
                SchedulerEvent::Paused {
                    reason: PauseReason::Manual,
                }
            }
        }
    }

    /// Emergency kill-switch: immediately clears overlays and enters Safe Mode pause.
    pub fn panic_reset(&mut self) -> SchedulerEvent {
        self.safe_mode = true;
        self.manual_paused = true;
        self.manual_break_active = false;
        self.work_elapsed_secs = 0;
        self.snoozes_used = 0;
        self.phase = BreakPhase::Paused {
            reason: PauseReason::SafeMode,
        };
        SchedulerEvent::PanicReset
    }

    fn evaluate_pause_reason(&self, activity: ActivitySnapshot) -> Option<PauseReason> {
        if self.manual_paused {
            return Some(PauseReason::Manual);
        }
        if activity.screen_locked {
            return Some(PauseReason::ScreenLocked);
        }
        if activity.idle_secs >= self.smart_pause.idle_reset_secs {
            return Some(PauseReason::UserIdle);
        }
        if self.smart_pause.pause_on_fullscreen && activity.fullscreen_or_presentation {
            return Some(PauseReason::SmartFullscreen);
        }
        if self.smart_pause.pause_on_dnd && activity.do_not_disturb {
            return Some(PauseReason::SmartDnd);
        }
        None
    }

    fn enter_break(&mut self, events: &mut Vec<SchedulerEvent>) {
        let duration = self.schedule.break_duration_secs;
        self.phase = BreakPhase::BreakActive {
            elapsed_secs: 0,
            remaining_secs: duration,
        };
        events.push(SchedulerEvent::BreakStarted {
            duration_secs: duration,
        });
    }

    fn working_phase(&self) -> BreakPhase {
        let total = self.schedule.work_interval_secs;
        let remaining = total.saturating_sub(self.work_elapsed_secs);
        BreakPhase::Working {
            elapsed_secs: self.work_elapsed_secs,
            remaining_secs: remaining,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_scheduler() -> BreakScheduler {
        let schedule = ScheduleConfig {
            work_interval_secs: 100,
            break_duration_secs: 25,
            heads_up_secs: 15,
            cooldown_secs: 5,
            snooze_duration_secs: 30,
            max_snoozes_per_cycle: 2,
            ..ScheduleConfig::default()
        };
        BreakScheduler::new(schedule, SmartPauseConfig::default())
    }

    #[test]
    fn full_small_room_break_cycle() {
        let mut s = test_scheduler();
        let active = ActivitySnapshot::default();

        assert!(s.tick(80, active).is_empty());
        assert_eq!(
            s.phase(),
            BreakPhase::Working {
                elapsed_secs: 80,
                remaining_secs: 20
            }
        );

        let ev = s.tick(5, active);
        assert_eq!(
            ev,
            vec![SchedulerEvent::HeadsUpStarted { remaining_secs: 15 }]
        );

        let ev = s.tick(15, active);
        assert_eq!(ev, vec![SchedulerEvent::BreakStarted { duration_secs: 25 }]);

        let ev = s.tick(25, active);
        assert_eq!(ev, vec![SchedulerEvent::BreakCompleted]);
        assert_eq!(s.phase(), BreakPhase::Cooldown { remaining_secs: 5 });

        assert!(s.tick(5, active).is_empty());
        assert_eq!(
            s.phase(),
            BreakPhase::Working {
                elapsed_secs: 0,
                remaining_secs: 100
            }
        );
    }

    #[test]
    fn snooze_respects_cycle_cap() {
        let mut s = test_scheduler();
        let active = ActivitySnapshot::default();
        s.tick(90, active);
        assert!(matches!(s.phase(), BreakPhase::HeadsUp { .. }));

        assert_eq!(
            s.snooze(),
            Some(SchedulerEvent::Snoozed {
                duration_secs: 30,
                snoozes_used: 1
            })
        );
        s.tick(20, active);
        assert!(matches!(s.phase(), BreakPhase::HeadsUp { .. }));

        assert_eq!(
            s.snooze(),
            Some(SchedulerEvent::Snoozed {
                duration_secs: 30,
                snoozes_used: 2
            })
        );
        assert!(!s.can_snooze());

        s.tick(20, active);
        assert_eq!(s.snooze(), None);
    }

    #[test]
    fn smart_pause_fullscreen_and_resume() {
        let mut s = test_scheduler();
        let fs = ActivitySnapshot {
            fullscreen_or_presentation: true,
            ..ActivitySnapshot::default()
        };
        let ev = s.tick(10, fs);
        assert_eq!(
            ev,
            vec![SchedulerEvent::Paused {
                reason: PauseReason::SmartFullscreen
            }]
        );

        let ev = s.tick(10, ActivitySnapshot::default());
        assert_eq!(ev, vec![SchedulerEvent::Resumed]);
        assert_eq!(
            s.phase(),
            BreakPhase::Working {
                elapsed_secs: 10,
                remaining_secs: 90
            }
        );
    }

    #[test]
    fn manual_break_is_not_cancelled_by_dnd() {
        let smart = SmartPauseConfig {
            pause_on_dnd: true,
            ..SmartPauseConfig::default()
        };
        let mut s = BreakScheduler::new(ScheduleConfig::default(), smart);
        let dnd = ActivitySnapshot {
            do_not_disturb: true,
            ..ActivitySnapshot::default()
        };

        // Background working pauses when opt-in DND is enabled
        let ev = s.tick(1, dnd);
        assert_eq!(
            ev,
            vec![SchedulerEvent::Paused {
                reason: PauseReason::SmartDnd
            }]
        );

        // Manually triggered break MUST continue ticking even under DND
        s.trigger_break_now();
        assert!(matches!(s.phase(), BreakPhase::BreakActive { .. }));
        let ev = s.tick(5, dnd);
        assert!(ev.is_empty());
        assert!(matches!(
            s.phase(),
            BreakPhase::BreakActive {
                elapsed_secs: 5,
                ..
            }
        ));
    }

    #[test]
    fn toggle_pause_resume_handles_safe_and_smart_pause() {
        let mut s = test_scheduler();
        // Working -> Manual pause -> Resume
        assert_eq!(
            s.toggle_pause_resume(),
            SchedulerEvent::Paused {
                reason: PauseReason::Manual
            }
        );
        assert_eq!(s.toggle_pause_resume(), SchedulerEvent::Resumed);
        assert!(matches!(s.phase(), BreakPhase::Working { .. }));

        // Smart pause (manual_paused == false) -> Resume
        let fs = ActivitySnapshot {
            fullscreen_or_presentation: true,
            ..ActivitySnapshot::default()
        };
        let _ = s.tick(1, fs);
        assert_eq!(
            s.phase(),
            BreakPhase::Paused {
                reason: PauseReason::SmartFullscreen
            }
        );
        assert_eq!(s.toggle_pause_resume(), SchedulerEvent::Resumed);
        assert!(matches!(s.phase(), BreakPhase::Working { .. }));

        // Safe Mode -> Resume
        s.panic_reset();
        assert_eq!(s.toggle_pause_resume(), SchedulerEvent::Resumed);
        assert!(matches!(s.phase(), BreakPhase::Working { .. }));
    }

    #[test]
    fn panic_reset_enters_safe_mode() {
        let mut s = test_scheduler();
        s.trigger_break_now();
        assert_eq!(s.panic_reset(), SchedulerEvent::PanicReset);
        assert_eq!(
            s.phase(),
            BreakPhase::Paused {
                reason: PauseReason::SafeMode
            }
        );
        assert!(s.tick(60, ActivitySnapshot::default()).is_empty());
    }
}
