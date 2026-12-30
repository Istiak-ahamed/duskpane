//! Single-instance named mutex guard for Duskpane.

#[allow(unsafe_code)]
mod imp {
    use windows::core::w;
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
    use windows::Win32::System::Threading::CreateMutexW;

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
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if !self.handle.is_invalid() {
                let _ = unsafe { CloseHandle(self.handle) };
            }
        }
    }
}

pub use imp::SingleInstanceGuard;
