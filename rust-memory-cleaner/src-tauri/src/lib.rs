mod hotkey;
mod memory;
mod settings;

use hotkey::HotkeyController;
use memory::{CleanOptions, CleanResult, MemorySnapshot, ProcessMemInfo};
use settings::{load_settings, save_settings, set_startup_enabled, AppSettings};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_notification::NotificationExt;

#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        hwnd: *mut c_void,
        lp_operation: *const u16,
        lp_file: *const u16,
        lp_parameters: *const u16,
        lp_directory: *const u16,
        n_show_cmd: i32,
    ) -> isize;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct AppState {
    settings: Mutex<AppSettings>,
    hotkey: HotkeyController,
    is_cleaning: Arc<AtomicBool>,
    last_clean: Arc<Mutex<Instant>>,
    autopilot_wake: Arc<(Mutex<()>, Condvar)>,
}

fn lock_settings(state: &AppState) -> std::sync::MutexGuard<'_, AppSettings> {
    state.settings.lock().unwrap_or_else(|e| e.into_inner())
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn build_clean_options(settings: &AppSettings) -> CleanOptions {
    CleanOptions {
        clean_standby: settings.clean_standby,
        clean_working_set: settings.clean_working_set,
        clean_modified: settings.clean_modified,
        clean_file_cache: settings.clean_file_cache,
        excluded_processes: settings.excluded_processes.clone(),
    }
}

fn format_freed_mb(mb: i64) -> String {
    if mb >= 1024 {
        format!("{:.1} GB", mb as f64 / 1024.0)
    } else {
        format!("{} MB", mb)
    }
}

fn push_clean_notification(app: &AppHandle, result: &CleanResult, source: Option<&str>) {
    let title = match source {
        Some(src) => format!("AeroMemory ({})", src),
        None => "AeroMemory — Optimization Complete".to_string(),
    };

    let body = if result.freed_mb > 0 {
        format!(
            "Reclaimed {} of RAM in {} ms • {} free ({}% used)",
            format_freed_mb(result.freed_mb),
            result.duration_ms,
            format_freed_mb(result.after.avail_phys_mb as i64),
            result.after.used_percent
        )
    } else {
        format!(
            "Target memory lists flushed in {} ms • {} free ({}% used)",
            result.duration_ms,
            format_freed_mb(result.after.avail_phys_mb as i64),
            result.after.used_percent
        )
    };

    let _ = app.notification().builder().title(title).body(body).show();
}

fn run_background_clean(app: &AppHandle, source: &str) {
    let state = app.state::<AppState>();
    if state
        .is_cleaning
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    let opts = {
        let guard = lock_settings(&state);
        build_clean_options(&guard)
    };

    let mut result = memory::execute_clean(opts);
    if result.freed_mb > 0 {
        result.message = format!("[{}] Reclaimed {} MB in {} ms", source, result.freed_mb, result.duration_ms);
    } else {
        result.message = format!("[{}] Memory optimized in {} ms", source, result.duration_ms);
    }

    if let Ok(mut last) = state.last_clean.lock() {
        *last = Instant::now();
    }
    state.is_cleaning.store(false, Ordering::SeqCst);

    if let Some(tray) = app.tray_by_id("main-tray") {
        let tip = format!(
            "AeroMemory — {}% RAM in use ({} MB free)",
            result.after.used_percent, result.after.avail_phys_mb
        );
        let _ = tray.set_tooltip(Some(&tip));
    }

    let _ = app.emit("memory-cleaned", &result);
    push_clean_notification(app, &result, Some(source));
}

#[tauri::command]
fn get_memory_status() -> MemorySnapshot {
    memory::query_memory()
}

#[tauri::command]
fn clean_memory(app: AppHandle, options: CleanOptions, state: State<AppState>) -> CleanResult {
    if state
        .is_cleaning
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return CleanResult {
            freed_mb: 0,
            duration_ms: 0,
            before: memory::query_memory(),
            after: memory::query_memory(),
            success: false,
            message: "Optimization already in progress".to_string(),
        };
    }

    let mut opts = options;
    if opts.excluded_processes.is_empty() {
        let guard = lock_settings(&state);
        opts.excluded_processes = guard.excluded_processes.clone();
    }
    let result = memory::execute_clean(opts);
    if let Ok(mut last) = state.last_clean.lock() {
        *last = Instant::now();
    }
    state.is_cleaning.store(false, Ordering::SeqCst);
    state.autopilot_wake.1.notify_all();

    if let Some(tray) = app.tray_by_id("main-tray") {
        let tip = format!(
            "AeroMemory — {}% RAM in use ({} MB free)",
            result.after.used_percent, result.after.avail_phys_mb
        );
        let _ = tray.set_tooltip(Some(&tip));
    }

    push_clean_notification(&app, &result, None);
    result
}

#[tauri::command]
fn get_top_processes(limit: Option<usize>) -> Vec<ProcessMemInfo> {
    memory::get_top_processes(limit.unwrap_or(8))
}

#[tauri::command]
fn check_admin() -> bool {
    memory::check_is_admin()
}

#[tauri::command]
fn relaunch_as_admin(app: AppHandle) -> Result<(), String> {
    let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_str = current_exe.to_str().ok_or_else(|| "Invalid executable path".to_string())?;
    let verb = to_wide("runas");
    let file = to_wide(exe_str);
    const SW_SHOWNORMAL: i32 = 1;

    let res = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };

    if res > 32 {
        let _ = app.remove_tray_by_id("main-tray");
        app.exit(0);
        Ok(())
    } else {
        Err(format!("Elevation failed or cancelled (ShellExecuteW code {})", res))
    }
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> AppSettings {
    lock_settings(&state).clone()
}

