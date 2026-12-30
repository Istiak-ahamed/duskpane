//! Main Windows application controller and message pump.

#[allow(unsafe_code)]
mod imp {
    use std::path::PathBuf;
    use std::time::Instant;

    use duskpane_compose::{AccessibilityFlags, GlassMaterial, ThemeMode, TrayIconState};
    use duskpane_core::{
        evaluate_circadian_curve, split_dimming_with_anti_pwm, BreakPhase, BreakScheduler,
        DuskpaneConfig, GlassPreset, PauseReason, ProfilePreset, ScheduleConfig, SchedulerEvent,
        ScreenScoreSummary, ThemePreset,
    };
    use duskpane_motion::{SpringConfig, SpringState};
    use windows::core::w;
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, DispatchMessageW, GetMessageW,
        GetSystemMetrics, GetWindowLongPtrW, KillTimer, PostQuitMessage, RegisterClassExW,
        SendMessageW, SetTimer, SetWindowLongPtrW, TranslateMessage, GWLP_USERDATA, ICON_BIG,
        ICON_SMALL, MSG, SM_CXICON, SM_CXSMICON, WINDOW_EX_STYLE, WINDOW_STYLE, WM_COMMAND,
        WM_DESTROY, WM_HOTKEY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WM_SETICON,
        WM_SETTINGCHANGE, WM_TIMER, WNDCLASSEXW,
    };

    use crate::autostart;
    use crate::hotkeys::{PanicHotkey, PANIC_HOTKEY_ID};
    use crate::platform::a11y::query_accessibility_flags;
    use crate::platform::ddc::{local_date_key, local_minutes_since_midnight, DdcController};
    use crate::platform::instance::{CONTROLLER_CLASS_NAME, WM_APP_SHOW_DASHBOARD};
    use crate::platform::overlay::DimOverlay;
    use crate::platform::pause::sample_activity;
    use crate::storage::StatsStore;
    use crate::tray::{
        load_app_icon, TrayController, CMD_CYCLE_GLASS, CMD_EXIT, CMD_OPEN_DASHBOARD,
        CMD_PANIC_RESET, CMD_TAKE_BREAK, CMD_TOGGLE_PAUSE, CMD_TOGGLE_THEME, CMD_TOGGLE_WARMTH,
        WM_APP_TRAY,
    };
    use crate::ui::break_hud::{
        BreakHudController, HudRenderParams, HUD_ACTION_SKIP, HUD_ACTION_SNOOZE,
        HUD_ACTION_START_NOW, WM_APP_HUD_ACTION,
    };
    use crate::ui::dashboard::{
        DashboardModel, DashboardWindow, DASH_CHECK_UPDATES, DASH_CYCLE_GLASS,
        DASH_DISMISS_ONBOARDING, DASH_EXPORT_CONFIG, DASH_IMPORT_CONFIG, DASH_PANIC_RESET,
        DASH_PREVIEW_PILL, DASH_REOPEN_ONBOARDING, DASH_RESET_DEFAULTS, DASH_SET_DIM_PERCENT,
        DASH_SET_KELVIN, DASH_SET_PROFILE, DASH_SET_PWM_FLOOR, DASH_STEP_BREAK_SEC,
        DASH_STEP_HEADS_UP, DASH_STEP_WORK_MIN, DASH_TAKE_BREAK, DASH_TOGGLE_AUTOSTART,
        DASH_TOGGLE_CIRCADIAN, DASH_TOGGLE_DDC, DASH_TOGGLE_PAUSE, DASH_TOGGLE_SMART_DND,
        DASH_TOGGLE_SMART_FS, DASH_TOGGLE_THEME, DASH_TOGGLE_WARMTH, WM_APP_DASHBOARD_ACTION,
    };
    use crate::ui::edge_peek::{
        EdgePeekModel, EdgePeekWindow, PEEK_ACTION_BREAK, PEEK_ACTION_OPEN_DASH,
        PEEK_ACTION_TOGGLE_PAUSE, WM_APP_PEEK_ACTION,
    };
    use crate::updater::{check_latest_release, UpdateCheckResult};

    const TICK_TIMER_ID: usize = 1;
    const ANIM_TIMER_ID: usize = 2;
    const ANIM_INTERVAL_MS: u32 = 16;
    const PREVIEW_DURATION_SECS: u64 = 60;

    /// Runtime options parsed from CLI flags.
    #[derive(Debug, Clone, Copy, Default)]
    pub struct RunOptions {
        pub preview_mode: bool,
        pub safe_mode: bool,
        pub start_minimized: bool,
    }

    struct AppState {
        hwnd: HWND,
        config: DuskpaneConfig,
        a11y: AccessibilityFlags,
        scheduler: BreakScheduler,
        overlay: DimOverlay,
        ddc: DdcController,
        stats_store: Option<StatsStore>,
        stats_summary: ScreenScoreSummary,
        hud: Option<BreakHudController>,
        dashboard: Option<DashboardWindow>,
        edge_peek: Option<EdgePeekWindow>,
        warmth_spring: SpringState,
        tray: TrayController,
        _hotkey: Option<PanicHotkey>,
        preview_mode: bool,
        preview_elapsed_secs: u64,
        anim_timer_active: bool,
        last_anim_instant: Instant,
        status_toast: Option<(String, u8)>,
    }

    impl AppState {
        fn current_theme_mode(&self) -> ThemeMode {
            match self.config.theme {
                ThemePreset::DarkObsidian => ThemeMode::DarkObsidian,
                ThemePreset::LightDaytime => ThemeMode::LightDaytime,
            }
        }

        fn current_glass_material(&self) -> GlassMaterial {
            match self.config.glass {
                GlassPreset::Clear => GlassMaterial::Clear,
                GlassPreset::Default => GlassMaterial::Default,
                GlassPreset::Tinted => GlassMaterial::Tinted,
            }
        }

        fn glass_label(&self) -> &'static str {
            match self.config.glass {
                GlassPreset::Clear => "Clear",
                GlassPreset::Default => "Default",
                GlassPreset::Tinted => "Tinted",
            }
        }

        fn set_toast(&mut self, msg: impl Into<String>) {
            self.status_toast = Some((msg.into(), 4));
        }

        fn dashboard_model(&self) -> DashboardModel {
            DashboardModel {
                config: self.config.clone(),
                phase: self.scheduler.phase(),
                a11y: self.a11y,
                status_toast: self.status_toast.as_ref().map(|(m, _)| m.clone()),
                local_minutes: local_minutes_since_midnight(),
                ddc_monitors: self.ddc.monitor_count(),
                stats: self.stats_summary,
            }
        }

        fn record_scheduler_events(&mut self, events: &[SchedulerEvent]) {
            if self.preview_mode {
                return;
            }
            let Some(store) = &self.stats_store else {
                return;
            };
            let today = local_date_key();
            let mut changed = false;
            for ev in events {
                match ev {
                    SchedulerEvent::BreakCompleted => {
                        store.record_break_completed(
                            &today,
                            self.config.schedule.break_duration_secs,
                        );
                        changed = true;
                    }
                    SchedulerEvent::Snoozed { .. } => {
                        store.record_snooze(&today);
                        changed = true;
                    }
                    SchedulerEvent::BreakSkipped => {
                        store.record_skip(&today);
                        changed = true;
                    }
                    _ => {}
                }
            }
            if changed {
                self.stats_summary = store.load_summary(&today);
            }
        }

        fn show_dashboard(&mut self) {
            if self.dashboard.is_none() {
                self.dashboard = DashboardWindow::new(self.hwnd, self.dashboard_model()).ok();
            }
            if let Some(dash) = &self.dashboard {
                dash.update(self.dashboard_model());
                dash.show();
            }
        }

        fn hud_params(&self) -> HudRenderParams {
            HudRenderParams {
                phase: self.scheduler.phase(),
                total_break_secs: self.config.schedule.break_duration_secs,
                snooze_mins: self.config.schedule.snooze_duration_secs / 60,
                can_snooze: self.scheduler.can_snooze(),
                theme: self.current_theme_mode(),
                material: self.current_glass_material(),
                a11y: self.a11y,
            }
        }

        fn sync_outputs(&mut self, dt_secs: f32) {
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
                self.ddc.restore_original();
                // Release transient DirectComposition HUD GPU resources immediately.
                self.hud = None;
            } else {
                let (effective_enabled, effective_kelvin, effective_dim) =
                    if self.config.circadian.enabled {
                        let sample = evaluate_circadian_curve(
                            local_minutes_since_midnight(),
                            &self.config.circadian,
                        );
                        (
                            sample.night_factor > 0.01,
                            sample.kelvin,
                            sample.dim_opacity,
                        )
                    } else {
                        (
                            self.config.dimming.enabled,
                            self.config.dimming.warmth_kelvin,
                            self.config.dimming.dim_opacity,
                        )
                    };

                let target_sw_opacity = if effective_enabled {
                    if self.config.dimming.ddc_enabled && self.ddc.monitor_count() > 0 {
                        let split = split_dimming_with_anti_pwm(
                            effective_dim,
                            self.config.dimming.anti_pwm_floor_percent,
                        );
                        self.ddc.apply_brightness(
                            split.hardware_backlight_percent,
                            self.config.dimming.anti_pwm_floor_percent,
                        );
                        split.software_dim_opacity
                    } else {
                        self.ddc.restore_original();
                        effective_dim
                    }
                } else {
                    self.ddc.restore_original();
                    0.0
                };

                self.warmth_spring.set_target(target_sw_opacity);
                let current_opacity = if self.a11y.reduced_motion {
                    self.warmth_spring.snap_to(target_sw_opacity);
                    target_sw_opacity
                } else {
                    self.warmth_spring
                        .step(SpringConfig::warmth_glide(), dt_secs)
                };
                self.overlay.apply(
                    effective_enabled || current_opacity > 0.005,
                    effective_kelvin,
                    current_opacity.max(0.0),
                );

                let need_hud = matches!(
                    phase,
                    BreakPhase::HeadsUp { .. } | BreakPhase::BreakActive { .. }
                );
                if need_hud && self.hud.is_none() {
                    self.hud = BreakHudController::new(self.hwnd).ok();
                }
                let params = self.hud_params();
                let mut release_hud = false;
                if let Some(hud) = self.hud.as_mut() {
                    hud.update_and_render(dt_secs, params);
                    if !need_hud && !hud.needs_animation() {
                        release_hud = true;
                    }
                }
                if release_hud {
                    self.hud = None;
                }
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

            if let Some(dash) = &self.dashboard {
                dash.update(self.dashboard_model());
            }

            if let Some(peek) = &self.edge_peek {
                peek.update(EdgePeekModel {
                    phase,
                    warmth_enabled: self.config.dimming.enabled,
                    theme: self.current_theme_mode(),
                    a11y: self.a11y,
                });
            }

            self.sync_animation_timer();
        }

        fn sync_animation_timer(&mut self) {
            let warmth_moving = !self.warmth_spring.is_settled(0.002);
            let hud_active = self
                .hud
                .as_ref()
                .is_some_and(BreakHudController::needs_animation);
            let need_anim = warmth_moving || hud_active;

            if need_anim && !self.anim_timer_active {
                self.last_anim_instant = Instant::now();
                unsafe {
                    let _ = SetTimer(Some(self.hwnd), ANIM_TIMER_ID, ANIM_INTERVAL_MS, None);
                }
                self.anim_timer_active = true;
            } else if !need_anim && self.anim_timer_active {
                unsafe {
                    let _ = KillTimer(Some(self.hwnd), ANIM_TIMER_ID);
                }
                self.anim_timer_active = false;
            }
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

        fn handle_dashboard_action(&mut self, cmd: usize, arg: isize) {
            match cmd {
                DASH_TAKE_BREAK => {
                    self.scheduler.trigger_break_now();
                }
                DASH_PREVIEW_PILL => {
                    self.scheduler.trigger_heads_up_preview();
                    self.set_toast("Heads-up pill preview active");
                }
                DASH_TOGGLE_PAUSE => {
                    let ev = self.scheduler.toggle_pause_resume();
                    self.set_toast(if matches!(ev, SchedulerEvent::Resumed) {
                        "Protection resumed"
                    } else {
                        "Break timer paused"
                    });
                }
                DASH_TOGGLE_WARMTH => {
                    self.config.dimming.enabled = !self.config.dimming.enabled;
                    self.save_config_if_allowed();
                }
                DASH_SET_DIM_PERCENT => {
                    let pct = (arg as f32).clamp(0.0, 78.0);
                    self.config.dimming.dim_opacity = pct / 100.0;
                    self.config.dimming.enabled = true;
                    self.save_config_if_allowed();
                }
                DASH_SET_KELVIN => {
                    self.config.dimming.warmth_kelvin = (arg as u16).clamp(2700, 6500);
                    self.config.dimming.enabled = true;
                    self.save_config_if_allowed();
                }
                DASH_TOGGLE_THEME => {
                    self.config.theme = match self.config.theme {
                        ThemePreset::DarkObsidian => ThemePreset::LightDaytime,
                        ThemePreset::LightDaytime => ThemePreset::DarkObsidian,
                    };
                    self.save_config_if_allowed();
                }
                DASH_CYCLE_GLASS => {
                    self.config.glass = match self.config.glass {
                        GlassPreset::Clear => GlassPreset::Default,
                        GlassPreset::Default => GlassPreset::Tinted,
                        GlassPreset::Tinted => GlassPreset::Clear,
                    };
                    self.save_config_if_allowed();
                }
                DASH_SET_PROFILE => {
                    let preset = match arg {
                        1 => ProfilePreset::Classic202020,
                        2 => ProfilePreset::DeepFocus,
                        _ => ProfilePreset::SmallRoomEyesClosed,
                    };
                    self.config.schedule = ScheduleConfig::for_profile(preset);
                    self.scheduler.update_config(
                        self.config.schedule.clone(),
                        self.config.smart_pause.clone(),
                    );
                    self.save_config_if_allowed();
                    self.set_toast("Schedule profile updated");
                }
                DASH_STEP_WORK_MIN => {
                    let mins = (self.config.schedule.work_interval_secs / 60) as isize + arg;
                    self.config.schedule.work_interval_secs = (mins.clamp(5, 90) as u64) * 60;
                    self.config.schedule.profile = ProfilePreset::Custom;
                    self.scheduler.update_config(
                        self.config.schedule.clone(),
                        self.config.smart_pause.clone(),
                    );
                    self.save_config_if_allowed();
                }
                DASH_STEP_BREAK_SEC => {
                    let secs = self.config.schedule.break_duration_secs as isize + arg;
                    self.config.schedule.break_duration_secs = secs.clamp(10, 120) as u64;
                    self.config.schedule.profile = ProfilePreset::Custom;
                    self.scheduler.update_config(
                        self.config.schedule.clone(),
                        self.config.smart_pause.clone(),
                    );
                    self.save_config_if_allowed();
                }
                DASH_STEP_HEADS_UP => {
                    let secs = self.config.schedule.heads_up_secs as isize + arg;
                    self.config.schedule.heads_up_secs = secs.clamp(5, 30) as u64;
                    self.scheduler.update_config(
                        self.config.schedule.clone(),
                        self.config.smart_pause.clone(),
                    );
                    self.save_config_if_allowed();
                }
                DASH_TOGGLE_SMART_FS => {
                    self.config.smart_pause.pause_on_fullscreen =
                        !self.config.smart_pause.pause_on_fullscreen;
                    self.scheduler.update_config(
                        self.config.schedule.clone(),
                        self.config.smart_pause.clone(),
                    );
                    self.save_config_if_allowed();
                }
                DASH_TOGGLE_SMART_DND => {
                    self.config.smart_pause.pause_on_dnd = !self.config.smart_pause.pause_on_dnd;
                    self.scheduler.update_config(
                        self.config.schedule.clone(),
                        self.config.smart_pause.clone(),
                    );
                    self.save_config_if_allowed();
                }
                DASH_DISMISS_ONBOARDING => {
                    self.config.onboarding_completed = true;
                    self.save_config_if_allowed();
                }
                DASH_REOPEN_ONBOARDING => {
                    self.config.onboarding_completed = false;
                    self.save_config_if_allowed();
                    if let Some(dash) = &self.dashboard {
                        dash.open_welcome_guide();
                    }
                }
                DASH_PANIC_RESET => {
                    self.scheduler.panic_reset();
                    self.config.dimming.enabled = false;
                    self.set_toast("Safe Restore complete");
                }
                DASH_RESET_DEFAULTS => {
                    self.config = DuskpaneConfig::default();
                    self.scheduler.update_config(
                        self.config.schedule.clone(),
                        self.config.smart_pause.clone(),
                    );
                    let _ = autostart::set_enabled(false);
                    self.save_config_if_allowed();
                    self.set_toast("Defaults restored");
                }
                DASH_TOGGLE_AUTOSTART => {
                    let next = !self.config.autostart;
                    match autostart::set_enabled(next) {
                        Ok(()) => {
                            self.config.autostart = next;
                            self.save_config_if_allowed();
                            self.set_toast(if next {
                                "Autostart enabled"
                            } else {
                                "Autostart disabled"
                            });
                        }
                        Err(_) => self.set_toast("Could not update startup key"),
                    }
                }
                DASH_EXPORT_CONFIG => {
                    if let Some(dest) = portable_export_path() {
                        if let Ok(json) = self.config.to_json_pretty() {
                            if std::fs::write(&dest, json).is_ok() {
                                self.set_toast("Exported duskpane-config.json to Desktop");
                            } else {
                                self.set_toast("Export failed");
                            }
                        }
                    }
                }
                DASH_IMPORT_CONFIG => {
                    if let Some(src) = portable_export_path() {
                        if let Ok(raw) = std::fs::read_to_string(&src) {
                            if let Ok(parsed) = DuskpaneConfig::from_json_str(&raw) {
                                self.config = parsed;
                                self.scheduler.update_config(
                                    self.config.schedule.clone(),
                                    self.config.smart_pause.clone(),
                                );
                                self.save_config_if_allowed();
                                self.set_toast("Imported duskpane-config.json");
                            } else {
                                self.set_toast("Invalid JSON config file");
                            }
                        } else {
                            self.set_toast("Place duskpane-config.json on Desktop");
                        }
                    }
                }
                DASH_CHECK_UPDATES => match check_latest_release() {
                    UpdateCheckResult::UpToDate { current } => {
                        self.set_toast(format!("Up to date (v{current})"));
                    }
                    UpdateCheckResult::UpdateAvailable { latest, .. } => {
                        self.set_toast(format!("Update v{latest} available on GitHub"));
                    }
                    UpdateCheckResult::Unavailable(msg) => {
                        self.set_toast(format!("Updates: {msg}"));
                    }
                },
                DASH_TOGGLE_CIRCADIAN => {
                    self.config.circadian.enabled = !self.config.circadian.enabled;
                    self.save_config_if_allowed();
                    self.set_toast(if self.config.circadian.enabled {
                        "24h Circadian curve enabled"
                    } else {
                        "Manual warmth mode"
                    });
                }
                DASH_TOGGLE_DDC => {
                    self.config.dimming.ddc_enabled = !self.config.dimming.ddc_enabled;
                    if !self.config.dimming.ddc_enabled {
                        self.ddc.restore_original();
                    }
                    self.save_config_if_allowed();
                    self.set_toast(if self.config.dimming.ddc_enabled {
                        format!(
                            "DDC/CI Anti-PWM active ({} display)",
                            self.ddc.monitor_count()
                        )
                    } else {
                        "DDC/CI hardware brightness off".to_owned()
                    });
                }
                DASH_SET_PWM_FLOOR => {
                    self.config.dimming.anti_pwm_floor_percent = (arg as u8).clamp(35, 80);
                    self.save_config_if_allowed();
                }
                _ => {}
            }
            self.sync_outputs(1.0 / 60.0);
        }
    }

    /// Runs the native Win32 message loop until the user exits (or 60s expires in `--try`).
    pub fn run(options: RunOptions) -> Result<(), String> {
        let mut config = if options.preview_mode {
            let mut preview = DuskpaneConfig::default();
            preview.schedule.work_interval_secs = 60;
            preview.schedule.heads_up_secs = 8;
            preview.schedule.break_duration_secs = 15;
            preview
        } else {
            load_config().unwrap_or_default()
        };
        config = config.sanitized();
        if !options.preview_mode {
            config.autostart = autostart::is_enabled();
        }

        let hmodule = unsafe { GetModuleHandleW(None) }
            .map_err(|e| format!("GetModuleHandleW failed: {e}"))?;
        let hinstance: HINSTANCE = hmodule.into();

        let app_icon_big = load_app_icon(unsafe { GetSystemMetrics(SM_CXICON) }.max(32)).ok();
        let app_icon_small = load_app_icon(unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16)).ok();

        let wc = WNDCLASSEXW {
            cbSize: u32::try_from(std::mem::size_of::<WNDCLASSEXW>()).unwrap_or(80),
            lpfnWndProc: Some(app_wnd_proc),
            hInstance: hinstance,
            hIcon: app_icon_big.unwrap_or_default(),
            hIconSm: app_icon_small.unwrap_or_default(),
            lpszClassName: CONTROLLER_CLASS_NAME,
            ..Default::default()
        };
        unsafe {
            let _ = RegisterClassExW(&wc);
        }

        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CONTROLLER_CLASS_NAME,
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
        unsafe {
            if let Some(ico) = app_icon_big {
                let _ = SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(ICON_BIG as usize)),
                    Some(LPARAM(ico.0 as isize)),
                );
            }
            if let Some(ico) = app_icon_small {
                let _ = SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(ICON_SMALL as usize)),
                    Some(LPARAM(ico.0 as isize)),
                );
            }
        }

        let mut scheduler =
            BreakScheduler::new(config.schedule.clone(), config.smart_pause.clone());
        if options.safe_mode {
            scheduler.panic_reset();
        } else if options.preview_mode {
            let _ = scheduler.tick(50, duskpane_core::ActivitySnapshot::default());
        }

        let overlay = DimOverlay::new()?;
        let ddc = DdcController::discover();
        let stats_store = if options.preview_mode {
            None
        } else {
            StatsStore::open_default().ok()
        };
        let stats_summary = stats_store
            .as_ref()
            .map(|s| s.load_summary(&local_date_key()))
            .unwrap_or(ScreenScoreSummary {
                today_score: 100,
                ..ScreenScoreSummary::default()
            });
        let a11y = query_accessibility_flags();

        let initial_tray = if options.safe_mode {
            TrayIconState::SafeMode
        } else if config.dimming.enabled {
            TrayIconState::NightWarmth
        } else {
            TrayIconState::Active
        };
        let tray = TrayController::new(hwnd, initial_tray)?;
        let hotkey = PanicHotkey::register(hwnd).ok();
        let edge_peek = EdgePeekWindow::new(
            hwnd,
            EdgePeekModel {
                phase: scheduler.phase(),
                warmth_enabled: config.dimming.enabled,
                theme: match config.theme {
                    ThemePreset::DarkObsidian => ThemeMode::DarkObsidian,
                    ThemePreset::LightDaytime => ThemeMode::LightDaytime,
                },
                a11y,
            },
        )
        .ok();

        let mut state = Box::new(AppState {
            hwnd,
            config,
            a11y,
            scheduler,
            overlay,
            ddc,
            stats_store,
            stats_summary,
            // Lazily allocated only when HeadsUp/BreakActive or Dashboard is shown
            // so idle tray RAM stays well below budget.
            hud: None,
            dashboard: None,
            edge_peek,
            warmth_spring: SpringState::new(0.0),
            tray,
            _hotkey: hotkey,
            preview_mode: options.preview_mode,
            preview_elapsed_secs: 0,
            anim_timer_active: false,
            last_anim_instant: Instant::now(),
            status_toast: None,
        });
        state.sync_outputs(1.0 / 60.0);

        if !options.start_minimized {
            state.show_dashboard();
        }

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
            let _ = KillTimer(Some(hwnd), ANIM_TIMER_ID);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(state_ptr));
            let _ = DestroyWindow(hwnd);
            if let Some(ico) = app_icon_big {
                let _ = DestroyIcon(ico);
            }
            if let Some(ico) = app_icon_small {
                let _ = DestroyIcon(ico);
            }
        }

        Ok(())
    }

    fn config_file_path() -> Option<PathBuf> {
        std::env::var_os("APPDATA")
            .map(|dir| PathBuf::from(dir).join("Duskpane").join("config.json"))
    }

    fn portable_export_path() -> Option<PathBuf> {
        std::env::var_os("USERPROFILE").map(|dir| {
            PathBuf::from(dir)
                .join("Desktop")
                .join("duskpane-config.json")
        })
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
                    if let Some((_, ttl)) = state.status_toast.as_mut() {
                        if *ttl <= 1 {
                            state.status_toast = None;
                        } else {
                            *ttl -= 1;
                        }
                    }

                    let activity = sample_activity();
                    let events = state.scheduler.tick(1, activity);
                    state.record_scheduler_events(&events);
                    state.sync_outputs(1.0 / 60.0);

                    if state.preview_mode {
                        state.preview_elapsed_secs = state.preview_elapsed_secs.saturating_add(1);
                        if state.preview_elapsed_secs >= PREVIEW_DURATION_SECS {
                            PostQuitMessage(0);
                        }
                    }
                    return LRESULT(0);
                }
                WM_TIMER if wparam.0 == ANIM_TIMER_ID => {
                    let now = Instant::now();
                    let dt = now
                        .saturating_duration_since(state.last_anim_instant)
                        .as_secs_f32()
                        .clamp(1.0 / 240.0, 0.05);
                    state.last_anim_instant = now;
                    state.sync_outputs(dt);
                    return LRESULT(0);
                }
                WM_SETTINGCHANGE => {
                    state.a11y = query_accessibility_flags();
                    state.sync_outputs(1.0 / 60.0);
                    return LRESULT(0);
                }
                WM_HOTKEY if wparam.0 as i32 == PANIC_HOTKEY_ID => {
                    state.scheduler.panic_reset();
                    state.config.dimming.enabled = false;
                    state.set_toast("Panic kill-switch restored display");
                    state.sync_outputs(1.0 / 60.0);
                    return LRESULT(0);
                }
                WM_APP_SHOW_DASHBOARD => {
                    state.show_dashboard();
                    return LRESULT(0);
                }
                WM_APP_DASHBOARD_ACTION => {
                    state.handle_dashboard_action(wparam.0, lparam.0);
                    return LRESULT(0);
                }
                WM_APP_PEEK_ACTION => {
                    match wparam.0 {
                        PEEK_ACTION_BREAK => {
                            let _ = state.scheduler.trigger_break_now();
                        }
                        PEEK_ACTION_TOGGLE_PAUSE => {
                            let ev = state.scheduler.toggle_pause_resume();
                            state.set_toast(if matches!(ev, SchedulerEvent::Resumed) {
                                "Protection resumed"
                            } else {
                                "Break timer paused"
                            });
                        }
                        PEEK_ACTION_OPEN_DASH => {
                            state.show_dashboard();
                        }
                        _ => {}
                    }
                    state.sync_outputs(1.0 / 60.0);
                    return LRESULT(0);
                }
                WM_APP_HUD_ACTION => {
                    let mut events = Vec::new();
                    match wparam.0 {
                        HUD_ACTION_SNOOZE => {
                            if let Some(ev) = state.scheduler.snooze() {
                                events.push(ev);
                            }
                        }
                        HUD_ACTION_SKIP => {
                            if let Some(ev) = state.scheduler.skip_break() {
                                events.push(ev);
                            }
                        }
                        HUD_ACTION_START_NOW => {
                            let _ = state.scheduler.trigger_break_now();
                        }
                        _ => {}
                    }
                    state.record_scheduler_events(&events);
                    state.sync_outputs(1.0 / 60.0);
                    return LRESULT(0);
                }
                WM_APP_TRAY => {
                    let event = lparam.0 as u32;
                    if event == WM_LBUTTONUP || event == WM_LBUTTONDBLCLK {
                        state.show_dashboard();
                    } else if event == WM_RBUTTONUP {
                        let paused = matches!(state.scheduler.phase(), BreakPhase::Paused { .. });
                        let is_light = matches!(state.config.theme, ThemePreset::LightDaytime);
                        let glass = state.glass_label();
                        state.tray.show_context_menu(
                            paused,
                            state.config.dimming.enabled,
                            is_light,
                            glass,
                        );
                    }
                    return LRESULT(0);
                }
                WM_COMMAND => {
                    let cmd = wparam.0 & 0xFFFF;
                    match cmd {
                        CMD_OPEN_DASHBOARD => {
                            state.show_dashboard();
                        }
                        CMD_TAKE_BREAK => {
                            state.scheduler.trigger_break_now();
                            state.sync_outputs(1.0 / 60.0);
                        }
                        CMD_TOGGLE_WARMTH => {
                            state.config.dimming.enabled = !state.config.dimming.enabled;
                            state.save_config_if_allowed();
                            state.sync_outputs(1.0 / 60.0);
                        }
                        CMD_TOGGLE_THEME => {
                            state.config.theme = match state.config.theme {
                                ThemePreset::DarkObsidian => ThemePreset::LightDaytime,
                                ThemePreset::LightDaytime => ThemePreset::DarkObsidian,
                            };
                            state.save_config_if_allowed();
                            state.sync_outputs(1.0 / 60.0);
                        }
                        CMD_CYCLE_GLASS => {
                            state.config.glass = match state.config.glass {
                                GlassPreset::Clear => GlassPreset::Default,
                                GlassPreset::Default => GlassPreset::Tinted,
                                GlassPreset::Tinted => GlassPreset::Clear,
                            };
                            state.save_config_if_allowed();
                            state.sync_outputs(1.0 / 60.0);
                        }
                        CMD_TOGGLE_PAUSE => {
                            let ev = state.scheduler.toggle_pause_resume();
                            state.set_toast(if matches!(ev, SchedulerEvent::Resumed) {
                                "Protection resumed"
                            } else {
                                "Break timer paused"
                            });
                            state.sync_outputs(1.0 / 60.0);
                        }
                        CMD_PANIC_RESET => {
                            state.scheduler.panic_reset();
                            state.config.dimming.enabled = false;
                            state.sync_outputs(1.0 / 60.0);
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
