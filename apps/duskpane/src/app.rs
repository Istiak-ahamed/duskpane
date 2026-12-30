//! Main Windows application controller and message pump.

#[allow(unsafe_code)]
mod imp {
    use std::path::PathBuf;

    use duskpane_compose::TrayIconState;
    use duskpane_core::{BreakPhase, BreakScheduler, DuskpaneConfig, PauseReason};
    use duskpane_motion::{SpringConfig, SpringState};
    use windows::core::w;
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        GetWindowLongPtrW, KillTimer, PostQuitMessage, RegisterClassExW, SetTimer,
        SetWindowLongPtrW, TranslateMessage, GWLP_USERDATA, MSG, WINDOW_EX_STYLE, WINDOW_STYLE,
        WM_COMMAND, WM_DESTROY, WM_HOTKEY, WM_RBUTTONUP, WM_TIMER, WNDCLASSEXW,
    };

    use crate::hotkeys::{PanicHotkey, PANIC_HOTKEY_ID};
    use crate::platform::overlay::DimOverlay;
    use crate::platform::pause::sample_activity;
    use crate::tray::{
        TrayController, CMD_EXIT, CMD_PANIC_RESET, CMD_TAKE_BREAK, CMD_TOGGLE_PAUSE,
        CMD_TOGGLE_WARMTH, WM_APP_TRAY,
    };

    const APP_CLASS: windows::core::PCWSTR = w!("DuskpaneControllerWindow");
    const TICK_TIMER_ID: usize = 1;
    const PREVIEW_DURATION_SECS: u64 = 60;

    /// Runtime options parsed from CLI flags.
    #[derive(Debug, Clone, Copy, Default)]
    pub struct RunOptions {
        pub preview_mode: bool,
        pub safe_mode: bool,
    }

    struct AppState {
        config: DuskpaneConfig,
        scheduler: BreakScheduler,
        overlay: DimOverlay,
        warmth_spring: SpringState,
        tray: TrayController,
        _hotkey: Option<PanicHotkey>,
        preview_mode: bool,
        preview_elapsed_secs: u64,
    }

    impl AppState {
        fn sync_outputs(&mut self) {
            let phase = self.scheduler.phase();
            let in_safe_mode = matches!(
                phase,
                BreakPhase::Paused {
                    reason: PauseReason::SafeMode
                }
            );

            if in_safe_mode {
                self.warmth_spring.snap_to(0.0);
                self.overlay.hide();
            } else {
                let target = if self.config.dimming.enabled {
                    self.config.dimming.dim_opacity
                } else {
                    0.0
                };
                self.warmth_spring.set_target(target);
                let current_opacity = self
                    .warmth_spring
                    .step(SpringConfig::warmth_glide(), 1.0 / 60.0);
                self.overlay.apply(
                    self.config.dimming.enabled || current_opacity > 0.005,
                    self.config.dimming.warmth_kelvin,
                    current_opacity.max(0.0),
                );
            }

            let tray_state = match phase {
                BreakPhase::Paused {
                    reason: PauseReason::SafeMode,
                } => TrayIconState::SafeMode,
                BreakPhase::Paused { .. } => TrayIconState::Paused,
                BreakPhase::HeadsUp { .. } | BreakPhase::BreakActive { .. } => {
                    TrayIconState::BreakDue
                }
                _ if self.config.dimming.enabled => TrayIconState::NightWarmth,
                _ => TrayIconState::Active,
            };
            self.tray.set_state(tray_state);
        }

        fn save_config_if_allowed(&self) {
            if self.preview_mode {
                return;
            }
            if let Some(path) = config_file_path() {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Ok(json) = self.config.to_json_pretty() {
                    let _ = std::fs::write(path, json);
                }
            }
        }
    }

    /// Runs the native Win32 message loop until the user exits (or 60s expires in `--try`).
    pub fn run(options: RunOptions) -> Result<(), String> {
        let mut config = if options.preview_mode {
            DuskpaneConfig::default()
        } else {
            load_config().unwrap_or_default()
        };
        config = config.sanitized();

        let hmodule = unsafe { GetModuleHandleW(None) }
            .map_err(|e| format!("GetModuleHandleW failed: {e}"))?;
        let hinstance: HINSTANCE = hmodule.into();

        let wc = WNDCLASSEXW {
            cbSize: u32::try_from(std::mem::size_of::<WNDCLASSEXW>()).unwrap_or(80),
            lpfnWndProc: Some(app_wnd_proc),
            hInstance: hinstance,
            lpszClassName: APP_CLASS,
            ..Default::default()
        };
        unsafe {
            let _ = RegisterClassExW(&wc);
        }

        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                APP_CLASS,
                w!("Duskpane"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinstance),
                None,
            )
        }
        .map_err(|e| format!("CreateWindowExW controller failed: {e}"))?;

        let mut scheduler =
            BreakScheduler::new(config.schedule.clone(), config.smart_pause.clone());
        if options.safe_mode {
            scheduler.panic_reset();
        }

        let overlay = DimOverlay::new()?;
        let initial_tray = if options.safe_mode {
            TrayIconState::SafeMode
        } else if config.dimming.enabled {
            TrayIconState::NightWarmth
        } else {
            TrayIconState::Active
        };
        let tray = TrayController::new(hwnd, initial_tray)?;
        let hotkey = PanicHotkey::register(hwnd).ok();

        let mut state = Box::new(AppState {
            config,
            scheduler,
            overlay,
            warmth_spring: SpringState::new(0.0),
            tray,
            _hotkey: hotkey,
            preview_mode: options.preview_mode,
            preview_elapsed_secs: 0,
        });
        state.sync_outputs();

        let state_ptr = Box::into_raw(state);
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
            let _ = SetTimer(Some(hwnd), TICK_TIMER_ID, 1000, None);
        }

        let mut msg = MSG::default();
        while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        unsafe {
            let _ = KillTimer(Some(hwnd), TICK_TIMER_ID);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(state_ptr));
            let _ = DestroyWindow(hwnd);
        }

        Ok(())
    }

    fn config_file_path() -> Option<PathBuf> {
        std::env::var_os("APPDATA")
            .map(|dir| PathBuf::from(dir).join("Duskpane").join("config.json"))
    }

    fn load_config() -> Option<DuskpaneConfig> {
        let path = config_file_path()?;
        let raw = std::fs::read_to_string(path).ok()?;
        DuskpaneConfig::from_json_str(&raw).ok()
    }

    unsafe extern "system" fn app_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;

        if !state_ptr.is_null() {
            let state = &mut *state_ptr;
            match msg {
                WM_TIMER if wparam.0 == TICK_TIMER_ID => {
                    let activity = sample_activity();
                    let _events = state.scheduler.tick(1, activity);
                    state.sync_outputs();

                    if state.preview_mode {
                        state.preview_elapsed_secs = state.preview_elapsed_secs.saturating_add(1);
                        if state.preview_elapsed_secs >= PREVIEW_DURATION_SECS {
                            PostQuitMessage(0);
                        }
                    }
                    return LRESULT(0);
                }
                WM_HOTKEY if wparam.0 as i32 == PANIC_HOTKEY_ID => {
                    state.scheduler.panic_reset();
                    state.config.dimming.enabled = false;
                    state.sync_outputs();
                    return LRESULT(0);
                }
                WM_APP_TRAY => {
                    if lparam.0 as u32 == WM_RBUTTONUP {
                        let paused = matches!(state.scheduler.phase(), BreakPhase::Paused { .. });
                        state
                            .tray
                            .show_context_menu(paused, state.config.dimming.enabled);
                    }
                    return LRESULT(0);
                }
                WM_COMMAND => {
                    let cmd = wparam.0 & 0xFFFF;
                    match cmd {
                        CMD_TAKE_BREAK => {
                            state.scheduler.trigger_break_now();
                            state.sync_outputs();
                        }
                        CMD_TOGGLE_WARMTH => {
                            state.config.dimming.enabled = !state.config.dimming.enabled;
                            state.save_config_if_allowed();
                            state.sync_outputs();
                        }
                        CMD_TOGGLE_PAUSE => {
                            let paused =
                                matches!(state.scheduler.phase(), BreakPhase::Paused { .. });
                            state.scheduler.set_manual_pause(!paused);
                            state.sync_outputs();
                        }
                        CMD_PANIC_RESET => {
                            state.scheduler.panic_reset();
                            state.config.dimming.enabled = false;
                            state.sync_outputs();
                        }
                        CMD_EXIT => {
                            PostQuitMessage(0);
                        }
                        _ => {}
                    }
                    return LRESULT(0);
                }
                WM_DESTROY => {
                    PostQuitMessage(0);
                    return LRESULT(0);
                }
                _ => {}
            }
        }

        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

pub use imp::{run, RunOptions};
