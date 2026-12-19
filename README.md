# HKM DISPLAY CONSOLE & Display Viewer

**HKM DISPLAY CONSOLE** is a multi-display streaming console and video wall studio built with Rust (`eframe`/`egui`), accompanied by **Display Viewer** clients for Windows desktops and Android phones, tablets, and Android/Smart TVs.

- **Repository:** <https://github.com/abazion6-maker/display-console>
- **Release notes:** [RELEASE_NOTES.md](RELEASE_NOTES.md) · **Version file:** [version.txt](version.txt)

> **Android signing-key notice:** the v1.1.0 APK was signed with a key that has been retired. Do not install that APK or accept updates signed by it. Existing sideload users must uninstall v1.1.0 before installing the replacement signed APK; Android does not allow an in-place signer change.

| Dashboard & Control | Connect Viewer | Display Viewer |
| --- | --- | --- |
| ![Dashboard & Control](docs/screenshots/control.png) | ![Connect Viewer](docs/screenshots/connect_viewer.png) | ![Display Viewer](docs/screenshots/desktop_viewer.png) |

## Install the Android / Smart TV viewer (APK)

1. Download the signed **Display Viewer 1.1.1** APK from [GitHub Releases](https://github.com/abazion6-maker/display-console/releases) once published. Do not use the retired v1.1.0 APK.
2. If v1.1.0 is installed, uninstall it first. Then open the v1.1.1 APK (or sideload it with `adb install android/dist/DisplayViewer-1.1.1.apk`) and allow installation from that source when prompted.
3. Connect the device to the **same Wi-Fi or Ethernet network** as the PC running **HKM DISPLAY CONSOLE**.
4. On the PC, open **HKM DISPLAY CONSOLE** and keep **Sharing ON**.
5. Open **HKM Display Viewer** (standard launcher or Android TV Leanback row with its custom HKM banner). Press **Scan for consoles** (or enter the PC's IP), enter the access code if password protection is ON, and connect. Tap or press **OK / Menu / Play-Pause** to toggle the stream bar (latency profile, audio mute, disconnect); **Back** disconnects.

Requirements: Android 7.0 (API 24) or newer (phones, tablets, Android TV / Smart TV). Package `com.displayconsole.viewer`, version `1.1.1` (`versionCode 7`).

## Run the desktop apps

Requires Rust (stable) on Windows.

```powershell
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
| `src/` | Rust + `eframe`/`egui` source for **HKM DISPLAY CONSOLE** (`main.rs`, `panels/`), shared modules (`audio.rs`, `backend.rs`, `crypto.rs`, `db.rs`, `model.rs`, `protocol.rs`, `theme.rs`, `widgets.rs`), and desktop **HKM Display Viewer** (`viewer.rs`, `viewer_main.rs`) |
| `src/bin/integration_test.rs` | Live TCP protocol integration suite |
| `android/` | Pure-Java Android **Display Viewer** project and signed APK (`android/dist/`) |
| `driver/` | Native Windows UMDF 2 / `IddCx 1.4` virtual display driver (`HkmVirtualDisplay`), build/install/uninstall scripts, and signed `dist/` package |
| `MECHANICS.md`, `mechanics.json` | Protocol, schema, defaults, palette, and update specification |
| `RELEASE_NOTES.md`, `version.txt` | Current release notes and version manifest |
| `docs/screenshots/` | Screenshots of the HKM Blue desktop UI and live stream |
| `STATUS.md`, `docs/TESTING.md` | Component verification status and test results |

## Features

- **HKM Blue Design & Animations**: Cobalt and midnight slate theme (`#09111F`, `#0D192D`, `#2563EB`, `#38BDF8`) with animated toggles, ripple pulse dots, shimmer progress bars, live 3-bar signal equalizers, and an animated link topology diagram.
- **Dashboard & Control**: Live KPI telemetry tiles (active viewers, stream bitrate, security state, video wall status), sharing switch, viewer pairing card, auto-start, access-code authentication, and connection-loss/close timers.
- **Network, Devices & Sessions, Video Wall Studio**: Real Windows adapter enumeration, persistent client registry and Session History tab in SQLite WAL mode, interactive video wall blueprint, Diagnostics & Logs export, Health Check, and guided tour. USB controls are simulation-only; no USB transport is implemented.
- **Live Screen & Viewer Preview + Extended Monitor Selection**: Preview any primary or extended monitor live inside **Dashboard & Control** and **Devices & Sessions**, see which viewer is connected to which screen, assign different extended monitors per viewer, and switch screens live from **Display Viewer**.
- **Resource-aware Streaming**: The default 720p stream runs at 30 fps, audio starts muted, and stream capture runs only for connected viewers. Dashboard previews refresh at 1 fps only on preview pages; inactive pages do no preview capture work.
- **Shared Screen Capture & Low-Stall Streaming**: Per-monitor `FrameBroadcaster` caches each captured JPEG frame across viewers watching that screen; dedicated reader thread and `Condvar` decoder keep UI threads responsive while tracking real round-trip latency (`ack_seq` / `rtt_ms`).
- **Virtual Display Driver (Option 2)**: Built-in UMDF 2 / `IddCx 1.4` virtual display package (`driver/dist/`) creates 1–4 native extended displays in Windows Display Settings (test-signed; see [driver/README.md](driver/README.md)).
- **Encrypted Transport & Authentication**: All TCP control/video (`0x03`) and UDP audio (`HKME`) traffic is protected end-to-end with ephemeral **ECDH P-256 + HKDF-SHA256 + AES-256-GCM** (`6-char SAS` code to verify no active MITM); plaintext viewers are rejected by default. Saved Windows access codes are DPAPI-protected and redacted from settings exports.
- **Auto-Download & Auto-Install Updates**: Checks `version.txt` and GitHub Releases metadata off the UI thread. Auto-install requires HTTPS and the release asset's SHA-256 digest to match before replacing binaries and restarting.

## Build the Android APK

Prerequisites: JDK 17+ (tested with JDK 25), Android SDK with `platforms;android-34` and `build-tools;35.0.0` (or newer; 35+ is required under JDK 25).

```powershell
cd android
python scripts\make_icons.py
powershell -ExecutionPolicy Bypass -File scripts\build_apk.ps1 -Sdk "C:\path\to\android-sdk" -AllowUnsigned
```

`-AllowUnsigned` is for local packaging and CI checks only. To sign v1.1.1, set `HKM_ANDROID_KEYSTORE`, `HKM_ANDROID_KEY_ALIAS`, `HKM_ANDROID_STORE_PASSWORD_FILE`, and `HKM_ANDROID_KEY_PASSWORD_FILE` to a private keystore and password files stored outside this repository. Never commit signing material.

## Status & Verification

See [STATUS.md](STATUS.md), [docs/POST_RELEASE_AUDIT.md](docs/POST_RELEASE_AUDIT.md), and [docs/TESTING.md](docs/TESTING.md) for verification and remaining gaps. Physical Android device, driver installation, and USB transport checks remain outstanding.
