# Testing log — 2026-12-19 (v1.0.1)

## Rust unit tests & release build

Build invoked with MSVC environment (`vcvars64.bat`) inside `app/`:

| Target | Command | Result |
| --- | --- | --- |
| `display_console` (`src/lib.rs`) | `cargo test` | Pass — `7 passed; 0 failed` (`frame_and_stats_roundtrip`, `password_and_delay_validation_rules`, `sqlite_schema_and_roundtrip_work`, `license_and_wall_scaling_rules`, `parse_update_payload_handles_text_and_github_json`, `update_check_reads_http_version_endpoint`, `bind_with_fallback_skips_occupied_port`) |
| `display-console` (`src/main.rs`) | `cargo test` | Pass — `7 passed; 0 failed` |
| `display-viewer` (`src/viewer_main.rs`) | `cargo test` | Pass — `4 passed; 0 failed` |
| Release binaries | `cargo build --release` | Pass — `display-console.exe`, `display-viewer.exe`, `integration_test.exe` |

## Live TCP integration test (`integration_test.exe`, default port `29452`)

| Check | Result |
| --- | --- |
| Wrong password rejected | Pass |
| Challenge & SHA-256 auth | Pass (`server_name=NISSIMASHER`) |
| Session geometry | Pass (`2736x1824 @ 30 fps`) |
| Real screen-capture JPEG frame | Pass (`seq=1`, `419381 bytes`) |
| `Stats.ack_seq` + `Bye` viewer cleanup | Pass (`INTEGRATION TEST PASSED`) |

## Screenshot verification (`docs/screenshots/`)

| Screenshot | Verified |
| --- | --- |
| `control.png` | HKM Blue v1.0.1 Dashboard & Control on `TCP 29452` / `UDP 29453`, 4 equal-width KPI tiles |
| `connect_viewer.png` | HKM Blue Connect Viewer showing `Sharing ON · Ready for viewers`, `TCP 29452`, `UDP 29453` |
| `tour.png` | Guided tour step modal on HKM Blue backdrop |
| `desktop_viewer.png` | Idle desktop Display Viewer in HKM Blue |
| `desktop_viewer_streaming.png` | Live streaming view over `127.0.0.1:29452` |

## Android APK build

| Check | Command | Result |
| --- | --- | --- |
| Build + zipalign + sign | `powershell -ExecutionPolicy Bypass -File app\android\scripts\build_apk.ps1` | Pass — `app\android\dist\DisplayViewer-1.0.1.apk` (`91,645 bytes`, `versionCode 2`) |
| File SHA-256 | `Get-FileHash -Algorithm SHA256` | `2B2E166ADCE32487B9690CAEE41CEC2A92864661F8EAF1F32F8F353A82ED96C4` |
| Signature | `apksigner verify` | Pass — v2 `true`, v3 `true`, 1 signer, cert SHA-256 `bdb64c7ebca00bf920996e01ceaa71fcaec8c1a8c8b5ac30fbfc481780b17db4` |

## Android protocol client (desktop JVM test)

Command: `java -cp app\android\tools\out ProtocolTest --discover --live "127.0.0.1:29452:"`

| Check | Result |
| --- | --- |
| Unit checks (SHA-256 proof, Base64, JSON, announcement & manual address parsing) | Pass — 17/17 |
| UDP discovery (`--discover`) | Pass — `found HKM Console @ 192.168.0.105 (v1.0.1) at 192.168.0.105:29452` |
| Live handshake stages | Pass — `connecting` (+11 ms) -> `waiting_challenge` (+23 ms) -> `waiting_auth` (+64 ms) -> `session` (+65 ms) |
| Live JPEG frames & RTT | Pass — `seq=7` (419,806 B), `seq=8` (419,806 B, 454 ms RTT), `seq=9` (419,806 B, 355 ms RTT); completed in 1,371 ms |
| Password OFF behaviour | Pass — accepted with wrong/empty password while protection is OFF |
| Summary | `PROTOCOL TEST PASSED` |

## Not run

- On-device Android APK install/UI test (no physical device or emulator connected).
