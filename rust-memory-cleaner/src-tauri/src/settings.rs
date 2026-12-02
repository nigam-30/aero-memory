use serde::{Deserialize, Serialize};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const APP_VALUE_NAME: &str = "AeroMemory";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct AppSettings {
    pub minimize_to_tray: bool,
    pub run_on_startup: bool,
    pub auto_interval_enabled: bool,
    pub auto_interval_minutes: u32,
    pub auto_threshold_enabled: bool,
    pub auto_threshold_free_percent: u32,
    pub excluded_processes: Vec<String>,
    pub hotkey_enabled: bool,
    pub clean_standby: bool,
    pub clean_working_set: bool,
    pub clean_modified: bool,
    pub clean_file_cache: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            minimize_to_tray: true,
            run_on_startup: false,
            auto_interval_enabled: false,
            auto_interval_minutes: 60,
            auto_threshold_enabled: false,
            auto_threshold_free_percent: 15,
            excluded_processes: Vec::new(),
            hotkey_enabled: true,
            clean_standby: true,
            clean_working_set: true,
            clean_modified: true,
            clean_file_cache: true,
        }
    }
}

fn settings_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("AeroMemory").join("settings.json")
}

pub fn load_settings() -> AppSettings {
    let path = settings_path();
    let mut settings: AppSettings = fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();

    // Clamp numeric bounds
    settings.auto_interval_minutes = settings.auto_interval_minutes.clamp(5, 720);
    settings.auto_threshold_free_percent = settings.auto_threshold_free_percent.clamp(5, 50);

    // Sync actual Windows registry startup state
    settings.run_on_startup = is_startup_enabled();
    settings
}

pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

pub fn is_startup_enabled() -> bool {
    Command::new("reg")
        .args(["query", RUN_KEY, "/v", APP_VALUE_NAME])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn set_startup_enabled(enabled: bool) -> Result<(), String> {
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let quoted = format!("\"{}\"", exe.display());
        let output = Command::new("reg")
            .args([
                "add",
                RUN_KEY,
                "/v",
                APP_VALUE_NAME,
                "/t",
                "REG_SZ",
                "/d",
                &quoted,
                "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;

        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).to_string());
        }
    } else {
        let output = Command::new("reg")
            .args(["delete", RUN_KEY, "/v", APP_VALUE_NAME, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;

        // Ignore "not found" when disabling
        if !output.status.success() && is_startup_enabled() {
            return Err(String::from_utf8_lossy(&output.stderr).to_string());
        }
    }
    Ok(())
}
