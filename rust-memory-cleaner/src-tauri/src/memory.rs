use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::null_mut;
use std::sync::OnceLock;
use std::time::Instant;

// NT API Constants
const SYSTEM_MEMORY_LIST_INFORMATION: i32 = 80;
const SYSTEM_FILE_CACHE_INFORMATION: i32 = 21;
const MEMORY_EMPTY_WORKING_SETS: i32 = 2;
const MEMORY_FLUSH_MODIFIED_LIST: i32 = 3;
const MEMORY_PURGE_STANDBY_LIST: i32 = 4;

const TOKEN_ADJUST_PRIVILEGES: u32 = 0x0020;
const TOKEN_QUERY: u32 = 0x0008;
const SE_PRIVILEGE_ENABLED: u32 = 0x00000002;

#[repr(C)]
struct Luid {
    low_part: u32,
    high_part: i32,
}

#[repr(C)]
struct LuidAndAttributes {
    luid: Luid,
    attributes: u32,
}

#[repr(C)]
struct TokenPrivileges {
    privilege_count: u32,
    privileges: [LuidAndAttributes; 1],
}

#[repr(C)]
#[derive(Debug)]
pub struct MemoryStatusEx {
    pub dw_length: u32,
    pub dw_memory_load: u32,
    pub ull_total_phys: u64,
    pub ull_avail_phys: u64,
    pub ull_total_page_file: u64,
    pub ull_avail_page_file: u64,
    pub ull_total_virtual: u64,
    pub ull_avail_virtual: u64,
    pub ull_avail_extended_virtual: u64,
}

#[repr(C)]
struct SystemFileCacheInformation64 {
    current_size: i64,
    peak_size: i64,
    page_fault_count: i64,
    minimum_working_set: i64,
    maximum_working_set: i64,
    current_size_including_transition: i64,
    peak_size_including_transition: i64,
    transition_repurpose_count: i64,
    flags: i64,
}

#[repr(C)]
struct ProcessEntry32W {
    dw_size: u32,
    cnt_usage: u32,
    th32_process_id: u32,
    th32_default_heap_id: usize,
    th32_module_id: u32,
    cnt_threads: u32,
    th32_parent_process_id: u32,
    pc_pri_class_base: i32,
    dw_flags: u32,
    sz_exe_file: [u16; 260],
}

#[repr(C)]
struct ProcessMemoryCounters {
    cb: u32,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
    fn GetCurrentProcessId() -> u32;
    fn GetLastError() -> u32;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
    fn SetSystemFileCacheSize(min_size: usize, max_size: usize, flags: u32) -> i32;
    fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> *mut c_void;
    fn Process32FirstW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
    fn Process32NextW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
    fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32) -> *mut c_void;
    fn K32GetProcessMemoryInfo(h_process: *mut c_void, ppmc: *mut ProcessMemoryCounters, cb: u32) -> i32;
}

