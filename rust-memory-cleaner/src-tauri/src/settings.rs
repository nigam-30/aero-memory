use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;
use std::ptr::null_mut;

const HKEY_CURRENT_USER: *mut c_void = 0x80000001u32 as usize as *mut c_void;
const KEY_READ: u32 = 0x20019;
const KEY_SET_VALUE: u32 = 0x0002;
const REG_SZ: u32 = 1;
const ERROR_SUCCESS: i32 = 0;
const ERROR_FILE_NOT_FOUND: i32 = 2;

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP_VALUE_NAME: &str = "AeroMemory";

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(
        h_key: *mut c_void,
        lp_sub_key: *const u16,
        ul_options: u32,
        sam_desired: u32,
        phk_result: *mut *mut c_void,
    ) -> i32;
    fn RegQueryValueExW(
        h_key: *mut c_void,
        lp_value_name: *const u16,
        lp_reserved: *mut u32,
        lp_type: *mut u32,
        lp_data: *mut u8,
        lpcb_data: *mut u32,
    ) -> i32;
    fn RegSetValueExW(
        h_key: *mut c_void,
        lp_value_name: *const u16,
        reserved: u32,
        dw_type: u32,
        lp_data: *const u8,
        cb_data: u32,
    ) -> i32;
    fn RegDeleteValueW(h_key: *mut c_void, lp_value_name: *const u16) -> i32;
    fn RegCloseKey(h_key: *mut c_void) -> i32;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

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
            clean_working_set: false,
            clean_modified: false,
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
    let subkey = to_wide(RUN_SUBKEY);
    let val_name = to_wide(APP_VALUE_NAME);
    unsafe {
        let mut hkey: *mut c_void = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != ERROR_SUCCESS {
            return false;
        }
        let mut val_type: u32 = 0;
        let mut size: u32 = 0;
        let status = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            null_mut(),
            &mut val_type,
            null_mut(),
            &mut size,
        );
        RegCloseKey(hkey);
        status == ERROR_SUCCESS
    }
}

pub fn set_startup_enabled(enabled: bool) -> Result<(), String> {
    let subkey = to_wide(RUN_SUBKEY);
    let val_name = to_wide(APP_VALUE_NAME);

    unsafe {
        let mut hkey: *mut c_void = null_mut();
        let open_res = RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut hkey);
        if open_res != ERROR_SUCCESS {
            if !enabled && open_res == ERROR_FILE_NOT_FOUND {
                return Ok(());
            }
            return Err(format!("RegOpenKeyExW failed with error {}", open_res));
        }

        let res = if enabled {
            let exe = std::env::current_exe().map_err(|e| {
                RegCloseKey(hkey);
                e.to_string()
            })?;
            let quoted = format!("\"{}\"", exe.display());
            let wide_val = to_wide(&quoted);
            let byte_len = (wide_val.len() * std::mem::size_of::<u16>()) as u32;
            RegSetValueExW(
                hkey,
                val_name.as_ptr(),
                0,
                REG_SZ,
                wide_val.as_ptr() as *const u8,
                byte_len,
            )
        } else {
            let del_res = RegDeleteValueW(hkey, val_name.as_ptr());
            if del_res == ERROR_FILE_NOT_FOUND {
                ERROR_SUCCESS
            } else {
                del_res
            }
        };

        RegCloseKey(hkey);
        if res == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!("Registry update failed with error {}", res))
        }
    }
}
