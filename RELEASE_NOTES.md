# HKM DISPLAY CONSOLE v1.0.3 — Release Notes

Release date: **2026-12-19** · Version manifest: [`version.txt`](version.txt) · Android APK: [`android/dist/DisplayViewer-1.0.3.apk`](android/dist/DisplayViewer-1.0.3.apk)

## What's New in v1.0.3

- **Option 2 — Native Windows Virtual Display Driver (`driver/`)**:
  - Added an original **UMDF 2 / `IddCx 1.4`** Indirect Display Driver (`HkmVirtualDisplay.dll`, `HkmVirtualDisplay.inf`, `hkmvirtualdisplay.cat`, `HkmVirtualDisplayDev.cer`) that adds 1 to 4 virtual extended monitors directly in **Windows Settings -> System -> Display**.
  - Generates valid 128-byte EDID v1.3 descriptors (`HKM Display 1..4`) with preferred mode and safe fallback modes (`1920x1080`, `1600x900`, `1280x720`, `1024x768` @ 60 Hz), plus a D3D11/DXGI swap-chain frame pump.
  - Built cleanly with MSVC + WDK `10.0.26100.0`, validated with `InfVerif.exe /v /w` (`INF is VALID`), cataloged with `Inf2Cat.exe` (`Errors: None`, `Warnings: None`), and SHA-256 signed with a development certificate (installable in Windows Test Signing mode via `driver/scripts/install_driver.ps1`).
  - Added a **Virtual Display Driver (Extended Screen)** control card on **Dashboard & Control** with driver status, virtual monitor count (`1..4`), resolution preset, **Install / Apply & restart**, **Uninstall**, and **Refresh status** actions.
- **Auto-Download & Auto-Install Updates**:
  - Clicking **Install vX.Y.Z** in the footer now automatically streams `display-console.exe` (and `display-viewer.exe` when present) from GitHub Releases directly to `%TEMP%\hkm-display-console-update\` with a live progress bar and percentage readout.
  - Validates non-empty responses and the Windows PE `MZ` executable header before applying.
  - Automatically writes and launches a detached self-update helper (`apply_hkm_update.cmd`) that waits for the running console PID to exit, backs up existing EXEs (`.bak`), swaps in the newly downloaded binaries, relaunches **HKM DISPLAY CONSOLE**, and cleans up.
  - Falls back to a **Release page** button only if the automated download fails.

## Previous Highlights (v1.0.0–v1.0.2)

- Rebranded **HKM DISPLAY CONSOLE** Cobalt & Midnight Slate Blue UI with custom animations and live **Screen & Viewer Preview** window.
- Dedicated `TCP 29452` / `UDP 29453` ports with automatic free-port fallback (`bind_with_fallback`).
- Per-monitor `FrameBroadcaster`, persistent SQLite WAL database (`monitor_id`, `history`, `walls`), and desktop **Display Viewer** live `S1P`/`S2E` screen switcher.

## Artifacts & Checksums

| Artifact | Size | SHA-256 |
| --- | --- | --- |
| `android/dist/DisplayViewer-1.0.3.apk` | 91,645 bytes | `49E949A9E84BB38CA151DD5A7F3C655393C61BCE32249872C17DF5CFD3AD8C91` |
| `driver/dist/HkmVirtualDisplay.dll` | 32,144 bytes | `3BCB47BE18B3FEC04CEBE2CD37855103F74FD9EF3E3CAB33512F36A98A928244` |
| `driver/dist/hkmvirtualdisplay.cat` | 2,517 bytes | `2CCD02A553B3C20326FB56214D212BD1F620934EFD2837AE7FC2669689DEE136` |
| `HkmVirtualDisplay-1.0.3-win-x64.zip` | 23,688 bytes | `1A5F27306975A14BE6A82AEA02123B51F63D4BC904A3462C32CCDDC8273E1F42` |

- Android signer cert SHA-256: `bdb64c7ebca00bf920996e01ceaa71fcaec8c1a8c8b5ac30fbfc481780b17db4` (APK Signature Scheme v2 & v3 verified)
- Android package: `com.displayconsole.viewer` (`minSdk 24`, `targetSdk 34`, `versionCode 4`)
- Note: `HkmVirtualDisplay.dll` / `.cat` are dev/test-signed (`HkmVirtualDisplayDev.cer`); enable Test Signing (`bcdedit /set testsigning on` + reboot) before running `driver/scripts/install_driver.ps1`.
