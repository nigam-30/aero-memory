![AeroMemory Banner](./docs/assets/images/aeromemory-banner.svg)

# AeroMemory v1.0.1

**AeroMemory** is a lightweight, dual-platform memory optimizer built with **zero-bloat native engines** for **Windows** and **Android**—keeping both platforms completely independent while sharing a unified, clean dark-mode design.

---

## 💡 Why I Built AeroMemory

As an Electronics Engineering (**VLSI Design & Technology**) undergrad on an **8 GB RAM** laptop, ~4 GB of my memory was constantly tied up by the system before I even opened my EDA or dev tools. After seeing a memory cleaner while doomscrolling and disliking its UX and overhead, I built my own lightweight alternative in **Rust and Kotlin**—trimming idle in-use RAM from **~4 GB down to ~1.2 GB**.

---

## 📦 Deliverables (`v1.0.1`)

| Platform | Artifact | Engine | Root / Admin |
| :--- | :--- | :--- | :--- |
| **Windows (x64)** | `AeroMemory_1.0.1_x64-setup.exe` | Native Rust + Tauri v2 (`NtSetSystemInformation`) | Admin recommended for kernel standby/working-set purge |
| **Android (8.0+)** | `aero_memory_android_V1.0.1.apk` | Native Kotlin + WebView (`ActivityManager` + `WorkManager`) | **No root required** (Play Protect safe) |

---

## 🖥️ Windows Desktop (`rust-memory-cleaner/`)

Built with a native **Rust** backend and **Tauri v2** using a **PowerToys-style Dock** horizontal layout (`860×540`):

- **Native NT Kernel Engine (`memory.rs`):**
  - **Standby List Purge** (`MEMORY_PURGE_STANDBY_LIST`)
  - **Working Sets Trim** (`MEMORY_EMPTY_WORKING_SETS`, or per-process `EmptyWorkingSet` when exclusions are active)
  - **Modified Page List Flush** (`MEMORY_FLUSH_MODIFIED_LIST`)
  - **System File Cache Truncation** (`SYSTEM_FILE_CACHE_INFORMATION` + `SetSystemFileCacheSize`)
- **System Tray & Single Instance:**
  - Minimize to notification area on close (`X`)
  - Tray menu (**Optimize Now**, **Open AeroMemory**, **Exit**) + **middle-click** silent quick-clean
  - `tauri-plugin-single-instance` prevents duplicate processes/tray icons
- **Auto-Pilot & Hotkey:**
  - `Condvar`-parked Rust background loop for **Periodic Clean** (`5 min – 12 hr`) and **Low Free RAM Trigger** (`< 5% – 50%`)
  - Global hotkey **`Ctrl + Shift + M`** via Win32 `RegisterHotKey`
  - **Start with Windows** toggle (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run\AeroMemory`)
- **Process Exclusions & Notifications:**
  - 1-click **`🛡️ Exclude`** on top memory consumers (games, editors)
  - Windows push notifications (`tauri-plugin-notification`) showing reclaimed RAM
- **Low-RAM Footprint:**
  - `trim_self_tree()` trims `AeroMemory.exe` and all child `msedgewebview2.exe` processes on startup settle, after cleaning, and when hidden to tray
  - Visibility-aware frontend polling pauses timers when hidden
- **NSIS Installer:**
  - `.exe`-only installer (`AeroMemory_1.0.1_x64-setup.exe`) with built-in **User Agreement & Privacy Policy** (`EULA_AND_PRIVACY.txt`)

---

## 📱 Android Mobile (`aeromemory-android/`)

An independent, **non-rooted** Kotlin + WebView app (`1.24 MiB` R8-shrunk & release-signed) using the vertical mobile UI (`src/mobile-vertical` design):

- **Non-Root Memory Engine (`MemoryEngine.kt`):**
  - Live RAM telemetry combining `ActivityManager.MemoryInfo` and `/proc/meminfo` (`Available`, `In-Use`, `Cached / Buffers`, `Total`)
  - Background process trimming via `ActivityManager.killBackgroundProcesses()` (skipping system apps, AeroMemory, and excluded apps)
  - Runtime heap compaction (`Runtime.getRuntime().gc()`)
- **Active Apps & 1-Tap App Info:**
  - Lists recent/active apps via `UsageStatsManager` (with an optional **Grant ↗** prompt; falls back to installed user apps)
  - 1-tap **`⚙️`** shortcut opens Android App Info for manual **Force Stop** without requiring risky Accessibility permissions
  - **`🛡️ Exclude`** chips to protect chosen apps
- **Battery-Safe Auto-Pilot & Notifications:**
  - `WorkManager` (`AutoPilotWorker.kt`) runs periodic (`15 min – 4 hr`) and low-free-RAM checks without keeping a heavy background service alive
  - Android 13+ `POST_NOTIFICATIONS` support showing reclaimed MB and remaining free RAM

---

## 🏗️ Architecture

![AeroMemory Architecture](./docs/assets/images/aeromemory-architecture.svg)

See [ARCHITECTURE.md](ARCHITECTURE.md) and [BLUEPRINT.md](BLUEPRINT.md) for full technical details.

---

## 📂 Repository Structure

```text
memory_cleaner/
├── AeroMemory_1.0.1_x64-setup.exe   # Windows NSIS installer (v1.0.1)
├── aero_memory_android_V1.0.1.apk   # Android signed release APK (v1.0.1)
├── ARCHITECTURE.md                  # Technical architecture (Windows & Android)
├── BLUEPRINT.md                     # Design decisions & trade-offs
├── CHANGELOG.md                     # Release history
├── LICENSE                          # GNU GPL v3.0
├── rust-memory-cleaner/             # Independent Windows Tauri v2 + Rust project
│   ├── src/                         # PowerToys Dock desktop UI
│   │   └── mobile-vertical/         # Preserved vertical UI for mobile
│   └── src-tauri/                   # Rust kernel engine, tray, hotkey, NSIS config
└── aeromemory-android/              # Independent Android Kotlin + WebView project
    ├── app/src/main/java/...        # MemoryEngine, AutoPilotWorker, NotificationHelper
    └── app/src/main/assets/www/     # Vertical mobile UI
```

---

## 🛠️ Building From Source

### Windows (`.exe` Installer)
Requirements: Node.js, Rust (`x86_64-pc-windows-gnu` or MSVC), WinLibs/MinGW `windres` on `PATH`.
```powershell
cd rust-memory-cleaner
npm install
npm run tauri build
```

### Android (`.apk`)
Requirements: OpenJDK 17, Android SDK (`platforms;android-34`, `build-tools;34.0.0`), Gradle 8.7.
```powershell
cd aeromemory-android
gradle assembleRelease --no-daemon
```

---

## 🔒 Privacy & License
- **100% Offline & Zero Telemetry:** AeroMemory makes zero network requests and stores all preferences strictly locally.
- Licensed under the **GNU General Public License v3.0** — see [LICENSE](LICENSE).
