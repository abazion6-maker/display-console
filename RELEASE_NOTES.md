# HKM DISPLAY CONSOLE v1.0.4 — Release Notes

Release date: **2026-12-19** · Version manifest: [`version.txt`](version.txt) · Android / Smart TV APK: [`android/dist/DisplayViewer-1.0.4.apk`](android/dist/DisplayViewer-1.0.4.apk)

## What's New in v1.0.4 — Android / Smart TV Compatibility

- **Android TV / Leanback Launcher Support**:
  - Added `android.intent.category.LEANBACK_LAUNCHER` so **Display Viewer** appears directly on Android TV / Google TV / Smart TV home screens.
  - Marked `android.software.leanback`, `android.hardware.touchscreen`, `android.hardware.faketouch`, and `android.hardware.wifi` as `required="false"` so one APK installs cleanly on phones, tablets, touchless TV boxes, and Ethernet-connected Smart TVs.
  - Generated and bundled a `320x180` HKM Cobalt Blue Leanback TV banner (`android/app/src/main/res/drawable-xhdpi/tv_banner.png`).
  - Added `keyboard` to `configChanges` so hardware/remote input does not restart the activity.
- **TV Remote & D-Pad Navigation**:
  - Added crisp sky-blue focus borders (`state_focused` selectors) on primary buttons (`btn_accent.xml`, `btn_action.xml`), text inputs (`bg_input.xml`), and discovered console rows (`2dp` `#38BDF8` outline).
  - Automatically focuses **Scan for consoles** on TV devices (`UI_MODE_TYPE_TELEVISION`) and marks `ViewerButton` / `streamImage` focusable.
  - Mapped remote keys during streaming: `DPAD_CENTER` / `ENTER` / `MENU` / `MEDIA_PLAY_PAUSE` toggle the control bar and focus **Disconnect** when visible; `Back` disconnects.
- **Fullscreen Immersive Streaming & UI Polish**:
  - Hides `headerBar` and enables sticky immersive fullscreen flags on the TV/phone while streaming, then restores the header bar cleanly on disconnect, error, or activity close.
  - Fixed a leftover green subtitle color (`#C4E6CC`) in `activity_main.xml` to `@color/text_title` (`#BFDBFE`).

## Included from v1.0.3

- **Option 2 — Native Windows Virtual Display Driver (`driver/`)**: UMDF 2 / `IddCx 1.4` Indirect Display Driver (`HkmVirtualDisplay.dll`, `HkmVirtualDisplay.inf`, `hkmvirtualdisplay.cat`, `HkmVirtualDisplayDev.cer`) creating 1–4 virtual extended monitors directly in **Windows Settings -> System -> Display**, plus the **Virtual Display Driver (Extended Screen)** control card on **Dashboard & Control**.
- **Auto-Download & Auto-Install Updates**: Clicking **Install vX.Y.Z** in the footer automatically streams `display-console.exe` (and `display-viewer.exe` when present) from GitHub Releases with a live progress bar, validates the PE `MZ` header, launches `apply_hkm_update.cmd` to swap EXEs with `.bak` backups, and restarts **HKM DISPLAY CONSOLE**.

## Previous Highlights (v1.0.0–v1.0.2)

- Rebranded **HKM DISPLAY CONSOLE** Cobalt & Midnight Slate Blue UI with custom animations and live **Screen & Viewer Preview** window.
- Dedicated `TCP 29452` / `UDP 29453` ports with automatic free-port fallback (`bind_with_fallback`).
- Per-monitor `FrameBroadcaster`, persistent SQLite WAL database (`monitor_id`, `history`, `walls`), and desktop **Display Viewer** live `S1P`/`S2E`/... screen switcher.

## Artifacts & Checksums

| Artifact | Size | SHA-256 |
| --- | --- | --- |
| `android/dist/DisplayViewer-1.0.4.apk` | 116,305 bytes | `E03E09534E563F6FE6D0836314619FB9DB22CEDBB07D0A4EA98774EADBB9377C` |
| `display-console.exe` | 10,403,328 bytes | `2382C48090E12595DEC9C2278A7A93BDAD51E5FF9D85C85D1D33A21BD2CD8832` |
| `display-viewer.exe` | 6,134,784 bytes | `DCB093B249989C6E215BFF0CE6EEA8DDFB163B7D7D9789DE772A2BB610295658` |
| `driver/dist/HkmVirtualDisplay.dll` | 32,144 bytes | `3BCB47BE18B3FEC04CEBE2CD37855103F74FD9EF3E3CAB33512F36A98A928244` |
| `driver/dist/hkmvirtualdisplay.cat` | 2,517 bytes | `2CCD02A553B3C20326FB56214D212BD1F620934EFD2837AE7FC2669689DEE136` |
| `HkmVirtualDisplay-1.0.3-win-x64.zip` | 23,688 bytes | `1A5F27306975A14BE6A82AEA02123B51F63D4BC904A3462C32CCDDC8273E1F42` |

- Android signer cert SHA-256: `bdb64c7ebca00bf920996e01ceaa71fcaec8c1a8c8b5ac30fbfc481780b17db4` (APK Signature Scheme v2 & v3 verified)
- Android package: `com.displayconsole.viewer` (`minSdk 24`, `targetSdk 34`, `versionCode 5`, `leanback-launchable-activity`, `banner`)
- Note: `HkmVirtualDisplay.dll` / `.cat` are dev/test-signed (`HkmVirtualDisplayDev.cer`); enable Test Signing (`bcdedit /set testsigning on` + reboot) before running `driver/scripts/install_driver.ps1`.
- Note: No physical Android phone or Smart TV was attached during verification; on-device UI/D-pad testing remains pending.