#[link(name = "psapi")]
unsafe extern "system" {
    fn EmptyWorkingSet(h_process: *mut c_void) -> i32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn OpenProcessToken(process_handle: *mut c_void, desired_access: u32, token_handle: *mut *mut c_void) -> i32;
    fn LookupPrivilegeValueW(lp_system_name: *const u16, lp_name: *const u16, lp_luid: *mut Luid) -> i32;
    fn AdjustTokenPrivileges(
        token_handle: *mut c_void,
        disable_all_privileges: i32,
        new_state: *const TokenPrivileges,
        buffer_length: u32,
        previous_state: *mut c_void,
        return_length: *mut u32,
    ) -> i32;
    fn CheckTokenMembership(token_handle: *mut c_void, sid_to_check: *mut c_void, is_member: *mut i32) -> i32;
    fn AllocateAndInitializeSid(
        p_identifier_authority: *const u8,
        n_sub_authority_count: u8,
        n_sub_authority0: u32,
        n_sub_authority1: u32,
        n_sub_authority2: u32,
        n_sub_authority3: u32,
        n_sub_authority4: u32,
        n_sub_authority5: u32,
        n_sub_authority6: u32,
        n_sub_authority7: u32,
        p_sid: *mut *mut c_void,
    ) -> i32;
    fn FreeSid(p_sid: *mut c_void) -> *mut c_void;
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtSetSystemInformation(
        system_information_class: i32,
        system_information: *const c_void,
        system_information_length: u32,
    ) -> i32;
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct MemorySnapshot {
    pub total_phys_mb: u64,
    pub avail_phys_mb: u64,
    pub used_phys_mb: u64,
    pub used_percent: u32,
    pub total_page_mb: u64,
    pub avail_page_mb: u64,
    pub used_page_mb: u64,
    pub is_admin: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct CleanOptions {
    pub clean_standby: bool,
    pub clean_working_set: bool,
    pub clean_modified: bool,
    pub clean_file_cache: bool,
    pub excluded_processes: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct CleanResult {
    pub freed_mb: i64,
    pub duration_ms: u64,
    pub before: MemorySnapshot,
    pub after: MemorySnapshot,
    pub success: bool,
    pub message: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct ProcessMemInfo {
    pub pid: u32,
    pub name: String,
    pub memory_mb: u64,
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn check_is_admin() -> bool {
    static IS_ADMIN: OnceLock<bool> = OnceLock::new();
    *IS_ADMIN.get_or_init(|| unsafe {
        let nt_authority: [u8; 6] = [0, 0, 0, 0, 0, 5];
        let mut admin_group: *mut c_void = null_mut();
        let security_builtin_domain_rid = 0x00000020;
        let domain_alias_rid_admins = 0x00000220;

        if AllocateAndInitializeSid(
            nt_authority.as_ptr(),
            2,
            security_builtin_domain_rid,
            domain_alias_rid_admins,
            0, 0, 0, 0, 0, 0,
            &mut admin_group,
        ) != 0 {
            let mut is_member: i32 = 0;
            let check = CheckTokenMembership(null_mut(), admin_group, &mut is_member);
            FreeSid(admin_group);
            return check != 0 && is_member != 0;
        }
        false
    })
}

pub fn enable_privilege(privilege_name: &str) -> bool {
    unsafe {
        let mut token: *mut c_void = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token) == 0 {
            return false;
        }

        let wide_name = to_wide(privilege_name);
        let mut luid = Luid { low_part: 0, high_part: 0 };
        if LookupPrivilegeValueW(null_mut(), wide_name.as_ptr(), &mut luid) == 0 {
            CloseHandle(token);
            return false;
        }

        let tp = TokenPrivileges {
            privilege_count: 1,
            privileges: [LuidAndAttributes {
                luid,
                attributes: SE_PRIVILEGE_ENABLED,
            }],
        };

        let result = AdjustTokenPrivileges(token, 0, &tp, size_of::<TokenPrivileges>() as u32, null_mut(), null_mut());
        let err = GetLastError();
        CloseHandle(token);
        result != 0 && err == 0
    }
}

pub fn query_memory() -> MemorySnapshot {
    unsafe {
        let mut mem: MemoryStatusEx = zeroed();
        mem.dw_length = size_of::<MemoryStatusEx>() as u32;

        if GlobalMemoryStatusEx(&mut mem) == 0 {
            return MemorySnapshot {
                total_phys_mb: 0,
                avail_phys_mb: 0,
                used_phys_mb: 0,
                used_percent: 0,
                total_page_mb: 0,
                avail_page_mb: 0,
                used_page_mb: 0,
                is_admin: check_is_admin(),
            };
        }

        let total_mb = mem.ull_total_phys / (1024 * 1024);
        let avail_mb = mem.ull_avail_phys / (1024 * 1024);
        let used_mb = total_mb.saturating_sub(avail_mb);

        let total_page_mb = mem.ull_total_page_file / (1024 * 1024);
        let avail_page_mb = mem.ull_avail_page_file / (1024 * 1024);
        let used_page_mb = total_page_mb.saturating_sub(avail_page_mb);

        MemorySnapshot {
            total_phys_mb: total_mb,
            avail_phys_mb: avail_mb,
            used_phys_mb: used_mb,
            used_percent: mem.dw_memory_load,
            total_page_mb,
            avail_page_mb,
            used_page_mb,
            is_admin: check_is_admin(),
        }
    }
}

fn empty_working_sets_with_exclusions(excluded: &[String]) -> u32 {
    const TH32CS_SNAPPROCESS: u32 = 0x00000002;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const PROCESS_SET_QUOTA: u32 = 0x0100;

    let normalized: Vec<(String, String)> = excluded
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .map(|s| {
            let stem = s.strip_suffix(".exe").unwrap_or(&s).to_string();
            (s, stem)
        })
        .collect();

    let mut trimmed_count: u32 = 0;

    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot.is_null() || snapshot as isize == -1 {
            return 0;
        }

        let mut entry: ProcessEntry32W = zeroed();
        entry.dw_size = size_of::<ProcessEntry32W>() as u32;

        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                let pid = entry.th32_process_id;
                if pid > 4 {
                    let len = entry.sz_exe_file.iter().position(|&c| c == 0).unwrap_or(260);
                    let proc_name = String::from_utf16_lossy(&entry.sz_exe_file[..len]).to_ascii_lowercase();
                    let proc_stem = proc_name.strip_suffix(".exe").unwrap_or(&proc_name);

                    let is_excluded = normalized
                        .iter()
                        .any(|(ex, ex_stem)| proc_name == *ex || proc_stem == ex_stem);

                    if !is_excluded {
                        let h_proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, 0, pid);
                        if !h_proc.is_null() {
                            if EmptyWorkingSet(h_proc) != 0 {
                                trimmed_count += 1;
                            }
                            CloseHandle(h_proc);
                        }
                    }
                }

                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }

        CloseHandle(snapshot);
    }

    trimmed_count
}

pub fn execute_clean(opts: CleanOptions) -> CleanResult {
    let start = Instant::now();
    let before = query_memory();

    // Enable necessary privileges (best-effort; non-admin still trims own/user processes)
    let _ = enable_privilege("SeProfileSingleProcessPrivilege");
    let _ = enable_privilege("SeIncreaseQuotaPrivilege");

    let mut attempted = 0u32;
    let mut succeeded = 0u32;

    unsafe {
        // 1. Purge Standby List
        if opts.clean_standby {
            attempted += 1;
            let cmd = MEMORY_PURGE_STANDBY_LIST;
            let status = NtSetSystemInformation(
                SYSTEM_MEMORY_LIST_INFORMATION,
                &cmd as *const _ as _,
                size_of::<i32>() as u32,
            );
            if status >= 0 {
                succeeded += 1;
            }
        }

        // 2. Empty Working Sets (respecting process exclusions when present)
        if opts.clean_working_set {
            attempted += 1;
            if opts.excluded_processes.is_empty() {
                let cmd = MEMORY_EMPTY_WORKING_SETS;
                let status = NtSetSystemInformation(
                    SYSTEM_MEMORY_LIST_INFORMATION,
                    &cmd as *const _ as _,
                    size_of::<i32>() as u32,
                );
                if status >= 0 {
                    succeeded += 1;
                }
            } else if empty_working_sets_with_exclusions(&opts.excluded_processes) > 0 {
                succeeded += 1;
            }
        }

        // 3. Flush Modified Page List
        if opts.clean_modified {
            attempted += 1;
            let cmd = MEMORY_FLUSH_MODIFIED_LIST;
            let status = NtSetSystemInformation(
                SYSTEM_MEMORY_LIST_INFORMATION,
                &cmd as *const _ as _,
                size_of::<i32>() as u32,
            );
            if status >= 0 {
                succeeded += 1;
            }
        }

        // 4. Flush System File Cache
        if opts.clean_file_cache {
            attempted += 1;
            let cache_info = SystemFileCacheInformation64 {
                current_size: -1,
                peak_size: -1,
                page_fault_count: -1,
                minimum_working_set: -1,
                maximum_working_set: -1,
                current_size_including_transition: -1,
                peak_size_including_transition: -1,
                transition_repurpose_count: -1,
                flags: 0,
            };

            let status = NtSetSystemInformation(
                SYSTEM_FILE_CACHE_INFORMATION,
                &cache_info as *const _ as _,
                size_of::<SystemFileCacheInformation64>() as u32,
            );

            // Flush via SetSystemFileCacheSize
            let cache_res = SetSystemFileCacheSize(usize::MAX, usize::MAX, 0);
            if status >= 0 || cache_res != 0 {
                succeeded += 1;
            }
        }

        // Self-trim own memory footprint + WebView2 child processes
        trim_self_tree();
    }

    let after = query_memory();
    let duration = start.elapsed().as_millis() as u64;
    let freed_mb = (after.avail_phys_mb as i64) - (before.avail_phys_mb as i64);
    let success = attempted == 0 || succeeded > 0;

    let message = if !success {
        "Administrator privileges required for selected kernel memory lists".to_string()
    } else if freed_mb > 0 {
        format!("Reclaimed {} MB of physical RAM in {} ms", freed_mb, duration)
    } else {
        format!("System memory optimized in {} ms", duration)
    };

    CleanResult {
        freed_mb,
        duration_ms: duration,
        before,
        after,
        success,
        message,
    }
}

pub fn trim_self_tree() {
    const TH32CS_SNAPPROCESS: u32 = 0x00000002;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const PROCESS_SET_QUOTA: u32 = 0x0100;

    unsafe {
        EmptyWorkingSet(GetCurrentProcess());

        let my_pid = GetCurrentProcessId();
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot.is_null() || snapshot as isize == -1 {
            return;
        }

        let mut pairs: Vec<(u32, u32)> = Vec::new();
        let mut entry: ProcessEntry32W = zeroed();
        entry.dw_size = size_of::<ProcessEntry32W>() as u32;

        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                pairs.push((entry.th32_process_id, entry.th32_parent_process_id));
                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);

        // BFS to find all descendant WebView2 processes
        let mut tracked = vec![my_pid];
        let mut seen = HashSet::new();
        seen.insert(my_pid);
        let mut i = 0;
        while i < tracked.len() {
            let parent = tracked[i];
            for &(pid, ppid) in &pairs {
                if ppid == parent && seen.insert(pid) {
                    tracked.push(pid);
                }
            }
            i += 1;
        }

        for &pid in tracked.iter().skip(1) {
            let h_proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, 0, pid);
            if !h_proc.is_null() {
                EmptyWorkingSet(h_proc);
                CloseHandle(h_proc);
            }
        }
    }
}

