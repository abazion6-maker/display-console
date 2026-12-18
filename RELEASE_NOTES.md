# HKM DISPLAY CONSOLE v1.0.1 — Release Notes

Release date: **2026-12-19** · Version manifest: [`version.txt`](version.txt) · Android APK: [`android/dist/DisplayViewer-1.0.1.apk`](android/dist/DisplayViewer-1.0.1.apk)

## What's New in v1.0.1

- **Dedicated HKM Ports (No Conflicts)**: Switched default ports from `28252`/`28253` to **`TCP 29452`** and **`UDP 29453`** so **HKM DISPLAY CONSOLE** and **Display Viewer** never collide with unrelated display services installed on Windows (preventing port-in-use errors and third-party connection popups).
- **Automatic Startup Port Fallback**: Added `bind_with_fallback()` in `src/backend.rs` — if the preferred TCP port is already busy, startup automatically binds the next free port (`preferred+1..=preferred+30`, or an OS-assigned port), stores it live in `protocol::active_tcp_port()`, broadcasts the actual bound port in UDP discovery packets, updates every UI page and `Launch Display Viewer`, and shows an informational blue toast notice.
- **Comment Cleanup**: Removed the last two stale interface-API comments from `src/backend.rs`.

## Previous v1.0.0 Highlights

- Full **HKM DISPLAY CONSOLE** rebrand with original Cobalt & Midnight Slate Blue UI and custom animations.
- Fixed SQLite schema (`wall_index`), added automatic column migration, conditional session counting, and persistent Session History tab.
- Added shared `FrameBroadcaster` (33 ms cache), non-stalling `viewer-rx` reader thread, `SessionGuard` cleanup, real RTT tracking (`ack_seq` / `rtt_ms`), and off-thread viewer discovery & decoding.
- Live GitHub `version.txt` / Releases JSON update checking with footer progress and up-to-date states.

## Artifacts & Checksums

| Artifact | Size | SHA-256 |
| --- | --- | --- |
| `android/dist/DisplayViewer-1.0.1.apk` | 91,645 bytes | `2B2E166ADCE32487B9690CAEE41CEC2A92864661F8EAF1F32F8F353A82ED96C4` |

- Android signer cert SHA-256: `bdb64c7ebca00bf920996e01ceaa71fcaec8c1a8c8b5ac30fbfc481780b17db4` (APK Signature Scheme v2 & v3 verified)
- Android package: `com.displayconsole.viewer` (`minSdk 24`, `targetSdk 34`, `versionCode 2`)
