# Repository status

Snapshot: 2026-12-19 (v1.0.3)

| Part | Status | Evidence / notes |
| --- | --- | --- |
| **HKM DISPLAY CONSOLE** (Rust + `eframe`/`egui`) | Built and verified | `cargo test` (8/8 passed) & `cargo build --release` succeed; dedicated `TCP 29452` / `UDP 29453` with auto-fallback, multi-monitor `FrameBroadcaster`, live **Screen & Viewer Preview**, **Virtual Display Driver** card, and **auto-download/auto-install updater** |
| **Display Viewer** desktop (Rust + `eframe`/`egui`) | Built and verified | `cargo test` (5/5 passed) & `cargo build --release` succeed; live `S1P`/`S2E`/... screen switcher overlay |
| **HkmVirtualDisplay** driver (`driver/`) | Built, validated, dev-signed | UMDF 2.25 / `IddCx 1.4` (`HkmVirtualDisplay.dll` 32,144 B, `HkmVirtualDisplay.inf` passed `InfVerif /v /w`, `hkmvirtualdisplay.cat` passed `Inf2Cat` with 0 errors/warnings, SHA-256 dev-signed; install script ready) |
| Auto-download & auto-install updater | Built and unit-tested | Streams `display-console.exe` (and `display-viewer.exe`) with progress bar, validates PE `MZ` header, launches detached `apply_hkm_update.cmd` to swap EXEs and relaunch (`download_file_and_updater_script_work` passed) |
| Android **Display Viewer** source (`android/`) | Built | Compiles with `javac`, DEX via `d8`, zero third-party dependencies, HKM Blue theme & animations, defaults to `TCP 29452` / `UDP 29453` |
| Android APK | Built and signed | `android/dist/DisplayViewer-1.0.3.apk` (91,645 bytes, SHA-256 `49E949A9E84BB38CA151DD5A7F3C655393C61BCE32249872C17DF5CFD3AD8C91`, `versionCode 4`); `apksigner verify` passes v2/v3 |
| Android protocol client | Verified end-to-end | `ProtocolTest --discover --live "127.0.0.1:29470:"` against `v1.0.3` passed all checks (17 unit checks, UDP discovery, handshake, 3 JPEG frames) |
| Real driver install & physical Android device | **Not yet verified** | Development driver is test-signed (requires Windows Test Signing mode + UAC + reboot to install); no Android handset/emulator was connected |

## Implemented capabilities

- **Option 2 — Native Windows Virtual Display Driver (`driver/`)**: UMDF 2 / `IddCx 1.4` Indirect Display Driver supporting `1..4` virtual monitors with dynamic EDID v1.3 descriptors (`HKM Display 1..4`), preferred mode + safe fallback modes, D3D11/DXGI swap-chain frame pump, elevated `install_driver.ps1` / `uninstall_driver.ps1` scripts (pure SetupAPI, no `devcon` needed), and a **Virtual Display Driver (Extended Screen)** control card on **Dashboard & Control**.
- **Auto-download & auto-install updates**: Checking updates resolves release asset URLs from `version.txt` + GitHub Releases API JSON (`assets[]`), clicking **Install vX.Y.Z** downloads binaries with live percentage progress, checks the PE `MZ` header, swaps EXEs via `apply_hkm_update.cmd` with `.bak` backups, and automatically restarts **HKM DISPLAY CONSOLE**.
- **Option 1 — Multi-monitor extended screen streaming & preview**: `FrameBroadcaster` caches per-monitor frames; **Dashboard & Control** and **Devices & Sessions** display live preview thumbnails and viewer-to-screen mapping; desktop **Display Viewer** includes live `S1P`/`S2E`/... screen-switcher buttons.
- **Conflict-free networking & auto-fallback**: Dedicated `TCP 29452` and `UDP 29453` defaults with `bind_with_fallback()`.
- **HKM Cobalt & Midnight Slate Blue brand theme** across desktop console, desktop viewer, launcher icons, and Android app with custom animations.
- **SQLite persistence (WAL mode)**: `settings`, `walls` (`wall_index` primary key), `clients` (auto-migrated columns including `monitor_id`), and `connection_history`.

## Known limitations

- Production driver loading without Windows Test Signing requires an EV code-signing certificate and Microsoft WHQL/Attestation submission. The included driver package is dev/test-signed (`HkmVirtualDisplayDev.cer`).
- The Android APK does not yet expose an on-phone screen-selector button in `MainActivity.java` (screen selection can be controlled per viewer from the Console's **Devices & Sessions** panel).
- No physical Android handset or emulator was connected during verification; install and touch verification on hardware remain pending.
- The Android APK uses the development signing key in `android/keystore/display-viewer.jks`; replace it with a private release key before app-store distribution.

## Repository remote

`https://github.com/abazion6-maker/display-console.git` (branch `main`, latest release tag `v1.0.3`).
