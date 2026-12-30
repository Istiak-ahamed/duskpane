//! Native Win32 DDC/CI hardware monitor brightness controller with Anti-PWM Floor.
//!
//! Uses `dxva2.dll` (`GetPhysicalMonitorsFromHMONITOR`, `SetMonitorBrightness`) and
//! guarantees physical monitor backlight never dips below the Anti-PWM floor (>= 35%).
//! Original monitor brightness is cached and restored cleanly on exit or `--restore`.

#[allow(unsafe_code)]
mod imp {
    use duskpane_core::MIN_ANTI_PWM_FLOOR_PERCENT;
    use windows::core::BOOL;
    use windows::Win32::Devices::Display::{
        DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
        GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
    };
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
    use windows::Win32::System::SystemInformation::GetLocalTime;

    struct CachedMonitor {
        handle: windows::Win32::Foundation::HANDLE,
        min_brightness: u32,
        max_brightness: u32,
        original_brightness: u32,
        last_applied: Option<u32>,
    }

    /// Owns physical monitor DDC/CI handles and guarantees clean restoration on drop.
    pub struct DdcController {
        monitors: Vec<CachedMonitor>,
        physical_raw: Vec<PHYSICAL_MONITOR>,
    }

    impl DdcController {
        /// Probes connected monitors for DDC/CI brightness capability (graceful on laptop eDP).
        #[must_use]
        pub fn discover() -> Self {
            let mut hmonitors: Vec<HMONITOR> = Vec::new();
            unsafe {
                let _ = EnumDisplayMonitors(
                    None,
                    None,
                    Some(enum_monitor_proc),
                    LPARAM(std::ptr::from_mut(&mut hmonitors) as isize),
                );
            }

            let mut physical_raw = Vec::new();
            let mut monitors = Vec::new();

            for hmon in hmonitors {
                let mut count = 0u32;
                if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count) }.is_err()
                    || count == 0
                {
                    continue;
                }
                let mut batch = vec![PHYSICAL_MONITOR::default(); count as usize];
                if unsafe { GetPhysicalMonitorsFromHMONITOR(hmon, &mut batch) }.is_err() {
                    continue;
                }
                for pm in batch {
                    let mut min_b = 0u32;
                    let mut cur_b = 0u32;
                    let mut max_b = 100u32;
                    let ok = unsafe {
                        GetMonitorBrightness(
                            pm.hPhysicalMonitor,
                            &mut min_b,
                            &mut cur_b,
                            &mut max_b,
                        )
                    } != 0;
                    if ok && max_b > min_b {
                        monitors.push(CachedMonitor {
                            handle: pm.hPhysicalMonitor,
                            min_brightness: min_b,
                            max_brightness: max_b,
                            original_brightness: cur_b,
                            last_applied: None,
                        });
                    }
                    physical_raw.push(pm);
                }
            }

            Self {
                monitors,
                physical_raw,
            }
        }

        /// Number of DDC/CI-controllable physical monitors discovered.
        #[must_use]
        pub fn monitor_count(&self) -> usize {
            self.monitors.len()
        }

        /// Applies hardware brightness clamped strictly at `>= anti_pwm_floor` (`>= 35%`).
        pub fn apply_brightness(&mut self, target_percent: u8, anti_pwm_floor: u8) {
            let floor = anti_pwm_floor.clamp(MIN_ANTI_PWM_FLOOR_PERCENT, 100);
            let clamped = target_percent.clamp(floor, 100);

            for mon in &mut self.monitors {
                let span = mon.max_brightness.saturating_sub(mon.min_brightness);
                let target_raw = mon.min_brightness + (span * u32::from(clamped)) / 100;
                if mon.last_applied == Some(target_raw) {
                    continue;
                }
                if unsafe { SetMonitorBrightness(mon.handle, target_raw) } != 0 {
                    mon.last_applied = Some(target_raw);
                }
            }
        }

        /// Restores every discovered monitor back to its original pre-Duskpane brightness.
        pub fn restore_original(&mut self) {
            for mon in &mut self.monitors {
                if mon.last_applied.is_some() {
                    let _ = unsafe { SetMonitorBrightness(mon.handle, mon.original_brightness) };
                    mon.last_applied = None;
                }
            }
        }
    }

    impl Drop for DdcController {
        fn drop(&mut self) {
            self.restore_original();
            if !self.physical_raw.is_empty() {
                let _ = unsafe { DestroyPhysicalMonitors(&self.physical_raw) };
            }
        }
    }

    /// Returns current local wall-clock minutes since midnight (`0..1440`).
    #[must_use]
    pub fn local_minutes_since_midnight() -> u16 {
        let st = unsafe { GetLocalTime() };
        st.wHour.saturating_mul(60).saturating_add(st.wMinute) % 1440
    }

    /// Returns current local date formatted as `YYYY-MM-DD`.
    #[must_use]
    pub fn local_date_key() -> String {
        let st = unsafe { GetLocalTime() };
        format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay)
    }

    unsafe extern "system" fn enum_monitor_proc(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let list = &mut *(data.0 as *mut Vec<HMONITOR>);
        list.push(hmon);
        BOOL(1)
    }
}

pub use imp::{local_date_key, local_minutes_since_midnight, DdcController};