#[tauri::command]
fn save_app_settings(mut new_settings: AppSettings, state: State<AppState>) -> Result<AppSettings, String> {
    new_settings.auto_interval_minutes = new_settings.auto_interval_minutes.clamp(5, 720);
    new_settings.auto_threshold_free_percent = new_settings.auto_threshold_free_percent.clamp(5, 50);
    new_settings.excluded_processes = new_settings
        .excluded_processes
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .take(200)
        .collect();

    let prev_startup = {
        let guard = lock_settings(&state);
        guard.run_on_startup
    };

    if new_settings.run_on_startup != prev_startup {
        set_startup_enabled(new_settings.run_on_startup)?;
    }

    state.hotkey.set_enabled(new_settings.hotkey_enabled);
    save_settings(&new_settings)?;

    {
        let mut guard = lock_settings(&state);
        *guard = new_settings.clone();
    }
    state.autopilot_wake.1.notify_all();
    Ok(new_settings)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_settings = load_settings();
    let initial_hotkey = initial_settings.hotkey_enabled;

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_notification::init())
        .setup(move |app| {
            let app_handle = app.handle().clone();
            let hotkey_handle = app_handle.clone();

            let hotkey = HotkeyController::start(initial_hotkey, move || {
                let handle = hotkey_handle.clone();
                std::thread::spawn(move || {
                    run_background_clean(&handle, "Hotkey");
                });
            });

            let autopilot_wake = Arc::new((Mutex::new(()), Condvar::new()));

            app.manage(AppState {
                settings: Mutex::new(initial_settings),
                hotkey,
                is_cleaning: Arc::new(AtomicBool::new(false)),
                last_clean: Arc::new(Mutex::new(Instant::now())),
                autopilot_wake: Arc::clone(&autopilot_wake),
            });

            // Build System Tray Menu
            let optimize_item = MenuItem::with_id(app, "optimize_now", "Optimize Now", true, None::<&str>)?;
            let open_item = MenuItem::with_id(app, "open_app", "Open AeroMemory", true, None::<&str>)?;
            let exit_item = MenuItem::with_id(app, "exit_app", "Exit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&optimize_item, &open_item, &exit_item])?;

            let mut tray_builder = TrayIconBuilder::with_id("main-tray")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .tooltip("AeroMemory — Rust Memory Optimizer");

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }

            tray_builder
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "optimize_now" => {
                        let handle = app.clone();
                        std::thread::spawn(move || {
                            run_background_clean(&handle, "Tray");
                        });
                    }
                    "open_app" => {
                        show_main_window(app);
                    }
                    "exit_app" => {
                        let _ = app.remove_tray_by_id("main-tray");
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        match button {
                            MouseButton::Left => {
                                show_main_window(tray.app_handle());
                            }
                            MouseButton::Middle => {
                                let handle = tray.app_handle().clone();
                                std::thread::spawn(move || {
                                    run_background_clean(&handle, "Tray Quick-Clean");
                                });
                            }
                            _ => {}
                        }
                    }
                })
                .build(app)?;

            // Background Auto-Optimization loop (Condvar-parked when disabled; zero idle wakeups)
            let auto_handle = app_handle.clone();
            let wake_pair = Arc::clone(&autopilot_wake);
            std::thread::spawn(move || {
                let (lock, cvar) = &*wake_pair;
                loop {
                    let (interval_on, interval_mins, threshold_on, threshold_free_pct, elapsed) = {
                        let state = auto_handle.state::<AppState>();
                        let s = lock_settings(&state);
                        let elapsed = state
                            .last_clean
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .elapsed();
                        (
                            s.auto_interval_enabled,
                            s.auto_interval_minutes,
                            s.auto_threshold_enabled,
                            s.auto_threshold_free_percent,
                            elapsed,
                        )
                    };

                    if !interval_on && !threshold_on {
                        let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                        drop(cvar.wait(guard));
                        continue;
                    }

                    let interval_dur = Duration::from_secs(interval_mins as u64 * 60);
                    if interval_on && elapsed >= interval_dur {
                        run_background_clean(&auto_handle, "Auto-Interval");
                        continue;
                    }

                    if threshold_on && elapsed >= Duration::from_secs(60) {
                        let snap = memory::query_memory();
                        let free_pct = 100u32.saturating_sub(snap.used_percent);
                        if free_pct <= threshold_free_pct {
                            run_background_clean(&auto_handle, "Auto-Threshold");
                            continue;
                        }
                    }

                    let sleep_for = if threshold_on {
                        Duration::from_secs(10)
                    } else {
                        interval_dur.saturating_sub(elapsed).min(Duration::from_secs(60)).max(Duration::from_secs(1))
                    };
                    let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                    drop(cvar.wait_timeout(guard, sleep_for));
                }
            });

            // Trim initial startup working set once WebView2 settles
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_secs(4));
                memory::trim_self_tree();
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let minimize_to_tray = state
                    .settings
                    .lock()
                    .map(|s| s.minimize_to_tray)
                    .unwrap_or(true);
                if minimize_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                    std::thread::spawn(|| {
                        std::thread::sleep(Duration::from_millis(250));
                        memory::trim_self_tree();
                    });
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_memory_status,
            clean_memory,
            get_top_processes,
            check_admin,
            relaunch_as_admin,
            get_settings,
            save_app_settings
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
