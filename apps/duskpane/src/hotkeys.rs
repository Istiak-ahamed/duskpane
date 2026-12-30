//! Global panic kill-switch hotkey (`Ctrl+Alt+Shift+Escape`).

#[allow(unsafe_code)]
mod imp {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VK_ESCAPE,
    };

    /// Identifier for the global panic kill-switch hotkey.
    pub const PANIC_HOTKEY_ID: i32 = 0x4450_0001;

    /// RAII guard for the registered panic kill-switch hotkey.
    pub struct PanicHotkey {
        hwnd: HWND,
        registered: bool,
    }

    impl PanicHotkey {
        /// Registers `Ctrl+Alt+Shift+Escape` on the given message window.
        pub fn register(hwnd: HWND) -> Result<Self, String> {
            let modifiers = MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
            unsafe {
                RegisterHotKey(
                    Some(hwnd),
                    PANIC_HOTKEY_ID,
                    modifiers,
                    u32::from(VK_ESCAPE.0),
                )
            }
            .map_err(|e| format!("failed to register panic hotkey: {e}"))?;
            Ok(Self {
                hwnd,
                registered: true,
            })
        }
    }

    impl Drop for PanicHotkey {
        fn drop(&mut self) {
            if self.registered {
                let _ = unsafe { UnregisterHotKey(Some(self.hwnd), PANIC_HOTKEY_ID) };
                self.registered = false;
            }
        }
    }
}

pub use imp::{PanicHotkey, PANIC_HOTKEY_ID};
