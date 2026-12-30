//! Smart pause detection via `SHQueryUserNotificationState` and `GetLastInputInfo`.

#[allow(unsafe_code)]
mod imp {
    use duskpane_core::ActivitySnapshot;
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE,
        QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN,
    };

    /// Samples current fullscreen, DND/quiet-time, screen-lock, and idle state.
    #[must_use]
    pub fn sample_activity() -> ActivitySnapshot {
        let mut snapshot = ActivitySnapshot::default();

        if let Ok(state) = unsafe { SHQueryUserNotificationState() } {
            match state {
                QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE => {
                    snapshot.fullscreen_or_presentation = true;
                }
                QUNS_QUIET_TIME => {
                    snapshot.do_not_disturb = true;
                }
                QUNS_NOT_PRESENT => {
                    snapshot.screen_locked = true;
                }
                _ => {}
            }
        }

        let mut info = LASTINPUTINFO {
            cbSize: u32::try_from(std::mem::size_of::<LASTINPUTINFO>()).unwrap_or(8),
            dwTime: 0,
        };
        if unsafe { GetLastInputInfo(&mut info) }.as_bool() {
            let now = unsafe { GetTickCount() };
            let elapsed_ms = now.wrapping_sub(info.dwTime);
            snapshot.idle_secs = u64::from(elapsed_ms / 1000);
        }

        snapshot
    }
}

pub use imp::sample_activity;
