# Repository status

Snapshot: 2026-12-19

| Part | Status | Evidence / notes |
| --- | --- | --- |
| **HKM DISPLAY CONSOLE** (Rust + `eframe`/`egui`) | Built and verified | `cargo test` (6/6 passed) & `cargo build --release` succeed; HKM Blue UI and custom animations verified across screenshots (`control.png`, `connect_viewer.png`, `tour.png`) |
| **Display Viewer** desktop (Rust + `eframe`/`egui`) | Built and verified | `cargo test` (3/3 passed) & `cargo build --release` succeed; async discovery, off-thread JPEG decoding, and live streaming verified (`desktop_viewer.png`, `desktop_viewer_streaming.png`) |
| Update-check & release metadata | Actualized locally | `version.txt` (`1.0.0`), `RELEASE_NOTES.md`, GitHub `version.txt` & Releases JSON support in `src/backend.rs` (unit + local HTTP endpoint tests passed), `HKM_UPDATE_URL` override |
| Android **Display Viewer** source (`android/`) | Built | Compiles with `javac`, DEX via `d8`, zero third-party dependencies, HKM Blue theme & animations |
| Android APK | Built and signed | `android/dist/DisplayViewer-1.0.0.apk` (91,645 bytes, SHA-256 `1C6385CD00A84A2A9A2457D8B463D40D25EC3CF78F69967645317825725DFCB2`); `apksigner verify` passes v2/v3; cert SHA-256 `bdb64c7e…17db4` |
| Android protocol client | Verified end-to-end | `ProtocolTest --discover --live "127.0.0.1:28283:"` passed all checks (17 unit checks, UDP discovery, handshake, 3 JPEG frames with real RTT) |
| Android app on a real device | **Not yet verified** | No Android phone or emulator was attached to the build machine; on-device layout and touch flow still need a first hardware run |

## Implemented capabilities

- **HKM Cobalt & Midnight Slate Blue brand theme** across desktop console, desktop viewer, launcher icons, and Android app (`#09111F`, `#0D192D`, `#0F2752`, `#2563EB`, `#38BDF8`).
- **Custom UI animations**: smooth toggle switch halo, expanding ripple pulse dots, shimmering progress bar, animated 3-bar signal equalizer, animated link topology, and Android status/overlay animations.
- **SQLite persistence (WAL mode)**: `settings`, `walls` (`wall_index` primary key), `clients` (auto-migrated columns), and `history` (Session History tab).
- **Shared multi-viewer streaming**: `FrameBroadcaster` (33 ms cache), dedicated `viewer-rx` reader thread, `SessionGuard` cleanup on disconnect/stop, and real RTT tracking via `ack_seq` / `rtt_ms`.
- **Release update checking**: checks `https://raw.githubusercontent.com/abazion6-maker/display-console/main/version.txt` (or GitHub Releases JSON via `HKM_UPDATE_URL`) off the UI thread and displays `Checking...`, `Up to date (v1.0.0)`, `Update <ver> ready`, or `Update server unreachable`.

## Known limitations

- No physical Android handset or emulator was connected during verification; install and touch verification on hardware remain pending.
- The Android APK uses the development signing key in `android/keystore/display-viewer.jks`; replace it with a private release key before app-store distribution.
- Changes are committed locally on `main` and have not been pushed to `origin` yet; push `main` and publish tag `v1.0.0` on GitHub to make the remote `version.txt` and release page live.

## Repository remote

`https://github.com/abazion6-maker/display-console.git` (branch `main`).
