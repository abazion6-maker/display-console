# Testing log — 2026-12-19

## Rust unit tests & release build

Build invoked with MSVC environment (`vcvars64.bat`) inside `app/`:

| Target | Command | Result |
| --- | --- | --- |
| `display_console` (`src/lib.rs`) | `cargo test` | Pass — `6 passed; 0 failed` (`frame_and_stats_roundtrip`, `password_and_delay_validation_rules`, `sqlite_schema_and_roundtrip_work`, `license_and_wall_scaling_rules`, `parse_update_payload_handles_text_and_github_json`, `update_check_reads_http_version_endpoint`) |
| `display-console` (`src/main.rs`) | `cargo test` | Pass — `6 passed; 0 failed` |
| `display-viewer` (`src/viewer_main.rs`) | `cargo test` | Pass — `3 passed; 0 failed` |
| Release binaries | `cargo build --release` | Pass — `display-console.exe`, `display-viewer.exe`, `integration_test.exe` |

## Live TCP integration test (`integration_test.exe`)

| Check | Result |
| --- | --- |
| Wrong password rejected | Pass |
| Challenge & SHA-256 auth | Pass (`server_name=NISSIMASHER`) |
| Session geometry | Pass (`2736x1824 @ 30 fps`) |
| Real screen-capture JPEG frame | Pass (`seq=1`, `355833 bytes`) |
| `Stats.ack_seq` + `Bye` viewer cleanup | Pass (`INTEGRATION TEST PASSED`) |

## Screenshot verification (`docs/screenshots/`)

| Screenshot | Verified |
| --- | --- |
| `control.png` | Re-captured after KPI 4-column layout fix — HKM Blue header/rail, 4 equal-width KPI tiles, wrapped pairing card, clean toggles |
| `connect_viewer.png` | HKM Blue pairing guide and live link topology diagram |
| `tour.png` | Guided tour step modal on HKM Blue backdrop |
| `desktop_viewer.png` | Idle desktop Display Viewer in HKM Blue |
| `desktop_viewer_streaming.png` | Live streaming view (`2736x1824`, 5 frames, 2.4 MB, 340 ms RTT, Disconnect overlay) |

## Android APK build

| Check | Command | Result |
| --- | --- | --- |
| Launcher icons | `python app\android\scripts\make_icons.py` | Pass (`icons written`, HKM Blue assets) |
| Build + zipalign + sign | `powershell -ExecutionPolicy Bypass -File app\android\scripts\build_apk.ps1` | Pass — `app\android\dist\DisplayViewer-1.0.0.apk` (`91,645 bytes`) |
| File SHA-256 | `Get-FileHash -Algorithm SHA256` | `1C6385CD00A84A2A9A2457D8B463D40D25EC3CF78F69967645317825725DFCB2` |
| Signature | `apksigner verify` | Pass — v2 `true`, v3 `true`, 1 signer, cert SHA-256 `bdb64c7ebca00bf920996e01ceaa71fcaec8c1a8c8b5ac30fbfc481780b17db4` |

## Android protocol client (desktop JVM test)

Command: `java -cp app\android\tools\out ProtocolTest --discover --live "127.0.0.1:28283:"`

| Check | Result |
| --- | --- |
| Unit checks (SHA-256 proof, Base64, JSON, announcement & manual address parsing) | Pass — 17/17 |
| UDP discovery (`--discover`) | Pass — `found HKM Console @ 192.168.0.105 (v1.0.0) at 192.168.0.105:28283` |
| Live handshake stages | Pass — `connecting` (+14 ms) -> `waiting_challenge` (+28 ms) -> `waiting_auth` (+64 ms) -> `session` (+65 ms) |
| Live JPEG frames & RTT | Pass — `seq=1` (490,417 B), `seq=2` (495,668 B, 258 ms RTT), `seq=3` (495,286 B, 285 ms RTT); completed in 830 ms |
| Password OFF behaviour | Pass — accepted with wrong/empty password while protection is OFF |
| Summary | `PROTOCOL TEST PASSED` |

## Not run

- On-device Android APK install/UI test (no physical device or emulator connected).
- Live HTTPS check against GitHub `raw.githubusercontent.com` (blocked in offline test environment; verified against a real local HTTP `TcpListener` endpoint in unit tests).
