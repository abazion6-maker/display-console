# Testing log — 2026-12-19 (v1.1.0)

## Unified HKM Icon & System Branding

| Check | Command | Result |
| --- | --- | --- |
| Master icon, ICO, RGBA, mipmaps, TV banner | `python scripts\make_hkm_icon.py` | Pass — visually inspected `assets/hkm_icon.png` (512×512) and `android/docs/tv_banner.png` (`320×180`, balanced margins, `HKM Display Viewer`) |
| Windows EXE icon embedding | `build.rs` + SDK `10.0.26100.0` `rc.exe` | Pass — linked `hkm_app.res` into both `display-console.exe` and `display-viewer.exe` with no warnings |

## Android / Smart TV APK (`v1.1.0`)

| Check | Command | Result |
| --- | --- | --- |
| Build + `classes.jar` + `d8` + `zipalign` + `apksigner` | `powershell -ExecutionPolicy Bypass -File android\scripts\build_apk.ps1` | Pass at v1.1.0 — `android\dist\DisplayViewer-1.1.0.apk` (`268,378 bytes`, `versionCode 6`, `versionName 1.1.0`); signer now retired, do not distribute |
| File SHA-256 | `Get-FileHash -Algorithm SHA256` | `4C462F39D351BC11C9BA0D314C090AF48915AEF15B3EE4E12E785BC250DD3295` |
| Signature | `apksigner verify` | Pass — v2 `true`, v3 `true`, 1 signer, cert SHA-256 `bdb64c7ebca00bf920996e01ceaa71fcaec8c1a8c8b5ac30fbfc481780b17db4` |
| Manifest badging | `aapt2 dump badging` | Pass — `application-label:'HKM Display Viewer'`, `banner='res/drawable-xhdpi-v4/tv_banner.png'`, `launchable-activity`, `leanback-launchable-activity`, `REQUEST_INSTALL_PACKAGES`, optional `leanback`/`touchscreen`/`faketouch`/`wifi` |

## Live Binary Protocol & Latency Benchmark (`ProtocolTest`)

Command: `java -cp android\tools\out ProtocolTest --discover --live "127.0.0.1:29480:"` (run from `android/`)

| Metric | v1.0.4 (JSON + Base64) | v1.1.0 (Binary + Ultra-Low) |
| --- | --- | --- |
| Unit checks | 17/17 pass | 21/21 pass (+4 semver updater checks) |
| Negotiated session | `30 fps` JSON | `fps=60 binary=true audio=false rate=48000 ch=2 profile=ultra_low` (`audio_port=0` in CLI test) |
| First frame size | `555,203 B` (`~740 KB` Base64 wire) | `80,856 B` raw binary |
| Frames 2–3 RTT | `563 ms`, `566 ms` | `10 ms`, `1 ms` |
| Overall | `PROTOCOL TEST PASSED` | `PROTOCOL TEST PASSED` |

## Post-release audit candidate (`v1.1.1`, 2026-12-19)

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Pass (`FMT_EXIT=0`, whole repository) |
| `cargo build --release --offline` | Pass — `display-console.exe` (`10,708,992 B`, SHA-256 `B1F4DC69...`), `display-viewer.exe` (`9,563,648 B`, SHA-256 `DCC0939E...`), 0 warnings |
| `cargo test --offline --locked` | Pass — `13/13` `display_console` (incl. `ecdh_tcp_and_udp_roundtrip_and_replay_rejection`), 0 failed |
| `integration_test.exe` (port `29487`) | Pass — plaintext viewer rejected, wrong password rejected inside E2EE, encrypted challenge/session (`sas=6A53DD`, `encrypted=true`), `77,085 B` JPEG frame, `INTEGRATION TEST PASSED` |
| Signed Android APK build (`apksigner` + `aapt2`) | Pass — `android/dist/DisplayViewer-1.1.1.apk` (`280,528 bytes`, SHA-256 `C5918CF3A57D39D43FE03257955C1C85EC676C2C451F01ADC7A58E2A9BCB6B76`, v2/v3 verified, replacement signer `4C:0A:B3:FD:...:D7:58`, `versionCode='7'`, `versionName='1.1.1'`, `REQUEST_INSTALL_PACKAGES`, Leanback + optional TV features) |
| Live Java-to-Rust E2EE `ProtocolTest` (`127.0.0.1:29488`, protection OFF) | Pass — `21/21` unit checks, UDP discovery (`v1.1.1`), `binary=true encrypted=true sas=EE1393`, 3 encrypted frames (`122,682 B`, `126,033 B`, `125,933 B`, RTT `13–22 ms`), `PROTOCOL TEST PASSED` |
| `git diff --check` | Pass (`DIFF_CHECK_EXIT=0`) |
| Physical Android/TV, acoustic audio & driver checks | Not run — no device or signed production driver available |

## Rust unit tests, integration test & release build

| Target | Command | Result |
| --- | --- | --- |
| `display_console` (`src/lib.rs`) | `cargo test` | Pass — `11 passed; 0 failed` (`0.22s`, incl. `binary_video_and_json_roundtrip`, `audio_packet_roundtrip`, `converts_float_mono_to_48k_stereo_pcm16`) |
| `display-console` (`src/main.rs`) | `cargo test` | Pass — `11 passed; 0 failed` (`0.19s`) |
| `display-viewer` (`src/viewer_main.rs`) | `cargo test` | Pass — `8 passed; 0 failed` (`0.07s`) |
| Release build | `cargo build --release` | Pass — `display-console.exe` (`10,652,672 B`), `display-viewer.exe` (`7,897,088 B`) |
| Legacy JSON integration test | `DISPLAY_CONSOLE_PORT=29481 integration_test.exe` | Pass — `2736x1824 @ 60 fps (5 monitor(s))`, `seq=1`, `89,258 bytes`, `INTEGRATION TEST PASSED` |

## Banned-reference audit

- PowerShell regex scan across `app/`: **0 matches**.

## Not run

- Live installation of `HkmVirtualDisplay.dll` (requires Windows Test Signing + reboot + elevation).
- Physical Android phone / Smart TV install, D-pad, APK auto-update prompt, and acoustic `AudioTrack` / `waveOut` speaker playback checks (no hardware connected).
- Live end-to-end self-update swap against a future version higher than `v1.1.0`.
