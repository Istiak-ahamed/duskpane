//! Per-user Windows startup (`HKCU\...\Run`) management.

#[allow(unsafe_code)]
mod imp {
    use windows::core::{w, PCWSTR};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RRF_RT_REG_SZ,
    };

    const RUN_SUBKEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const VALUE_NAME: PCWSTR = w!("Duskpane");

    /// Checks whether Duskpane is registered to launch on Windows startup.
    #[must_use]
    pub fn is_enabled() -> bool {
        let mut size = 0u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                RUN_SUBKEY,
                VALUE_NAME,
                RRF_RT_REG_SZ,
                None,
                None,
                Some(&mut size),
            )
        };
        status.is_ok() && size > 2
    }

    /// Enables or disables launch-on-startup for the current user (`--minimized`).
    pub fn set_enabled(enable: bool) -> Result<(), String> {
        let mut hkey = HKEY::default();
        unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                RUN_SUBKEY,
                Some(0),
                KEY_SET_VALUE,
                &mut hkey,
            )
        }
        .ok()
        .map_err(|e| format!("RegOpenKeyExW Run key failed: {e}"))?;

        let result = if enable {
            let exe = std::env::current_exe()
                .map_err(|e| format!("failed to resolve current exe path: {e}"))?;
            let cmd = format!("\"{}\" --minimized\0", exe.display());
            let wide: Vec<u16> = cmd.encode_utf16().collect();
            let byte_slice =
                unsafe { core::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2) };
            unsafe { RegSetValueExW(hkey, VALUE_NAME, Some(0), REG_SZ, Some(byte_slice)) }
                .ok()
                .map_err(|e| format!("RegSetValueExW failed: {e}"))
        } else {
            // Deleting an already-absent value is not an error.
            let _ = unsafe { RegDeleteValueW(hkey, VALUE_NAME) };
            Ok(())
        };

        let _ = unsafe { RegCloseKey(hkey) };
        result
    }
}

pub use imp::{is_enabled, set_enabled};
