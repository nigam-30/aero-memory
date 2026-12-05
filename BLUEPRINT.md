# AeroMemory v1.0.1 — Engineering Blueprint & Design Decisions

This document captures *why* AeroMemory was designed the way it was—and why alternative approaches were intentionally rejected.

---

## 1. Platform Separation: Independent Windows vs. Independent Android

- **Decision:** Keep `rust-memory-cleaner/` (Windows) and `aeromemory-android/` (Android) as **separate, independent projects**.
- **Why:**
  - Windows optimization relies on `NtSetSystemInformation`, Win32 `RegisterHotKey`, Registry startup keys, and a desktop System Tray—none of which exist on Android.
  - Cross-compiling Rust + Tauri Mobile for Android requires the ~1.2 GB Android NDK and JNI glue for every Android API (`ActivityManager`, `UsageStatsManager`, `WorkManager`), adding build complexity without performance benefit.
  - Using **Native Kotlin + WebView** on Android eliminates the NDK entirely, shrinks the R8 release APK to **`1.24 MiB`**, and gives direct, type-safe access to Android SDKs while reusing the exact HTML/CSS/JS vertical UI.

---

## 2. UI Layout Strategy: Horizontal Dock (Desktop) vs. Vertical (Mobile)

- **Decision:**
  - **Windows:** **PowerToys Dock** horizontal layout (`860×540`) with a top Command Bar and 4 segmented pill tabs (*Targets & Stats*, *Auto-Pilot*, *Processes*, *Tray & Startup*).
  - **Android:** Preserved single-column **Vertical Layout** (`src/mobile-vertical/` -> `aeromemory-android/app/src/main/assets/www/`).
- **Why:** A narrow vertical column leaves large empty margins and forces scrolling on 16:9 Windows monitors, whereas a wide horizontal dock doesn't fit portrait phone screens. Preserving `src/mobile-vertical/` gave both platforms an idiomatic layout.

---

## 3. OS Privilege & Security Model

### Windows (Administrator Mode)
- **Why Admin is required for full cleaning:** User Mode processes receive `STATUS_PRIVILEGE_NOT_HELD` from `NtSetSystemInformation`. Elevating to Administrator grants `SeProfileSingleProcessPrivilege` and `SeIncreaseQuotaPrivilege`, unlocking gigabyte-scale **Standby List** and **Working Set** purges.
- **Why we skip "Low Priority" & "Tray Color Pickers":** A compiled Rust binary uses negligible CPU compared to legacy .NET cleaners, and a unified dark aesthetic (`AeroChip` Concept 1) avoids dated UI clutter.

### Android (No Root, Play Protect Compliant)
- **Why non-rooted Android cannot flush kernel caches like Windows:**
  - `/proc/sys/vm/drop_caches` is `root`-only (`uid=0`) and blocked by SELinux.
  - `FORCE_STOP_PACKAGES` is restricted to OEM system-signed apps.
  - On Android, cached background apps are **reclaimable**—Android’s `lmkd` automatically evicts them when an active app or game requests more RAM.
- **Why `BIND_ACCESSIBILITY_SERVICE` was removed:**
  - Declaring an Accessibility Service (`canRetrieveWindowContent="true"`) in a sideloaded APK triggers **Google Play Protect**'s fraud-protection hard block on modern Android devices.
  - **Clean Alternative:** Combined `killBackgroundProcesses()` + `WorkManager` Auto-Pilot + a **1-tap `⚙️ App Info`** shortcut next to each app, packaged as a **2048-bit RSA release-signed APK** with R8 shrinking.

---

## 4. Minimizing AeroMemory's Own RAM Footprint

- **Windows:**
  - WebView2 (`msedgewebview2.exe`) spawns child renderer/GPU processes that can hold memory even when hidden in the tray.
  - `trim_self_tree()` enumerates all descendant PIDs of `AeroMemory.exe` and calls `EmptyWorkingSet` on startup settle, after every clean, and `250ms` after minimizing to tray.
  - `visibilitychange` pauses JS polling intervals whenever the window is hidden.
- **Android:**
  - Replaced continuous background services with `WorkManager` (`AutoPilotWorker`), so AeroMemory consumes **0 MB** of active background RAM between scheduled checks.
  - `visibilitychange` pauses `2s` WebView polling when the app is backgrounded.

---

## 5. Distribution & Privacy

- **Windows Installer:** NSIS `.exe`-only (`targets: ["nsis"]`, no `.msi`) with embedded `EULA_AND_PRIVACY.txt` (GPL-3.0 + 100% offline/zero-telemetry Privacy Policy).
- **Zero Telemetry:** Both Windows and Android builds make zero outbound network calls; settings are stored strictly locally (`%APPDATA%\AeroMemory\settings.json` on Windows, `SharedPreferences` on Android).
