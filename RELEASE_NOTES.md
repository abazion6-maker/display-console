# HKM DISPLAY CONSOLE v1.0.2 — Release Notes

Release date: **2026-12-19** · Version manifest: [`version.txt`](version.txt) · Android APK: [`android/dist/DisplayViewer-1.0.2.apk`](android/dist/DisplayViewer-1.0.2.apk)

## What's New in v1.0.2

- **Multi-Monitor Extended Screen Capture**: Upgraded `FrameBroadcaster` to maintain per-monitor JPEG+Base64 frame caches (`HashMap<u32, CachedFrame>`) and added `backend::list_monitors()`, `capture_monitor()`, and `capture_preview_rgba()` so **HKM DISPLAY CONSOLE** can stream any primary or extended monitor instead of always mirroring the primary display.
- **Live Screen & Viewer Preview Window**: Added an off-thread background preview poller (`hkm-preview`) and a **LIVE SCREEN & VIEWER PREVIEW** card right on **Dashboard & Control** showing:
  - Live thumbnail of the selected monitor with resolution and monitor name overlay.
  - Host monitor switcher chips (Primary / Extended) with **Refresh**.
  - Connected viewers mapped to the exact screen each viewer is currently streaming (click any viewer to preview its screen live).
- **Per-Viewer Extended Screen Assignment**: Added a **CAPTURE SCREEN & PREVIEW** panel inside **Devices & Sessions** (`ComboBox`) persisted in SQLite (`clients.monitor_id` + `settings.default_monitor_id`), so different viewers can stream different extended displays simultaneously.
- **Live Screen Switching in Display Viewer**: Extended `display-console-1` backwards-compatibly with `Message::SelectMonitor { monitor_id }`, optional `Hello.monitor_id`, and `Session.monitor_id`/`Session.monitors`. Desktop **Display Viewer** now renders compact `S1P` / `S2E` / ... screen-switcher buttons in the streaming overlay to change screens live without reconnecting.

## Artifacts & Checksums

| Artifact | Size | SHA-256 |
| --- | --- | --- |
| `android/dist/DisplayViewer-1.0.2.apk` | 91,645 bytes | `0312F86BAE5955720D54871718931702487EF7E3687C6A5154CD0A6492B30EB5` |

- Android signer cert SHA-256: `bdb64c7ebca00bf920996e01ceaa71fcaec8c1a8c8b5ac30fbfc481780b17db4` (APK Signature Scheme v2 & v3 verified)
- Android package: `com.displayconsole.viewer` (`minSdk 24`, `targetSdk 34`, `versionCode 3`)
