# Repository status

Snapshot: 2026-12-19 (v1.0.2)

| Part | Status | Evidence / notes |
| --- | --- | --- |
| **HKM DISPLAY CONSOLE** (Rust + `eframe`/`egui`) | Built and verified | `cargo test` (7/7 passed) & `cargo build --release` succeed; dedicated `TCP 29452` / `UDP 29453` with auto-fallback, multi-monitor `FrameBroadcaster`, live **Screen & Viewer Preview** panel on **Dashboard & Control** and **Devices & Sessions** |
| **Display Viewer** desktop (Rust + `eframe`/`egui`) | Built and verified | `cargo test` (4/4 passed) & `cargo build --release` succeed; live `S1P`/`S2E`/... screen switcher overlay verified on `v1.0.2` (`desktop_viewer_streaming.png`) |
| Update-check & release metadata | Live on GitHub | `version.txt` (`1.0.2`), `RELEASE_NOTES.md`, GitHub `version.txt` & Releases JSON support in `src/backend.rs` (unit + HTTP tests passed), `HKM_UPDATE_URL` override |
| Android **Display Viewer** source (`android/`) | Built | Compiles with `javac`, DEX via `d8`, zero third-party dependencies, HKM Blue theme & animations, defaults to `TCP 29452` / `UDP 29453` |
| Android APK | Built and signed | `android/dist/DisplayViewer-1.0.2.apk` (91,645 bytes, SHA-256 `0312F86BAE5955720D54871718931702487EF7E3687C6A5154CD0A6492B30EB5`, `versionCode 3`); `apksigner verify` passes v2/v3 |
| Android protocol client | Verified end-to-end | `ProtocolTest --discover --live "127.0.0.1:29460:"` against `v1.0.2` passed all checks (17 unit checks, UDP discovery, handshake, 3 JPEG frames with real RTT `197 ms`) |
| Android app on a real device | **Not yet verified** | No Android phone or emulator was attached to the build machine; on-device layout and touch flow still need a first hardware run |

## Implemented capabilities

- **Multi-monitor extended screen streaming (Option 1)**: `backend::list_monitors()` and `capture_monitor()` discover and stream any primary or extended monitor; `FrameBroadcaster` maintains per-monitor 33 ms JPEG+Base64 caches; per-viewer screen assignments persist in SQLite (`clients.monitor_id` and `settings.default_monitor_id`).
- **Live Screen & Viewer Preview**: Background `hkm-preview` thread renders live thumbnails inside **Dashboard & Control** (with host monitor selector chips and connected-viewer screen mapping) and inside **Devices & Sessions** (synchronized to the selected viewer with a screen dropdown).
- **Live viewer screen switching**: `display-console-1` supports `Message::SelectMonitor { monitor_id }`, optional `Hello.monitor_id`, and `Session.monitor_id`/`Session.monitors`. Desktop **Display Viewer** renders `S1P`/`S2E`/... overlay buttons to switch screens without reconnecting.
- **Conflict-free networking & auto-fallback**: Dedicated `TCP 29452` and `UDP 29453` defaults with `bind_with_fallback()` (verified live when `29452` was occupied by an earlier console instance — auto-switched to `29453` and showed the status toast).
- **HKM Cobalt & Midnight Slate Blue brand theme** across desktop console, desktop viewer, launcher icons, and Android app (`#09111F`, `#0D192D`, `#0F2752`, `#2563EB`, `#38BDF8`) with custom animations.
- **SQLite persistence (WAL mode)**: `settings`, `walls` (`wall_index` primary key), `clients` (auto-migrated columns including `monitor_id`), and `connection_history`.
- **Release update checking**: checks `https://raw.githubusercontent.com/abazion6-maker/display-console/main/version.txt` (or GitHub Releases JSON via `HKM_UPDATE_URL`) off the UI thread.

## Known limitations

- This implements **Option 1** (capturing any existing physical or virtual extended Windows monitor). Creating a brand-new virtual monitor inside Windows without hardware/existing virtual display software would require installing a UMDF 2 Indirect Display Driver (`IddCx`).
- The Android APK is built for `v1.0.2` and speaks `display-console-1` compatibly, but does not yet expose an on-phone screen-selector button in `MainActivity.java` (screen selection can still be controlled per viewer from the Console's **Devices & Sessions** panel).
- No physical Android handset or emulator was connected during verification; install and touch verification on hardware remain pending.
- The Android APK uses the development signing key in `android/keystore/display-viewer.jks`; replace it with a private release key before app-store distribution.

## Repository remote

`https://github.com/abazion6-maker/display-console.git` (branch `main`, latest release tag `v1.0.2`).
