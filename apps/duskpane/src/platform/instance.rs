//! Single-instance named mutex guard and existing-instance wake-up signaling.

#[allow(unsafe_code)]
mod imp {
    use windows::core::w;
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, LPARAM, WPARAM,
    };
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_APP};

    /// Window class name of the hidden main controller window.
    pub const CONTROLLER_CLASS_NAME: windows::core::PCWSTR = w!("DuskpaneControllerWindow");

    /// Custom message sent by a secondary launch to bring the Dashboard to the foreground.
    pub const WM_APP_SHOW_DASHBOARD: u32 = WM_APP + 0x22;

    /// Holds the process-wide single-instance mutex until dropped.
    pub struct SingleInstanceGuard {
        handle: HANDLE,
    }

    impl SingleInstanceGuard {
        /// Acquires the named mutex. Returns `Ok(None)` if another instance is already running.
        pub fn try_acquire() -> Result<Option<Self>, String> {
            let handle = unsafe { CreateMutexW(None, false, w!("Local\\DuskpaneSingleInstance")) }
                .map_err(|e| format!("failed to create instance mutex: {e}"))?;

            let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
            if already_exists {
                let _ = unsafe { CloseHandle(handle) };
                return Ok(None);
            }

            Ok(Some(Self { handle }))
        }

        /// Signals the already-running Duskpane instance to open and focus its Dashboard.
        pub fn notify_existing_instance() {
            if let Ok(hwnd) = unsafe { FindWindowW(CONTROLLER_CLASS_NAME, None) } {
                if !hwnd.0.is_null() {
                    let _ = unsafe {
                        PostMessageW(Some(hwnd), WM_APP_SHOW_DASHBOARD, WPARAM(0), LPARAM(0))
                    };
                }
            }
        }
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if !self.handle.is_invalid() {
                let _ = unsafe { CloseHandle(self.handle) };
            }
        }
    }
}

pub use imp::{SingleInstanceGuard, CONTROLLER_CLASS_NAME, WM_APP_SHOW_DASHBOARD};
