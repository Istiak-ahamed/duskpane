//! Native Windows 11 accessibility preference queries.
//!
//! Honors Reduce Transparency, High Contrast, and Reduced Motion without
//! external crates or polling overhead.

#[allow(unsafe_code)]
mod imp {
    use duskpane_compose::AccessibilityFlags;
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SPI_GETHIGHCONTRAST,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };

    /// Reads current Windows accessibility settings into [`AccessibilityFlags`].
    #[must_use]
    pub fn query_accessibility_flags() -> AccessibilityFlags {
        AccessibilityFlags {
            reduce_transparency: is_transparency_disabled(),
            increase_contrast: is_high_contrast_enabled(),
            reduced_motion: is_reduced_motion_enabled(),
        }
    }

    fn is_reduced_motion_enabled() -> bool {
        let mut animations_enabled: i32 = 1;
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some(std::ptr::from_mut(&mut animations_enabled).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .is_ok();
        ok && animations_enabled == 0
    }

    fn is_high_contrast_enabled() -> bool {
        let mut hc = HIGHCONTRASTW {
            cbSize: u32::try_from(std::mem::size_of::<HIGHCONTRASTW>()).unwrap_or(16),
            ..Default::default()
        };
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETHIGHCONTRAST,
                hc.cbSize,
                Some(std::ptr::from_mut(&mut hc).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .is_ok();
        ok && (hc.dwFlags & HCF_HIGHCONTRASTON) == HCF_HIGHCONTRASTON
    }

    fn is_transparency_disabled() -> bool {
        let mut value: u32 = 1;
        let mut size: u32 = u32::try_from(std::mem::size_of::<u32>()).unwrap_or(4);
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                w!("EnableTransparency"),
                RRF_RT_REG_DWORD,
                None,
                Some(std::ptr::from_mut(&mut value).cast()),
                Some(&mut size),
            )
        };
        status.is_ok() && value == 0
    }
}

pub use imp::query_accessibility_flags;
