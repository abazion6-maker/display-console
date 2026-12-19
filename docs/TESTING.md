# Testing log — 2026-12-19 (v1.0.2)

## Rust unit tests & release build

Build invoked with MSVC environment (`vcvars64.bat`) inside `app/`:

| Target | Command | Result |
| --- | --- | --- |
| `display_console` (`src/lib.rs`) | `cargo test` | Pass — `7 passed; 0 failed` (`frame_and_stats_roundtrip` incl. legacy `Hello` & `SelectMonitor`, `password_and_delay_validation_rules`, `sqlite_schema_and_roundtrip_work` incl. `monitor_id`, `license_and_wall_scaling_rules`, `parse_update_payload_handles_text_and_github_json`, `update_check_reads_http_version_endpoint`, `bind_with_fallback_skips_occupied_port`) |
| `display-console` (`src/main.rs`) | `cargo test` | Pass — `7 passed; 0 failed` |
| `display-viewer` (`src/viewer_main.rs`) | `cargo test` | Pass — `4 passed; 0 failed` |
| Release binaries | `cargo build --release` | Pass — `display-console.exe`, `display-viewer.exe`, `integration_test.exe` |

## Live TCP integration test (`integration_test.exe`)

| Check | Result |
| --- | --- |
| Wrong password rejected | Pass |
| Challenge & SHA-256 auth | Pass (`server_name=NISSIMASHER`) |
| Session geometry & monitors | Pass (`2736x1824 @ 30 fps (5 monitor(s))`) |
| Real screen-capture JPEG frame | Pass (`seq=1`, `353058 bytes`) |
| `Stats.ack_seq` + `Bye` viewer cleanup | Pass (`INTEGRATION TEST PASSED`) |

## Screenshot verification (`docs/screenshots/`)

| Screenshot | Verified |
| --- | --- |
| `control.png` | HKM Blue v1.0.2 Dashboard & Control showing live **LIVE SCREEN & VIEWER PREVIEW** thumbnail (`Screen 1 · Primary (2736x1824) · \\.\DISPLAY1`), all 5 host monitor chips (`1 · Primary (2736x1824)`, `2 · Ext (1920x1080)`, `3–5 · Ext (800x600)`), and live auto-fallback toast (`Port 29452 was busy — auto-switched HKM DISPLAY CONSOLE to free port 29453.`) |
| `desktop_viewer_streaming.png` | Live v1.0.2 stream (`2736x1824`, 6 frames, 2.9 MB, 211 ms RTT) showing `S1P` / `S2E` / `S3E` / `S4E` / `S5E` screen-switcher buttons and `Disconnect` overlay |

## Android APK build

| Check | Command | Result |
| --- | --- | --- |
| Build + zipalign + sign | `powershell -ExecutionPolicy Bypass -File app\android\scripts\build_apk.ps1` | Pass — `app\android\dist\DisplayViewer-1.0.2.apk` (`91,645 bytes`, `versionCode 3`) |
| File SHA-256 | `Get-FileHash -Algorithm SHA256` | `0312F86BAE5955720D54871718931702487EF7E3687C6A5154CD0A6492B30EB5` |
| Signature | `apksigner verify` | Pass — v2 `true`, v3 `true`, 1 signer, cert SHA-256 `bdb64c7ebca00bf920996e01ceaa71fcaec8c1a8c8b5ac30fbfc481780b17db4` |

## Android protocol client (desktop JVM test against v1.0.2)

Command: `java -cp app\android\tools\out ProtocolTest --discover --live "127.0.0.1:29460:"`

| Check | Result |
| --- | --- |
| Unit checks (SHA-256 proof, Base64, JSON, announcement & manual address parsing) | Pass — 17/17 |
| UDP discovery (`--discover`) | Pass — found `HKM Console @ 192.168.0.105 (v1.0.1)` at `29452` and `HKM Console @ 192.168.0.105 (v1.0.2)` at `29460` |
| Live handshake stages | Pass — `connecting` (+13 ms) -> `waiting_challenge` (+31 ms) -> `waiting_auth` (+73 ms) -> `session` (+73 ms) |
| Live JPEG frames & RTT | Pass — `seq=9` (487,196 B), `seq=10` (495,737 B, 197 ms RTT), `seq=11` (493,911 B, 197 ms RTT); completed in 681 ms |
| Password OFF behaviour | Pass — accepted with wrong/empty password while protection is OFF |
| Summary | `PROTOCOL TEST PASSED` |

## Not run

- On-device Android APK install/UI test (no physical device or emulator connected).
