# HKM DISPLAY CONSOLE v1.1.1 — Candidate Notes

This is an unreleased local hardening candidate (built and verified locally; not pushed or published). Do not distribute the retired v1.1.0 APK.

## Post-release fixes

- **Transport encryption (`ECDH P-256 + HKDF-SHA256 + AES-256-GCM`)**: implemented across Rust (`src/crypto.rs`, `ring 0.17.14`) and Android/Java (`HkmCrypto.java`). All TCP control/video (`0x03`, strict sequential 96-bit nonces) and UDP audio (`HKME`, 64-packet sliding anti-replay window) are authenticated and encrypted end-to-end. Access-code proofs are channel-bound to both ephemeral public keys, plaintext viewers are rejected by default, and a **6-char SAS code** is displayed for manual MITM verification.
- **Replacement-signed v1.1.1 APK built locally**: `android/dist/DisplayViewer-1.1.1.apk` (`280,528 bytes`, SHA-256 `C5918CF3A57D39D43FE03257955C1C85EC676C2C451F01ADC7A58E2A9BCB6B76`, signer `4C:0A:B3:FD:02:58:75:1A:DB:B1:DB:8F:1D:81:22:20:4A:C4:28:69:34:29:36:87:AA:29:8D:8E:A6:99:D7:58`, v2/v3 verified). Kept gitignored outside source control.
- **Build & formatting hygiene**: switched `main.rs` and `viewer_main.rs` to reuse `display_console::*` (eliminating duplicate-module `dead_code` warnings), removed unused legacy drawables (`bg_logo.xml`, `ic_eye.xml`), formatted the entire Rust repo (`cargo fmt --all -- --check` passes), and enabled whole-repo formatting checks in `.github/workflows/windows.yml`.
- Removed the exposed Android keystore from the current source tree and removed the build script's built-in signing password/key generation. Signing now requires externally stored credentials.
- Added SHA-256 verification and HTTPS redirect checks to desktop and Android auto-updates. Downloads are verified before replacing the destination and partial files are cleaned up.
- Raised newly generated access codes to 16 hexadecimal characters, enabled password protection by default for new profiles, protected stored codes on Windows with DPAPI, and removed the access code from exported settings. Existing saved codes continue to work.
- Bounded viewer connection count and protocol line sizes, and rate-limited failed authentication attempts.
- Disabled audio capture by default, reduced default streaming to 720p/30 fps, gated the dashboard preview to preview pages at 1 fps, bounded the preview queue, lowered idle UI polling to 1 Hz, and started host capture / viewer playback on demand.
- Disabled Android app backups and cleartext HTTP traffic.
- Android TV stream controls now auto-hide after 4.5 seconds; OK/Enter or Menu/Play-Pause reveals them and Back disconnects.
- Labeled the USB interface as simulation-only, corrected repository-root build instructions, and added Windows CI plus security/audit documentation.

## Still open before a public release

- Remove the exposed key/APK from GitHub release assets and purge it from remote Git history; revoke the previously shared GitHub token.
- Publish the v1.1.1 binaries & APK with GitHub release SHA-256 digests. Existing sideload users must uninstall v1.1.0 first.
- Add persistent device identity pinning / QR pairing so users do not need to compare SAS codes manually.
- Verify driver installation, production EV signing, real USB transport, and Android/TV installation, D-pad navigation, and audio playback on physical hardware.
- Declare a repository license.

## Candidate Local Artifacts & Checksums

| Artifact | Size | SHA-256 |
| --- | --- | --- |
| `android/dist/DisplayViewer-1.1.1.apk` | 280,528 bytes | `C5918CF3A57D39D43FE03257955C1C85EC676C2C451F01ADC7A58E2A9BCB6B76` |
| `display-console.exe` | 10,708,992 bytes | `B1F4DC6954CE70249AB099929EA7C4A78C7D9DA56C3D4AF386D1455B31480C71` |
| `display-viewer.exe` | 9,563,648 bytes | `DCC0939E93C25DAF4C032461C39E421F98F85E1A045DC5A675B417FEE82DA50E` |
| `HkmVirtualDisplay-1.0.3-win-x64.zip` | 23,688 bytes | `1A5F27306975A14BE6A82AEA02123B51F63D4BC904A3462C32CCDDC8273E1F42` |

---

# HKM DISPLAY CONSOLE v1.1.0 — Previous Release Notes

Release date: **2026-12-19** · Android / Smart TV APK: v1.1.0 signed with the retired key; do not install or distribute.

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
