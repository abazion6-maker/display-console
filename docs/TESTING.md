# Testing log — 2026-12-19 (v1.0.3)

## Windows Virtual Display Driver (`driver/`)

| Check | Command | Result |
| --- | --- | --- |
| Compile & link (UMDF 2.25 / `IddCx 1.4`) | `build_driver.ps1 -WdkRoot <wdk>` | Pass — `HkmVirtualDisplay.dll` (`32,144 bytes`, SHA-256 `3BCB47BE18B3FEC04CEBE2CD37855103F74FD9EF3E3CAB33512F36A98A928244`) |
| INF validation | `infverif.exe /v /w HkmVirtualDisplay.inf` | Pass — `INF is VALID` |
| Catalog generation | `Inf2Cat.exe /driver:<dist> /os:10_VB_X64,10_NI_X64` | Pass — `Errors: None`, `Warnings: None` (`hkmvirtualdisplay.cat`, `2,517 bytes`) |
| Dev SHA-256 signing | `signtool.exe sign /f ... /fd SHA256` | Pass — signed `HkmVirtualDisplay.dll` and `hkmvirtualdisplay.cat` with `HkmVirtualDisplayDev.cer` (expected untrusted root until installed in Test Signing mode) |
| Release archive | `HkmVirtualDisplay-1.0.3-win-x64.zip` | Pass — `23,688 bytes`, SHA-256 `1A5F27306975A14BE6A82AEA02123B51F63D4BC904A3462C32CCDDC8273E1F42` (contains `driver/dist/*`, `driver/scripts/*`, `driver/README.md`) |

## Rust unit tests & release build

Build invoked with MSVC environment (`vcvars64.bat`) inside `app/`:

| Target | Command | Result |
| --- | --- | --- |
| `display_console` (`src/lib.rs`) | `cargo test` | Pass — `8 passed; 0 failed` (`frame_and_stats_roundtrip`, `password_and_delay_validation_rules`, `sqlite_schema_and_roundtrip_work`, `license_and_wall_scaling_rules`, `parse_update_payload_handles_text_and_github_json`, `update_check_reads_http_version_endpoint`, `download_file_and_updater_script_work`, `bind_with_fallback_skips_occupied_port`) |
| `display-console` (`src/main.rs`) | `cargo test` | Pass — `8 passed; 0 failed` |
| `display-viewer` (`src/viewer_main.rs`) | `cargo test` | Pass — `5 passed; 0 failed` |
| Release binaries | `cargo build --release` | Pass — `display-console.exe`, `display-viewer.exe`, `integration_test.exe` |

## Live TCP integration test (`integration_test.exe`)

| Check | Result |
| --- | --- |
| Wrong password rejected | Pass |
| Challenge & SHA-256 auth | Pass (`server_name=NISSIMASHER`) |
| Session geometry & monitors | Pass (`2736x1824 @ 30 fps (5 monitor(s))`) |
| Real screen-capture JPEG frame | Pass (`seq=1`, `360913 bytes`) |
| `Stats.ack_seq` + `Bye` viewer cleanup | Pass (`INTEGRATION TEST PASSED`) |

## Screenshot verification (`docs/screenshots/`)

| Screenshot | Verified |
| --- | --- |
| `control.png` | Visually inspected at `1080x1100` — HKM Blue `v1.0.3` header, 4 equal-width KPI tiles, live preview thumbnail (`Screen 1 · Primary (2736x1824)`), all 5 monitor chips, pairing card, and security toggles |

## Android APK build

| Check | Command | Result |
| --- | --- | --- |
| Build + zipalign + sign | `powershell -ExecutionPolicy Bypass -File app\android\scripts\build_apk.ps1` | Pass — `app\android\dist\DisplayViewer-1.0.3.apk` (`91,645 bytes`, `versionCode 4`) |
| File SHA-256 | `Get-FileHash -Algorithm SHA256` | `49E949A9E84BB38CA151DD5A7F3C655393C61BCE32249872C17DF5CFD3AD8C91` |
| Signature | `apksigner verify` | Pass — v2 `true`, v3 `true`, 1 signer, cert SHA-256 `bdb64c7ebca00bf920996e01ceaa71fcaec8c1a8c8b5ac30fbfc481780b17db4` |

## Android protocol client (desktop JVM test against v1.0.3)

Command: `java -cp app\android\tools\out ProtocolTest --discover --live "127.0.0.1:29470:"`

| Check | Result |
| --- | --- |
| Unit checks (SHA-256 proof, Base64, JSON, announcement & manual address parsing) | Pass — 17/17 |
| UDP discovery (`--discover`) | Pass — found `HKM Console @ 192.168.0.105 (v1.0.2)` at `29453` and `HKM Console @ 192.168.0.105 (v1.0.3)` at `29470` |
| Live handshake stages | Pass — `connecting` (+42 ms) -> `waiting_challenge` (+72 ms) -> `waiting_auth` (+172 ms) -> `session` (+176 ms) |
| Live JPEG frames & RTT | Pass — `seq=1` (495,769 B), `seq=2` (507,238 B, 668 ms RTT), `seq=3` (507,113 B, 711 ms RTT) |
| Password OFF behaviour | Pass — accepted with wrong/empty password while protection is OFF |
| Summary | `PROTOCOL TEST PASSED` |

## Not run

- Live installation of `HkmVirtualDisplay.dll` (requires Windows Test Signing mode + reboot + elevation).
- On-device Android APK install/UI test (no physical device or emulator connected).
- Live end-to-end self-update swap from GitHub Releases against a future `v1.0.4` build (verified HTTP download, PE header check, and script generation in unit test `download_file_and_updater_script_work`).
