# HKM DISPLAY CONSOLE & Display Viewer

**HKM DISPLAY CONSOLE** is a multi-display streaming console and video wall studio built with Rust (`eframe`/`egui`), accompanied by **Display Viewer** clients for Windows desktops and Android phones, tablets, and Android/Smart TVs.

- **Repository:** <https://github.com/abazion6-maker/display-console>
- **Direct APK download:** <https://github.com/abazion6-maker/display-console/raw/main/android/dist/DisplayViewer-1.0.4.apk>
- **Release notes:** [RELEASE_NOTES.md](RELEASE_NOTES.md) · **Version file:** [version.txt](version.txt)

| Dashboard & Control | Connect Viewer | Display Viewer |
| --- | --- | --- |
| ![Dashboard & Control](docs/screenshots/control.png) | ![Connect Viewer](docs/screenshots/connect_viewer.png) | ![Display Viewer](docs/screenshots/desktop_viewer.png) |

## Install the Android / Smart TV viewer (APK)

1. Download **[android/dist/DisplayViewer-1.0.4.apk](android/dist/DisplayViewer-1.0.4.apk)** to your Android phone, tablet, Android TV, or Smart TV box.
2. Open the file (or sideload with `adb install android/dist/DisplayViewer-1.0.4.apk`). If Android asks, allow "Install unknown apps" for the app you opened it with (Files/Chrome/Downloader), then choose **Install**.
3. Connect the device to the **same Wi-Fi or Ethernet network** as the PC running **HKM DISPLAY CONSOLE**.
4. On the PC, open **HKM DISPLAY CONSOLE** and keep **Sharing ON**. The IPv4 address, TCP port, and optional 8-character access code appear on the **Connect Viewer** page.
5. Open **Display Viewer** (appears on both the standard launcher and the Android TV Leanback home row with its custom HKM banner). Click or press **OK** on **Scan for consoles** (or enter the PC's address and select **Use address**), enter the access code only if password protection is ON, and select **Connect**. Tap the video frame or press **OK / Menu / Play-Pause** on the TV remote to toggle the fullscreen control bar; **Back** disconnects.

Requirements: Android 7.0 (API 24) or newer (phones, tablets, Android TV / Smart TV). Package `com.displayconsole.viewer`, version `1.0.4`.

## Run the desktop apps

Requires Rust (stable) on Windows.

```powershell
cd app
cargo run --release --bin display-console   # HKM DISPLAY CONSOLE (server + workspace)
cargo run --release --bin display-viewer    # Desktop Display Viewer
```

CLI helpers:

- `display-console --screenshot out.png --page control --no-tour` captures a page screenshot and exits.
- `display-viewer --screenshot out.png` captures the viewer window and exits.
- `display-viewer --connect 192.168.1.20:29452 --password A1B2C3D4` connects directly on launch.

Environment overrides:

- `DISPLAY_CONSOLE_PORT` overrides preferred TCP port `29452` (startup automatically falls back to the next free port if busy).
- `HKM_CONSOLE_DATA_DIR` overrides the SQLite database & diagnostics export folder.
- `HKM_UPDATE_URL` overrides the release update endpoint (default: `https://raw.githubusercontent.com/abazion6-maker/display-console/main/version.txt`).

## Project layout

| Path | Purpose |
| --- | --- |
| `src/` | Rust + `eframe`/`egui` source for **HKM DISPLAY CONSOLE** (`main.rs`, `panels/`), shared modules (`backend.rs`, `db.rs`, `model.rs`, `protocol.rs`, `theme.rs`, `widgets.rs`), and desktop **Display Viewer** (`viewer.rs`, `viewer_main.rs`) |
| `src/bin/integration_test.rs` | Live TCP protocol integration suite |
| `android/` | Pure-Java Android **Display Viewer** project and signed APK (`android/dist/`) |
| `driver/` | Native Windows UMDF 2 / `IddCx 1.4` virtual display driver (`HkmVirtualDisplay`), build/install/uninstall scripts, and signed `dist/` package |
| `MECHANICS.md`, `mechanics.json` | Protocol, schema, defaults, palette, and update specification |
| `RELEASE_NOTES.md`, `version.txt` | Current release notes and version manifest |
| `docs/screenshots/` | Screenshots of the HKM Blue desktop UI and live stream |
| `STATUS.md`, `docs/TESTING.md` | Component verification status and test results |

## Features

- **HKM Blue Design & Animations**: Cobalt and midnight slate theme (`#09111F`, `#0D192D`, `#2563EB`, `#38BDF8`) with animated toggles, ripple pulse dots, shimmer progress bars, live 3-bar signal equalizers, and an animated link topology diagram.
- **Dashboard & Control**: Live KPI telemetry tiles (active viewers, stream bitrate, security state, video wall status), sharing switch, viewer pairing card, auto-start, SHA-256 access-code protection, and connection-loss/close timers.
- **Network & USB, Devices & Sessions, Video Wall Studio**: Real Windows adapter enumeration, persistent client registry and Session History tab in SQLite WAL mode, interactive video wall blueprint, Diagnostics & Logs export, Health Check, and guided tour.
- **Live Screen & Viewer Preview + Extended Monitor Selection**: Preview any primary or extended monitor live inside **Dashboard & Control** and **Devices & Sessions**, see which viewer is connected to which screen, assign different extended monitors per viewer, and switch screens live from **Display Viewer**.
- **Shared Screen Capture & Low-Stall Streaming**: Per-monitor `FrameBroadcaster` caches each captured JPEG frame across viewers watching that screen; dedicated reader thread and `Condvar` decoder keep UI threads responsive while tracking real round-trip latency (`ack_seq` / `rtt_ms`).
- **Virtual Display Driver (Option 2)**: Built-in UMDF 2 / `IddCx 1.4` virtual display package (`driver/dist/`) creates 1–4 native extended displays in Windows Display Settings (test-signed; see [driver/README.md](driver/README.md)).
- **Auto-Download & Auto-Install Updates**: Checks `version.txt` or GitHub Releases JSON (`tag_name`, `html_url`, `assets[]`) off the UI thread; clicking **Install vX.Y.Z** automatically downloads the new binaries with live progress, verifies the PE `MZ` header, replaces EXEs with backups, and restarts.

## Build the Android APK

Prerequisites: JDK 17+ (tested with JDK 25), Android SDK with `platforms;android-34` and `build-tools;35.0.0` (or newer; 35+ is required under JDK 25).

```powershell
cd app\android
python scripts\make_icons.py
powershell -ExecutionPolicy Bypass -File scripts\build_apk.ps1 -Sdk "C:\path\to\android-sdk"
```

Output: `android/dist/DisplayViewer-1.0.4.apk`, signed with `android/keystore/display-viewer.jks` (alias/password `displayviewer`; replace with your own private key for public store distribution).

## Status & Verification

See [STATUS.md](STATUS.md) and [docs/TESTING.md](docs/TESTING.md) for current verification details and test outputs. Note that physical Android device UI installation still needs a first run on a connected handset or emulator.
