# Repository status

Snapshot: 2026-12-19 (v1.0.1)

| Part | Status | Evidence / notes |
| --- | --- | --- |
| **HKM DISPLAY CONSOLE** (Rust + `eframe`/`egui`) | Built and verified | `cargo test` (7/7 passed) & `cargo build --release` succeed; dedicated `TCP 29452` / `UDP 29453` with automatic free-port fallback (`bind_with_fallback`) |
| **Display Viewer** desktop (Rust + `eframe`/`egui`) | Built and verified | `cargo test` (4/4 passed) & `cargo build --release` succeed; async discovery, off-thread JPEG decoding, and live streaming verified on `29452`/`29453` |
| Update-check & release metadata | Live on GitHub | `version.txt` (`1.0.1`), `RELEASE_NOTES.md`, GitHub `version.txt` & Releases JSON support in `src/backend.rs` (unit + HTTP tests passed), `HKM_UPDATE_URL` override |
| Android **Display Viewer** source (`android/`) | Built | Compiles with `javac`, DEX via `d8`, zero third-party dependencies, HKM Blue theme & animations, defaults to `TCP 29452` / `UDP 29453` |
| Android APK | Built and signed | `android/dist/DisplayViewer-1.0.1.apk` (91,645 bytes, SHA-256 `2B2E166ADCE32487B9690CAEE41CEC2A92864661F8EAF1F32F8F353A82ED96C4`, `versionCode 2`); `apksigner verify` passes v2/v3 |
| Android protocol client | Verified end-to-end | `ProtocolTest --discover --live "127.0.0.1:29452:"` passed all checks (17 unit checks, UDP discovery on `29453`, handshake, 3 JPEG frames with real RTT) |
| Android app on a real device | **Not yet verified** | No Android phone or emulator was attached to the build machine; on-device layout and touch flow still need a first hardware run |

## Implemented capabilities

- **Conflict-free networking & auto-fallback**: Dedicated `TCP 29452` and `UDP 29453` defaults avoid colliding with external Windows display services; if `29452` is busy at startup, `bind_with_fallback()` automatically binds the next free port (`+1..=+30` or ephemeral), broadcasts the actual port over UDP, updates every UI page and `Launch Display Viewer`, and shows a toast notice.
- **HKM Cobalt & Midnight Slate Blue brand theme** across desktop console, desktop viewer, launcher icons, and Android app (`#09111F`, `#0D192D`, `#0F2752`, `#2563EB`, `#38BDF8`).
- **Custom UI animations**: smooth toggle switch halo, expanding ripple pulse dots, shimmering progress bar, animated 3-bar signal equalizer, animated link topology, and Android status/overlay animations.
- **SQLite persistence (WAL mode)**: `settings`, `walls` (`wall_index` primary key), `clients` (auto-migrated columns), and `history` (Session History tab).
- **Shared multi-viewer streaming**: `FrameBroadcaster` (33 ms cache), dedicated `viewer-rx` reader thread, `SessionGuard` cleanup on disconnect/stop, and real RTT tracking via `ack_seq` / `rtt_ms`.
- **Release update checking**: checks `https://raw.githubusercontent.com/abazion6-maker/display-console/main/version.txt` (or GitHub Releases JSON via `HKM_UPDATE_URL`) off the UI thread.

## Known limitations

- No physical Android handset or emulator was connected during verification; install and touch verification on hardware remain pending.
- The Android APK uses the development signing key in `android/keystore/display-viewer.jks`; replace it with a private release key before app-store distribution.

## Repository remote

`https://github.com/abazion6-maker/display-console.git` (branch `main`, latest release tag `v1.0.1`).
