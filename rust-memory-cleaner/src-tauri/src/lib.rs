mod hotkey;
mod memory;
mod settings;

use hotkey::HotkeyController;
use memory::{CleanOptions, CleanResult, MemorySnapshot, ProcessMemInfo};
use settings::{load_settings, save_settings, set_startup_enabled, AppSettings};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_notification::NotificationExt;

struct AppState {
    settings: Mutex<AppSettings>,
    hotkey: HotkeyController,
    is_cleaning: Arc<AtomicBool>,
    last_clean: Arc<Mutex<Instant>>,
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
        let guard = state.settings.lock().unwrap();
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
    let _ = state.is_cleaning.swap(true, Ordering::SeqCst);
    let mut opts = options;
    if opts.excluded_processes.is_empty() {
        if let Ok(guard) = state.settings.lock() {
            opts.excluded_processes = guard.excluded_processes.clone();
        }
    }
    let result = memory::execute_clean(opts);
    if let Ok(mut last) = state.last_clean.lock() {
        *last = Instant::now();
    }
    state.is_cleaning.store(false, Ordering::SeqCst);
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
fn relaunch_as_admin() -> Result<(), String> {
    let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let status = Command::new("powershell")
        .args([
            "-Command",
            &format!("Start-Process -FilePath '{}' -Verb RunAs", current_exe.display()),
        ])
        .spawn();

    match status {
        Ok(_) => {
            std::process::exit(0);
        }
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> AppSettings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_app_settings(mut new_settings: AppSettings, state: State<AppState>) -> Result<AppSettings, String> {
    new_settings.auto_interval_minutes = new_settings.auto_interval_minutes.clamp(5, 720);
    new_settings.auto_threshold_free_percent = new_settings.auto_threshold_free_percent.clamp(5, 50);

    let prev_startup = {
        let guard = state.settings.lock().unwrap();
        guard.run_on_startup
    };

    if new_settings.run_on_startup != prev_startup {
        set_startup_enabled(new_settings.run_on_startup)?;
    }

    state.hotkey.set_enabled(new_settings.hotkey_enabled);
    save_settings(&new_settings)?;

    let mut guard = state.settings.lock().unwrap();
    *guard = new_settings.clone();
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
        .plugin(tauri_plugin_opener::init())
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

            app.manage(AppState {
                settings: Mutex::new(initial_settings),
                hotkey,
                is_cleaning: Arc::new(AtomicBool::new(false)),
                last_clean: Arc::new(Mutex::new(Instant::now())),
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

            // Background Auto-Optimization loop (interval + free RAM threshold)
            let auto_handle = app_handle.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(10));

                let (interval_on, interval_mins, threshold_on, threshold_free_pct, elapsed) = {
                    let state = auto_handle.state::<AppState>();
                    let s = state.settings.lock().unwrap();
                    let elapsed = state
                        .last_clean
                        .lock()
                        .map(|t| t.elapsed())
                        .unwrap_or_default();
                    (
                        s.auto_interval_enabled,
                        s.auto_interval_minutes,
                        s.auto_threshold_enabled,
                        s.auto_threshold_free_percent,
                        elapsed,
                    )
                };

                if interval_on && elapsed >= Duration::from_secs(interval_mins as u64 * 60) {
                    run_background_clean(&auto_handle, "Auto-Interval");
                    continue;
                }

                if threshold_on && elapsed >= Duration::from_secs(60) {
                    let snap = memory::query_memory();
                    let free_pct = 100u32.saturating_sub(snap.used_percent);
                    if free_pct <= threshold_free_pct {
                        run_background_clean(&auto_handle, "Auto-Threshold");
                    }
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
