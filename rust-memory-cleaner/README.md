# AeroMemory — Windows Desktop (`rust-memory-cleaner`)

Native **Rust + Tauri v2** Windows memory optimizer featuring a **PowerToys Dock** horizontal UI and direct Windows NT kernel calls.

## Key Modules
- `src-tauri/src/memory.rs` — NT kernel memory purging (`NtSetSystemInformation`, `SetSystemFileCacheSize`, `EmptyWorkingSet`), process exclusion trimming, and `trim_self_tree()` for WebView2 footprint reduction.
- `src-tauri/src/settings.rs` — Persistent `%APPDATA%\AeroMemory\settings.json` and Windows Registry startup (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run\AeroMemory`).
- `src-tauri/src/hotkey.rs` — Native Win32 `RegisterHotKey` (`Ctrl + Shift + M`) background listener.
- `src-tauri/src/lib.rs` — Tauri commands, System Tray menu/events, single-instance guard, Auto-Pilot background thread, and push notifications.
- `src/` — PowerToys Dock frontend (`index.html`, `styles.css`, `main.js`).
- `src/mobile-vertical/` — Preserved original vertical layout for mobile targets.

## Build
```powershell
npm install
npm run tauri build
```
Outputs the NSIS installer at `src-tauri/target/release/bundle/nsis/AeroMemory_1.0.1_x64-setup.exe` (or run `npm run build:win` to rename to `aero_memory_windows_V1.0.1.exe`).
