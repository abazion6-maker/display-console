# HKM DISPLAY CONSOLE v1.0.0 — Release Notes

Release date: **2026-12-19** · Version manifest: [`version.txt`](version.txt) · Android APK: [`android/dist/DisplayViewer-1.0.0.apk`](android/dist/DisplayViewer-1.0.0.apk)

## Highlights

- **Brand & UI Overhaul**: Full rebrand to **HKM DISPLAY CONSOLE** (companion viewers retain the **Display Viewer** name) with an original **HKM Cobalt & Midnight Slate Blue** palette (`#09111F`, `#0D192D`, `#0F2752`, `#2563EB`, `#38BDF8`) and custom UI animations (`toggle`, `pulse_dot`, `shimmer_progress`, `signal_bars`, animated link topology, Android pulse and fade transitions).
- **Dashboard & Control**: Equal-width 4-column live KPI telemetry strip, viewer pairing card, startup/security toggles, connection timer validation, and a persistent footer telemetry bar with live update-check status.
- **Reliability & Performance Fixes**:
  - Fixed SQLite `walls` table creation (`wall_index` instead of reserved keyword `index`), added automatic column migration for client metadata, conditional session counting, and a persistent Session History tab.
  - Added shared `FrameBroadcaster` (33 ms JPEG+Base64 cache across viewers), eliminated full-frame RGBA cloning in JPEG encoding, and enabled `opt-level = 2` for dev dependencies.
  - Replaced blocking socket reads with a dedicated `viewer-rx` reader thread, added `SessionGuard` cleanup on `Bye`/EOF/stop, and implemented real round-trip latency tracking via `Stats.ack_seq` and `Frame.rtt_ms`.
  - Moved desktop viewer discovery and JPEG decoding off the UI thread with stale-frame dropping (`Condvar`), honored manual `:port` addresses, and added UDP loopback announcement delivery alongside LAN broadcast.
- **Actualized Release Update Checking**:
  - Replaced placeholder update URLs with `https://raw.githubusercontent.com/abazion6-maker/display-console/main/version.txt` (overrideable via `HKM_UPDATE_URL`).
  - Added support for both plain-text `version.txt` and GitHub Releases API JSON (`tag_name`, `html_url`), opening the real GitHub release page when a newer version is available.
  - Added clear footer states (`Checking...`, `Checking releases...`, `Up to date (v1.0.0)`, `Update <ver> ready`, `Update server unreachable`) and toast notices across all pages.

## Artifacts & Checksums

| Artifact | Size | SHA-256 |
| --- | --- | --- |
| `android/dist/DisplayViewer-1.0.0.apk` | 91,645 bytes | `1C6385CD00A84A2A9A2457D8B463D40D25EC3CF78F69967645317825DFCB2` |

- Android signer cert SHA-256: `bdb64c7ebca00bf920996e01ceaa71fcaec8c1a8c8b5ac30fbfc481780b17db4` (APK Signature Scheme v2 & v3 verified)
- Android package: `com.displayconsole.viewer` (`minSdk 24`, `targetSdk 34`)

## Publishing Checklist

To publish this release on GitHub:

1. Push `main` to `https://github.com/abazion6-maker/display-console.git`.
2. Create tag `v1.0.0` and attach `android/dist/DisplayViewer-1.0.0.apk` (and Windows release binaries if desired) on GitHub Releases.
3. Future releases only require bumping `version.txt`, `Cargo.toml`, `APP_VERSION` in `src/backend.rs`, and the matching `vX.Y.Z` GitHub release tag.