pub fn get_top_processes(limit: usize) -> Vec<ProcessMemInfo> {
    const TH32CS_SNAPPROCESS: u32 = 0x00000002;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

    let mut list = Vec::new();

    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == null_mut() || snapshot as isize == -1 {
            return list;
        }

        let mut entry: ProcessEntry32W = zeroed();
        entry.dw_size = size_of::<ProcessEntry32W>() as u32;

        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                let pid = entry.th32_process_id;
                if pid > 4 { // Skip System / Idle
                    let h_proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                    if h_proc != null_mut() {
                        let mut pmc: ProcessMemoryCounters = zeroed();
                        pmc.cb = size_of::<ProcessMemoryCounters>() as u32;

                        if K32GetProcessMemoryInfo(h_proc, &mut pmc, pmc.cb) != 0 {
                            let mem_mb = (pmc.working_set_size as u64) / (1024 * 1024);
                            if mem_mb > 15 {
                                let name = String::from_utf16_lossy(
                                    &entry.sz_exe_file[..entry.sz_exe_file.iter().position(|&c| c == 0).unwrap_or(260)]
                                );
                                list.push(ProcessMemInfo {
                                    pid,
                                    name,
                                    memory_mb: mem_mb,
                                });
                            }
                        }
                        CloseHandle(h_proc);
                    }
                }

                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }

        CloseHandle(snapshot);
    }

    let cap = limit.clamp(1, 100);
    if list.len() > cap {
        list.select_nth_unstable_by(cap, |a, b| b.memory_mb.cmp(&a.memory_mb));
        list.truncate(cap);
    }
    list.sort_by(|a, b| b.memory_mb.cmp(&a.memory_mb));
    list
}
