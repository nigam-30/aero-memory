use std::ffi::c_void;
use std::mem::zeroed;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

const MOD_CONTROL: u32 = 0x0002;
const MOD_SHIFT: u32 = 0x0004;
const MOD_NOREPEAT: u32 = 0x4000;
const VK_M: u32 = 0x4D;
const HOTKEY_ID: i32 = 1;

const WM_HOTKEY: u32 = 0x0312;
const WM_TOGGLE_HOTKEY: u32 = 0x8001; // WM_APP + 1

#[repr(C)]
struct Msg {
    hwnd: *mut c_void,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt_x: i32,
    pt_y: i32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterHotKey(hwnd: *mut c_void, id: i32, fs_modifiers: u32, vk: u32) -> i32;
    fn UnregisterHotKey(hwnd: *mut c_void, id: i32) -> i32;
    fn GetMessageW(lp_msg: *mut Msg, hwnd: *mut c_void, w_msg_filter_min: u32, w_msg_filter_max: u32) -> i32;
    fn PostThreadMessageW(id_thread: u32, msg: u32, w_param: usize, l_param: isize) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThreadId() -> u32;
}

pub struct HotkeyController {
    thread_id: Arc<AtomicU32>,
}

impl HotkeyController {
    pub fn start<F>(initial_enabled: bool, on_trigger: F) -> Self
    where
        F: Fn() + Send + Sync + 'static,
    {
        let thread_id = Arc::new(AtomicU32::new(0));
        let tid_clone = Arc::clone(&thread_id);
        let callback = Arc::new(Mutex::new(on_trigger));

        std::thread::spawn(move || unsafe {
            let tid = GetCurrentThreadId();
            tid_clone.store(tid, Ordering::SeqCst);

            let mut registered = false;
            if initial_enabled {
                registered = RegisterHotKey(
                    null_mut(),
                    HOTKEY_ID,
                    MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                    VK_M,
                ) != 0;
            }

            let mut msg: Msg = zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                if msg.message == WM_HOTKEY && msg.w_param == HOTKEY_ID as usize {
                    if let Ok(cb) = callback.lock() {
                        cb();
                    }
                } else if msg.message == WM_TOGGLE_HOTKEY {
                    let should_enable = msg.w_param != 0;
                    if should_enable && !registered {
                        registered = RegisterHotKey(
                            null_mut(),
                            HOTKEY_ID,
                            MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                            VK_M,
                        ) != 0;
                    } else if !should_enable && registered {
                        UnregisterHotKey(null_mut(), HOTKEY_ID);
                        registered = false;
                    }
                }
            }

            if registered {
                UnregisterHotKey(null_mut(), HOTKEY_ID);
            }
        });

        Self { thread_id }
    }

    pub fn set_enabled(&self, enabled: bool) {
        let tid = self.thread_id.load(Ordering::SeqCst);
        if tid != 0 {
            unsafe {
                PostThreadMessageW(tid, WM_TOGGLE_HOTKEY, if enabled { 1 } else { 0 }, 0);
            }
        }
    }
}
