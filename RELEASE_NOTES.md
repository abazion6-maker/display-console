# HKM DISPLAY CONSOLE v1.1.0 — Release Notes

Release date: **2026-12-19** · Version manifest: [`version.txt`](version.txt) · Android / Smart TV APK: [`android/dist/DisplayViewer-1.1.0.apk`](android/dist/DisplayViewer-1.1.0.apk)

## What's New in v1.1.0

- **Ultra-Low-Latency Binary Video Streaming (`binary_frames: true`)**:
  - Modern desktop, Android, and Smart TV viewers automatically negotiate a compact binary envelope (`[0x01][len][json]` for control, `[0x02][len][seq:u64][rtt*100:u32][raw JPEG]` for video), eliminating Base64 encoding/decoding and JSON frame parsing overhead.
  - Added three live-switchable latency profiles (**Ultra-Low 720p · 60 fps**, **Balanced HD 1080p · 60 fps**, and **Sharp Native Full res · 30 fps**) persisted in SQLite and switchable on the fly from both the console and viewers.
  - Added reusable RGB scratch buffers, nearest-neighbor downscaling for 60 fps modes, fast sampled FNV-1a unchanged-frame caching, instant RTT timestamp matching on the `viewer-rx` thread, and Android `RGB_565` bitmap decoding.
  - Measured live loopback result (`ProtocolTest` against `v1.1.0`): payload dropped from **`555,203 B`** (v1.0.4 JSON/Base64) to **`80,643–80,856 B`** (~9× smaller on the wire) and RTT dropped from **`563–566 ms`** to **`1–10 ms`**.
  - Legacy JSON viewers remain 100% backward compatible (`integration_test` passed).
- **Live System Audio Streaming (`WASAPI loopback -> 48 kHz stereo UDP`)**:
  - Pure Windows COM **WASAPI loopback** capture (`src/audio.rs`) streams 5 ms (240-frame, 960 B PCM16) `HKMA`-headed UDP datagrams directly to subscribed viewers (zero extra Rust crates).
  - Desktop **HKM Display Viewer** plays audio through a bounded low-latency `winmm.dll` `waveOut` ring buffer (drops oldest excess instead of building latency); Android / Smart TV plays through `AudioTrack` (`PERFORMANCE_MODE_LOW_LATENCY` on API 26+).
  - Mute/unmute toggles on both **HKM DISPLAY CONSOLE** (**VIDEO LATENCY & LIVE AUDIO** card) and viewer stream overlays.
- **Auto-Update for ALL Viewers (No Manual Reinstallation)**:
  - **Desktop HKM Display Viewer**: auto-checks `version.txt` + GitHub Releases API on launch (and via **Check updates**), downloads `display-viewer.exe` with live progress, verifies PE `MZ` magic, and spawns detached `apply_hkm_viewer_update.cmd` to replace itself and relaunch cleanly.
  - **Android / Smart TV HKM Display Viewer**: auto-checks on launch (plus TV-focusable **Check updates** button), downloads `DisplayViewer-X.Y.Z.apk` to private cache with live progress, verifies ZIP/APK `PK\x03\x04` magic bytes, requests unknown-sources install permission on Android 8+ if needed, and launches the system package installer via a zero-dependency `UpdateFileProvider` (`REQUEST_INSTALL_PACKAGES`).
- **Unified HKM Branding & System Icon Set**:
  - Generated one cohesive dual-display broadcast **HKM** icon (`scripts/make_hkm_icon.py`) and deployed it everywhere: multi-res Windows `.ico` embedded into both `display-console.exe` and `display-viewer.exe` via `build.rs` + `rc.exe`, OS window/taskbar icons (`hkm_icon_64.rgba`), desktop header badges (`hkm_icon_128.rgba`), Android mipmaps (`ic_launcher.png` + `ic_launcher_round.png`), Android header badge (`hkm_brand_mark.png`), and updated `320x180` Android TV Leanback banner (`tv_banner.png`).
  - Renamed viewer branding consistently to **`HKM Display Viewer`** across desktop windows, Android/TV app label, TV banner, and all console UI panels/tour.

## Previous Highlights (v1.0.0–v1.0.4)

- Android / Smart TV Leanback compatibility (`LEANBACK_LAUNCHER`, optional hardware features, D-pad focus rings, sticky immersive fullscreen).
- Option 2 native Windows UMDF 2 / `IddCx 1.4` Virtual Display Driver (`HkmVirtualDisplay.dll`, `.inf`, `.cat`, dev-signed).
- Console auto-download/auto-install self-updater (`apply_hkm_update.cmd`).
- Dedicated `TCP 29452` / `UDP 29453` with automatic free-port fallback, live **Screen & Viewer Preview**, and per-monitor switching.

## Artifacts & Checksums

| Artifact | Size | SHA-256 |
| --- | --- | --- |
| `android/dist/DisplayViewer-1.1.0.apk` | 268,378 bytes | `4C462F39D351BC11C9BA0D314C090AF48915AEF15B3EE4E12E785BC250DD3295` |
| `display-console.exe` | 10,652,672 bytes | `0ED54D910AC8B3DA247B231D6ED27D6EE2737C52F24405564873435F076A7C89` |
| `display-viewer.exe` | 7,897,088 bytes | `AB3C3FF461CC026F0F0F7FA593410DA65CE4184BD4FBA9AC87844D83DBB222C5` |
| `HkmVirtualDisplay-1.0.3-win-x64.zip` | 23,688 bytes | `1A5F27306975A14BE6A82AEA02123B51F63D4BC904A3462C32CCDDC8273E1F42` |

- Android signer cert SHA-256: `bdb64c7ebca00bf920996e01ceaa71fcaec8c1a8c8b5ac30fbfc481780b17db4` (APK Signature Scheme v2 & v3 verified)
- Android package: `com.displayconsole.viewer` (`minSdk 24`, `targetSdk 34`, `versionCode 6`, label `HKM Display Viewer`, `leanback-launchable-activity`, `banner`, `REQUEST_INSTALL_PACKAGES`)
- Note: `HkmVirtualDisplay.dll` / `.cat` are dev/test-signed (`HkmVirtualDisplayDev.cer`); enable Test Signing (`bcdedit /set testsigning on` + reboot) before running `driver/scripts/install_driver.ps1`.
- Note: Physical phone/Smart TV installation, live `AudioTrack` / `waveOut` acoustic testing, and live Windows driver install remain pending on hardware.
