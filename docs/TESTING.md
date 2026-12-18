# Testing log — 2026-12-18

## Desktop

| Check | Command | Result |
| --- | --- | --- |
| Build | `cargo build` (in `app/`) | Pass |
| Screenshot mode | `display-console --screenshot shots/check_now.png` | Pass, PNG written and inspected |
| Protocol integration | `integration_test` against Console server | Pass (auth + session + frame) |

## Android APK build

| Check | Command | Result |
| --- | --- | --- |
| Build + sign | `powershell -File scripts\build_apk.ps1 -Sdk <sdk>` | Pass — `dist/DisplayViewer-1.0.0.apk`, 87,550 bytes |
| Signature | `apksigner verify --verbose --print-certs` | Pass — v2 ✓, v3 ✓, 1 signer, cert SHA-256 `bdb64c7e…17db4` |
| Manifest | `aapt2 dump badging` / `dump xmltree` | Pass — package `com.displayconsole.viewer`, version 1.0.0, minSdk 24, targetSdk 34, label "Display Viewer", permissions INTERNET / ACCESS_NETWORK_STATE / ACCESS_WIFI_STATE |
| Contents | zip listing + `dexdump` | Pass — resources, 5 icon densities, `classes.dex` with `MainActivity`, `ViewerClient`, `Json`, `Base64Codec` |

## Android protocol client (desktop JVM test)

| Check | Result |
| --- | --- |
| SHA-256 proof, Base64, JSON round-trip, announcement parsing, address parsing | Pass (17 unit checks) |
| UDP discovery against running Console (`--discover`) | Pass — found `Console @ 192.168.0.105 (v1.0.0)` on the test port |
| Handshake against running Console (`--live`) | Pass — stages connecting → waiting_challenge → waiting_auth → session |
| Frames | Pass — received 3 JPEG frames (SOI marker valid, ~375 KB each) |
| Password OFF behaviour | Pass — connection accepted with blank/wrong password when protection is OFF |

Note: in this environment the Console's screen capture produced frames about every 6–7 seconds
(debug build / desktop capture timing), so the live test waited up to 45 s for 3 frames.
The handshake itself completed in under 200 ms. The Android client sends a stats message after
every frame so the Console's frame loop never waits on its read timeout.

## Not run

- On-device install/launch of the APK (no Android device or emulator attached to the build machine).
- Full `rebuild_check` at the repository root is run by the Craft Anything harness; see `MECHANICS.md` / `mechanics.json` for the mechanics sheet.
