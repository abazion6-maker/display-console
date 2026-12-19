# Testing log — 2026-12-19 (v1.0.4)

## Android / Smart TV APK build & manifest verification

| Check | Command | Result |
| --- | --- | --- |
| Icon & TV banner generation | `python app\android\scripts\make_icons.py` | Pass — visually inspected `android/docs/tv_banner.png` (`320x180`, no clipping, centered pill, HKM Cobalt Blue palette) |
| Build + zipalign + sign | `powershell -ExecutionPolicy Bypass -File app\android\scripts\build_apk.ps1` | Pass — `app\android\dist\DisplayViewer-1.0.4.apk` (`116,305 bytes`, `versionCode 5`, `versionName 1.0.4`) |
| File SHA-256 | `Get-FileHash -Algorithm SHA256` | `E03E09534E563F6FE6D0836314619FB9DB22CEDBB07D0A4EA98774EADBB9377C` |
| Signature | `apksigner verify` | Pass — v2 `true`, v3 `true`, 1 signer, cert SHA-256 `bdb64c7ebca00bf920996e01ceaa71fcaec8c1a8c8b5ac30fbfc481780b17db4` |
| TV manifest badging | `aapt2 dump badging app\android\dist\DisplayViewer-1.0.4.apk` | Pass — `package: name='com.displayconsole.viewer' versionCode='5' versionName='1.0.4'`, `banner='res/drawable-xhdpi-v4/tv_banner.png'`, `launchable-activity`, `leanback-launchable-activity`, `uses-feature-not-required`: `android.hardware.faketouch`, `android.hardware.touchscreen`, `android.hardware.wifi`, `android.software.leanback` |

## Android protocol client (desktop JVM test against v1.0.4)

Command: `java -cp app\android\tools\out ProtocolTest --discover --live "127.0.0.1:29475:"` (console launched with temp `HKM_CONSOLE_DATA_DIR`, `DISPLAY_CONSOLE_PORT=29475`, `--no-tour`)

| Check | Result |
| --- | --- |
| Unit checks (SHA-256 proof, Base64, JSON, announcement & manual address parsing) | Pass — 17/17 |
| UDP discovery (`--discover`) | Pass — found `HKM Console @ 192.168.0.105 (v1.0.4)` at `192.168.0.105:29475` and `HKM Console @ 192.168.0.105 (v1.0.2)` at `192.168.0.105:29453` |
| Live handshake stages | Pass — `connecting` (+33 ms) -> `waiting_challenge` (+62 ms) -> `waiting_auth` (+197 ms) -> `session` (+202 ms) |
| Live JPEG frames & RTT | Pass — `seq=1` (555,203 B, rtt=0 ms, +860 ms), `seq=2` (555,566 B, rtt=563 ms, +1434 ms), `seq=3` (558,263 B, rtt=566 ms, +1836 ms) |
| Password OFF behaviour | Pass — accepted with wrong/empty password while protection is OFF |
| Summary | `PROTOCOL TEST PASSED` |

## Rust unit tests & release build (v1.0.4)

Build invoked with MSVC environment (`vcvars64.bat`) inside `app/`:

| Target | Command | Result |
| --- | --- | --- |
| `display_console` (`src/lib.rs`) | `cargo test` | Pass — `8 passed; 0 failed` (`0.20s`) |
| `display-console` (`src/main.rs`) | `cargo test` | Pass — `8 passed; 0 failed` (`0.28s`) |
| `display-viewer` (`src/viewer_main.rs`) | `cargo test` | Pass — `5 passed; 0 failed` (`0.06s`) |
| `integration_test` unit target | `cargo test` | Pass — `0 passed; 0 failed` (`0.00s`) |
| Release binaries | `cargo build --release` | Pass — `Finished release profile [optimized]` |

## Windows Virtual Display Driver (from v1.0.3, unchanged)

| Check | Result |
| --- | --- |
| `HkmVirtualDisplay.dll` | `32,144 bytes`, SHA-256 `3BCB47BE18B3FEC04CEBE2CD37855103F74FD9EF3E3CAB33512F36A98A928244` |
| `infverif.exe /v /w HkmVirtualDisplay.inf` | Pass — `INF is VALID` |
| `Inf2Cat.exe /driver:<dist> /os:10_VB_X64,10_NI_X64` | Pass — `Errors: None`, `Warnings: None` (`hkmvirtualdisplay.cat`, `2,517 bytes`, SHA-256 `2CCD02A553B3C20326FB56214D212BD1F620934EFD2837AE7FC2669689DEE136`) |
| `HkmVirtualDisplay-1.0.3-win-x64.zip` | Verified present — `23,688 bytes`, SHA-256 `1A5F27306975A14BE6A82AEA02123B51F63D4BC904A3462C32CCDDC8273E1F42` |

## Banned-reference audit

- PowerShell regex scan across `app/` (excluding `.git`, `target`, `dist`, `keystore`, `build`, `out`, and binary extensions): **0 matches**.

## Not run

- Live installation of `HkmVirtualDisplay.dll` (requires Windows Test Signing mode + reboot + elevation).
- On-device Android phone, Smart TV, or emulator install/UI/D-pad test (no physical device or emulator connected).
- Live end-to-end self-update swap from GitHub Releases against a future version higher than `v1.0.4`.
