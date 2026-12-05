# AeroMemory v1.0.1 — System Architecture

![AeroMemory Architecture](./docs/assets/images/aeromemory-architecture.svg)

AeroMemory uses **two completely independent platform codebases** that share a unified visual design system and icon set (`AeroChip` Concept 1) while respecting each OS’s native security and memory-management model.

---

## 1. Windows Desktop Architecture (`rust-memory-cleaner/`)

```mermaid
flowchart TB
    UI["PowerToys Dock UI<br/>(src/index.html, styles.css, main.js)"]
    IPC["Tauri v2 IPC + Event Bus<br/>(memory-cleaned)"]
    Core["Rust Core (lib.rs)<br/>Single-Instance • Tray • Auto-Pilot Thread"]
    Mem["NT Kernel Engine (memory.rs)<br/>NtSetSystemInformation • EmptyWorkingSet"]
    Sys["System Integrations<br/>settings.rs (JSON + Win32 Registry) • hotkey.rs (Win32)"]
    Notif["Windows Toast Notifications<br/>(tauri-plugin-notification)"]

    UI <--> IPC
    IPC <--> Core
    Core --> Mem
    Core --> Sys
    Core --> Notif
```

### Component Breakdown
1. **Frontend (`src/`):**
   - **PowerToys Dock Layout (`860×540`):** Top Command Bar (mini radial gauge, admin pill, hotkey chip, `Optimize Now`) + 4 segmented tabs (*Targets & Stats*, *Auto-Pilot*, *Processes*, *Tray & Startup*).
   - **Visibility-Aware Polling:** `document.visibilitychange` stops the `1.6s` RAM gauge and `6s` process-list timers whenever the window is hidden in the system tray.
2. **Rust Orchestrator (`src-tauri/src/lib.rs`):**
   - **Single-Instance Guard:** `tauri-plugin-single-instance` focuses the existing window on relaunch and prevents duplicate tray icons.
   - **System Tray:** `TrayIconBuilder` with *Optimize Now*, *Open AeroMemory*, *Exit* (`remove_tray_by_id` on exit), left-click restore, and middle-click silent quick-clean.
   - **Auto-Pilot Background Thread:** Uses a `Condvar` (zero wakeups when disabled) and polls every `10s` only when threshold mode is active (never throttled by WebView2) for interval (`5–720 min`) and low-free-RAM (`5–50%`) triggers with a `60s` threshold cooldown.
3. **NT Kernel Engine (`src-tauri/src/memory.rs`):**
   - Enables `SeProfileSingleProcessPrivilege` and `SeIncreaseQuotaPrivilege` (effective when elevated as Administrator).
   - Executes `NtSetSystemInformation` (`MEMORY_PURGE_STANDBY_LIST`, `MEMORY_EMPTY_WORKING_SETS`, `MEMORY_FLUSH_MODIFIED_LIST`, `SYSTEM_FILE_CACHE_INFORMATION`) and `SetSystemFileCacheSize`.
   - **Exclusion-Aware Trimming:** When `excluded_processes` is non-empty, `empty_working_sets_with_exclusions()` snapshots processes via `CreateToolhelp32Snapshot` and trims only non-excluded processes via `EmptyWorkingSet`.
   - **Self-Trimming (`trim_self_tree()`):** BFS-traverses child/descendant `msedgewebview2.exe` PIDs and trims their working sets after startup, after cleaning, and `250ms` after hiding to tray.
4. **System Integrations:**
   - `settings.rs`: Persists preferences to `%APPDATA%\AeroMemory\settings.json` and manages `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\AeroMemory` via native Win32 Registry APIs (`RegOpenKeyExW` / `RegSetValueExW` / `RegDeleteValueW`).
   - `hotkey.rs`: Dedicated Win32 message-loop thread calling `RegisterHotKey` / `UnregisterHotKey` for `Ctrl + Shift + M`.

---

## 2. Android Mobile Architecture (`aeromemory-android/`)

```mermaid
flowchart TB
    AUI["Vertical Mobile UI<br/>(assets/www/index.html, styles.css, main.js)"]
    Bridge["WebViewAssetLoader + AeroBridge<br/>(@JavascriptInterface in MainActivity.kt)"]
    Engine["Non-Root MemoryEngine.kt<br/>/proc/meminfo • ActivityManager • UsageStatsManager"]
    Worker["WorkManager (AutoPilotWorker.kt)<br/>Periodic 15m–4h & Threshold Checks"]
    ANotif["NotificationHelper.kt<br/>(POST_NOTIFICATIONS)"]

    AUI <--> Bridge
    Bridge <--> Engine
    Bridge --> Worker
    Engine --> ANotif
    Worker --> Engine
```

### Component Breakdown
1. **Frontend (`app/src/main/assets/www/`):**
   - Uses the vertical mobile layout preserved in `rust-memory-cleaner/src/mobile-vertical/`, served locally via `WebViewAssetLoader` (`https://appassets.androidplatform.net/assets/www/index.html`).
2. **Kotlin Bridge (`MainActivity.kt`):**
   - Exposes `window.AeroBridge` (`getMemoryStatus`, `cleanMemory`, `getTopApps`, `requestUsagePermission`, `openAppInfo`, `getSettings`, `saveSettings`).
   - Requests `POST_NOTIFICATIONS` at runtime on Android 13+.
3. **Non-Root Memory Engine (`MemoryEngine.kt`):**
   - **Telemetry:** Combines `ActivityManager.MemoryInfo` (`totalMem`, `availMem`) with `/proc/meminfo` (`Cached`, `Buffers`, `SwapTotal`, `SwapFree`).
   - **Cleanup:** Calls `ActivityManager.killBackgroundProcesses()` on non-system, non-excluded user packages + `Runtime.getRuntime().gc()`.
   - **App List & 1-Tap Force Stop:** Queries `UsageStatsManager` (falling back to `PackageManager` installed user apps) and provides `openAppInfo(pkg)` to open `Settings.ACTION_APPLICATION_DETAILS_SETTINGS`.
4. **Battery-Safe Auto-Pilot (`AutoPilotWorker.kt` & `SettingsStore.kt`):**
   - Uses Android `WorkManager` (`PeriodicWorkRequestBuilder`, minimum `15 min` interval) backed by `SharedPreferences` (`AeroMemoryPrefs`), using zero background RAM when idle.
