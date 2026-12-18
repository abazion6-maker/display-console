# Driver Console — mechanics extracted from the original

This document records the constants, rules and formulas recovered from the original
`spacedeskConsole.exe` (.NET Framework 4.7.1 / WPF). Every entry cites the type/member it
came from, and — for rules found by decompiling methods in Deep mode (Ghidra + ILSpy) — the
method's ILSpy token and virtual address (base image `0x400000` + RVA, as reported by
`managed_members_list`). `app/mechanics.json` carries the same values in machine-readable form.

The rebuild is an **own-design, local simulation**: no Windows service, registry or
driver is touched. All values below are mirrored in the Rust state model so the rules
behave the same way, while the layout, wording and branding are reimagined.

> The native Ghidra view of this managed binary only exposes the CLR bootstrap
> (`entry` → `_CorExeMain` at `0x47d542`); the application's "functions" are the .NET
> methods listed below, decompiled from IL with ILSpy.

---

## 1. Window, layout and palette

| Item | Rule | Source |
| --- | --- | --- |
| Default size | 920 × 700 | `MainWindow.xaml` `Window.Width/Height` |
| Minimum size | 480 × 400 | `MainWindow.xaml` `MinWidth/MinHeight` |
| Border | 2 px, `#FF017828`, transparent window with drop shadow | `MainWindow.xaml` `BorderBrush/BorderThickness/DropShadowEffect` |
| Background | `#FF031903` at 0.85 opacity | `MainWindow.xaml` `Control.Background` |
| Header | 72 px tall canvas, `#FF017828`; collapses to 60 px when window height < 450 | `MainWindow.xaml` `CanvasHeader`; `MainWindow.xaml.cs` `MainWindow_SizeChanged` |
| Title text | `#FFB5DCBE` on header | `MainWindow.xaml` `LbLeftHeader` |
| Section headers | `#FF36B036`, bold, 15 px, above a 1 px separator `#FF017828` | every `SCRightPanel*.xaml` |
| Secondary label text | `#FFB0B3B1` | `SCRightPanelVideowall.xaml`, `SCRightPanelConnections.xaml` |
| Footer | 30 px strip, top border `#FF017828`; status dots `#FF6CBF82` | `MainWindow.xaml` `VBFooterLeft`, `SPFooterLeft` |
| Navigation minimum width | 200 px (`GRID_WIDTH_MIN`) | `SConsole/CONST.cs` `GRID_WIDTH_MIN`; `MainWindow.xaml.cs` |
| Splitter minimum drag delta | 40 px | `MainWindow.xaml.cs` `GSplitter_DragDelta` |
| Nav root items | `#009431`, Heavy 18 px, icon 23 × 26 | `SCTreeView.cs` `ItemInitialize` |
| Nav sub items | 550 weight 16 px, icon 17 × 19 | `SCTreeView.cs` `ItemInitialize` |
| Nav leaf items | 13 px, regular | `SCTreeView.cs` `ItemInitialize` |
| Initial selection | `LEAF_MAIN_CONTROL` | `SCTreeViewManager.cs` `PrivateTreeNodesInitialize` |
| Version footer | `"Version <ver>"`; older free versions append `"(Expiry of free version: Dec 31, 2027)"` | `MainWindow.xaml.cs` `FooterVersionUpdate`; `CONST.SPACEDESK_EXPIRY_*` |

The original saves window position, size and navigation width in the registry; the
rebuild keeps the same defaults (920 × 700, nav 200 px, splitter minimums) in memory.

## 2. Navigation tree

Order of top-level entries (`SCTreeViewManager.PrivateTreeNodesInitialize`, `CONST.LEAF_*`):

1. `CONTROL` (computer icon)
2. `COMMUNICATION INTERFACES` → `LAN Network Adapters`, `USB Cable Driver Android`, `USB Cable Driver iOS`
3. `CONNECTIONS` → `USB`, `Local Area Network`, `Disconnected (previous)`
4. `VIDEOWALL` → `Video Wall <n>` entries, `Unassigned`
5. `DIAGNOSTICS` → `Incompatible Software Products`, `System Information`, `Security Software Products Installed`, `Troubleshoot`

Right-click / Delete rules (`SCTreeViewManager.cs`): clients can be *Assign to Video
Wall*, *Unassign*, *Delete*; lists support *Delete all*, *Sort A–Z / Z–A*. The `Delete`
key deletes the selected client (`TreeViewItem_KeyDown`).

Decompiled sources (`spacedeskConsole`, ILSpy):
`SCTreeViewManager.PrivateTreeNodesInitialize` @ `0x06000126` / `0x40ed48`;
`PrivateContextMenuShow` @ `0x06000136` / `0x40fa60`;
`TreeViewItem_KeyDown` @ `0x06000111` / `0x40e190`;
`RightClick_ClientAssign` @ `0x06000113` / `0x40e25c`;
`SCTreeView.ItemInitialize` (root color `#009431`, icon 23×26, Heavy 18px; sub items 550-weight 16px icon 17×19; leaf 13px) @ `0x06000107` / `0x40d930`;
`SCTreeView.IconCreate` @ `0x06000108` / `0x40dacc`;
`SCTreeView.Sort` @ `0x0600010b` / `0x40dde8`.

## 3. Server header and status

* Server toggle ON / OFF triggers a short busy state: status bar text cycles through
  `Server: switching...` → `Server: ON (connected)` / `Server: ON (idle)` / `Server: OFF`
  (`MainWindow.xaml.cs` `StatusBarUpdate`).
* `Server: ON (connected)` when at least one client is connected, otherwise
  `Server: ON (idle)`.
* Footer indicators: `USB Android: ON/OFF`, `USB iOS: ON/OFF`,
  `Diagnostic: ON/OFF`, `Videowall: ON/OFF`; dots are `#FF6CBF82` (lit) versus dimmed.
  Each channel lights only when the toggle is set **and** the server is running
  (`SCUtil.StatusBarSet` with `!bIsTogglePending && SCSettings.Is*Enabled()`).

Decompiled sources (`spacedeskConsole.MainWindow`, ILSpy):
`StatusBarUpdate` @ `0x060001a5` / `0x4144ac`;
`MVCViewUpdate` @ `0x060001c4` / `0x4158f4`;
`MainWindow_SizeChanged` (header 72→60 px under 450, splitter margins) @ `0x060001b7` / `0x414f7c`;
`GSplitter_DragDelta` @ `0x060001ad` / `0x414a80`;
`SCUtil.StatusBarSet` (lit `LightGreen` vs `DimGray`) @ `0x06000153` / `0x410a5c`;
`MainMVCController.ServerStopStart` / `ViewInfoGet` @ `0x0600000f` / `0x402a90` and `0x0600000e` / `0x402a73`.

## 4. Control panel (`SCRightPanelControl.xaml(.cs)`)

| Setting | Default | Rule |
| --- | --- | --- |
| Automatic start at boot | ON (automatic) | Registry start type `0` = automatic, `1` = manual (`SCSettings.IsSpacedeskStartTypeAutomatic`) |
| Password protection / encryption | OFF | Toggling stops the server, writes `0`/`1` (`REGISTRY_VALUE_ENCRYPTION_SSL_ENABLED`), restarts it (`EncryptionSwitch_Toggle`) |
| Encryption password | 8 chars | 8 × `random.Next(0, 16).ToString("X")` → uppercase hex `0–9A–F`; `New` regenerates (`EncryptionPasswordSet_`) |
| Connection loss delay | 45 s | Invalid input or value `<= -2` falls back to the current/default (45); `-1` means infinite; seconds are stored as **seconds × 1000 ms**; applied on Enter (`TbConnectionLossDelay_KeyDown`, `SCSettings.ConnectionLossDelayGet`) |
| Connection close delay | 0 s | Invalid input or value `<= -2` falls back to current/default (0); `-1` infinite; **stored as raw seconds** (no ×1000); applied on Enter (`TbConnectionCloseDelay_KeyDown`, `SCSettings.ConnectionCloseDelayGet`) |
| Clear console settings | — | Clears clients, walls and console settings with confirmation (`SettingsClear_`) |
| Clear Windows display settings | — | Confirmation dialog, simulated reset (`BtnClearAllDisplaySettings_Click`) |
| Export console settings | — | Saves settings snapshot (`BtnExportSettings_Click`) |

`SCSettings.ConnectionLossDelayGet(nDefault)`: registry value in ms; `-1` (or
`uint.MaxValue`) → `-1`, otherwise `ms / 1000`; missing value is written as default.
`SCSettings.ConnectionCloseDelayGet(nDefault)`: registry value in raw seconds; `-1` (or
`uint.MaxValue`) → `-1`; missing value is written as default.

Decompiled sources (`spacedeskConsole.SCRightPanelControl`, ILSpy):
`EncryptionPasswordSet_` @ token `0x0600006d` / `0x406608`;
`TbConnectionLossDelay_KeyDown` @ `0x06000066` / `0x406158`;
`TbConnectionCloseDelay_KeyDown` @ `0x06000067` / `0x406260`;
`EncryptionSwitch_Toggle` @ `0x0600006a` / `0x406454`;
`CBServerStartType_Toggle` @ `0x06000068` / `0x406334`.
`SCSettings.ConnectionLossDelayGet` @ `0x060000fd` / `0x40d404`;
`ConnectionCloseDelayGet` @ `0x060000fe` / `0x40d4a8`;
`IsEncryptionEnabled` @ `0x060000f9` / `0x40d240`.

## 5. Communication interfaces (`SCRightPanelCommunicationInterface.xaml(.cs)`)

* TCP port used for device discovery/connections: **28252** (`CONST.SPACEDESK_TCP_PORT`).
* LAN / network connection default: **enabled** (`SCSettings.IsNetworkConnectionEnabled`: missing value ⇒ ON).
* Android USB and iOS USB cable channels are independent switches; each is reported in the footer.
* Network adapters are listed with name, description, IPv4 address, interface type, speed and profile; the original enumerates in reverse (`SCNetworkInterface.Enumerate` loop from `CountGet()-1` down to 0).
* Status texts: `Connected`, `Disconnected`, `Not installed` / `Driver not found` style states, plus a list of active TCP connections (client IP + port).

Decompiled sources (`spacedeskConsole`, ILSpy):
`SCNetworkInterface.Enumerate` @ `0x06000059` / `0x405798`;
`SCNetworkInterface.ActiveTCPConnectionUpdate` (established connections on `28252`) @ `0x0600005a` / `0x4058b8`;
`SCNetworkInterface.StringListGet` (reverse order, speed `÷ 1 000 000` → Mbps) @ `0x0600005c` / `0x405988`;
`SCSettings.IsLocalAreaNetworkEnabled` @ `0x060000ec` / `0x40cae4`;
`SCSettings.IsAndroidUsbCableEnabled` (value "1" **and** server running) @ `0x060000ea` / `0x40ca04`;
`SCSettings.IsIosUsbCableEnabled` @ `0x060000eb` / `0x40ca74`;
`SCRightPanelCommunicationInterface.StatusUpdate_` (driver status messages) @ `0x060000b4` / `0x40a2e0`.

## 6. Connections (`SCRightPanelConnections.xaml(.cs)`, `SCClient.cs`, `SCClientManager.cs`)

* Tabs: `Root Connections`, `Connections active`, `Connections inactive`; tree groups `USB`, `Local Area Network`, `Disconnected (previous)`.
* Client identity: numeric ID shown uppercase; description uppercase; labels for OS type (`WindowsNative`, `WindowsUWP`, `Android`, `iOS`; Unknown → `HTML5`), connection type (`USB` / `Network`), license (`FREE` for a WindowsNative client with `LicenseType.None`, `COMMERCIAL` for BusinessAndroid/WindowsUWP/iOS, otherwise `NON-COMMERCIAL`), display mode (`Extension` / `Duplication` / `Wall mode` / `Detached` / `Disconnected`, with ` (Wall mode)` appended when the client is assigned to a wall and videowall mode is on), resolution, refresh rate, IP/hostname, statistics (bits/s, frames/s, latency).
* Encoding type (`SCClient.InfoGet`): `0` → `UNKNOWN`, `1` → `RGB (Compression OFF)`, `4` → `Software`, `5` → `Hardware`.
* Disconnect reason strings (`SCSettings.spacedeskDisconnectReasonStringGet`):
  * `Disconnected properly`
  * `Error: Viewer H264 decoder initialization failed`
  * `Error: Viewer H264 decoding failed`
  * `Error: Render graphics adapter is out of memory`
  * `Error: Invalid packet received`
  * `Error: H264 encoder initialization failed`
  * `Error: H264 encoding failed`
  * `Error: Connection Loss`
  * `Error: Connection Timed Out`
* Diagnostic client list format (`SCClientManager`):
  `Connection Count: N` then
  `   => [USB/Network - <OS> - License:<license>] <description> | <id> (<display mode>)`.

Decompiled sources (`spacedeskConsole`, ILSpy):
`SCClient.InfoGet` @ `0x0600003b` / `0x40473c`;
`SCClient.DisplayModeGet` @ `0x06000032` / `0x40414c`;
`SCClient.OSTypeGet` @ `0x06000038` / `0x40458c`;
`SCClient.LicenseTypeGet` @ `0x06000039` / `0x4045f0`;
`SCClient.IsUSB` @ `0x06000037` / `0x404500`;
`SCClientManager.DiagConnectionListGet` @ `0x06000043` / `0x404d20`;
`SCSettings.spacedeskDisconnectReasonStringGet` @ `0x060000f5` / `0x40d048`;
`SCRightPanelConnections.ClientInfoUpdate` / `PrivateClientStatisticsUpdate` @ `0x06000073` / `0x406a5c` and `0x06000074` / `0x406b34`.
Enums: `ClientOSType` (Unknown=0, WindowsNative=1, WindowsUWP=2, Android=3, iOS=4, Undefined=5); `LicenseType` (None=0, NonCommercialBasic=1, NonCommercialAdvanced=2, BusinessAndroid=3, BusinessWindowsUWP=4, BusinessIOS=5); `spacedeskDisconnectType` (Client=0, Server=1, ConnectionLoss=2, ConnectionTimeOut=3); `spacedeskClientDisconnectReason` (DisconnectedGracefully=0, DecoderH264InitFailed=1, DecodingH264Failed=2).

## 7. Video wall (`SCRightPanelVideowall.xaml(.cs)`, `SCWallRectangle.cs`, `SCVideowallManager.cs`)

### Walls and assignment

* Wall index valid range **0–100** (`CONST.WALL_INDEX_MAX = 100`). Empty input unassigns; an out-of-range / non-numeric value shows the red italic hint `*Accepted value: 0 - 100` and resets to the previous value (`SCVideowallManager.Assign`).
* Default wall size **3840 × 2160** (`CONST.VALUE_DEFAULT_WALL_WIDTH/HEIGHT`).
* Wall framerate combo items are **120, 90, 60, 30 fps** (`SCVideowallManager.m_FPS`); the save rule maps **index 0 → 60 fps**, any other index → **30 fps** (default when unset is index 0 = 60) — `SCRightPanelVideowall.xaml.cs`: `num = (CbWallFPS.SelectedIndex == 0) ? 60 : 30`.
* A wall shows a status (`Connected` / `Disconnected`) and lists assigned clients sorted by position.

### Wall preview drawing (`SCWallRectangle`)

* Canvas is 420 × 260 with the wall rectangle initially offset (35, 35).
* Wall rectangle starts at **344 × 188** (`VALUE_DEFAULT_RECT_WALL_WIDTH/HEIGHT`).
* Adjust: for a non-default wall width `w`, `scaled = w * 344 / 3840`, **capped at 270**; for height `h`, `scaled = h * 188 / 2160`, **capped at 180** — `WallRect.Width = (270 <= scaled) ? 270 : scaled` (`SCWallRectangle.Adjust`).
* Client rectangle size: `clientDim × rectDim / wallDim` (`DimensionCalculate`).
* Client origin: `origin × rectDim / wallDim` (`ClientRectOriginCalculate`).
* Rotation: when angle > 0, rotate by `-angle` degrees (`ClientRectRotate`).
* Client fill: green `#008000` when connected and video wall mode enabled, otherwise dim gray; white stroke 1.5 px, opacity 0.5 (`ClientRectCreate`).
* Wall fill `#FF102C17`, stroke `#FFFBFDFB` 2 px. Preview label `VIDEO WALL<index>` plus dimensions (`SCWndWallPreview.Initialize`).

### Per-client settings

| Setting | Range | Default |
| --- | --- | --- |
| Contrast | −100 … 100 | 0 |
| Brightness | −100 … 100 | 0 |
| Image quality | 1 … 100 | 70 |
| Flip (mirroring) | checkbox | off |
| Distribution / Index | combobox values `0`, `1` | 0 |

`Note: Press Enter key to apply new values.`

Decompiled sources (`spacedeskConsole`, ILSpy):
`SCWallRectangle.Adjust` @ `0x06000188` / `0x412e58`;
`SCWallRectangle.DimensionCalculate` @ `0x06000189` / `0x412f28`;
`SCWallRectangle.ClientRectCreate` @ `0x0600018a` / `0x412fa4`;
`SCWallRectangle.ClientRectOriginCalculate` @ `0x0600018b` / `0x413020`;
`SCWallRectangle.ClientRectRotate` @ `0x0600018c` / `0x41307c`;
`SCVideowallManager.Assign` @ `0x0600017c` / `0x4123b8` (`.cctor` with `m_FPS = {120,90,60,30}` @ `0x06000186` / `0x412bec`);
`SCRightPanelVideowall.CbWallFPS_SelectionChanged` @ `0x060000d9` / `0x40b998`;
`SCWndWallPreview.Initialize` @ `0x06000196` / `0x413dac`.

## 8. Diagnostics (`SCRightPanelDiagnostics.xaml(.cs)`, `CONST.cs`)

* Toggling diagnostic mode writes `DiagnosticEnabled` `1`/`0`, shows a progress bar for **5 seconds**, then restarts the server.
* DebugView executable path: `C:\Users\Public\Downloads\DebugView\Dbgview.exe`; log file `C:\Users\Public\Downloads\Debugview.log`.
* Saving diagnostics while diagnostic mode is ON refuses with: `Diagnostic mode is ON. \nPlease switch OFF first.`
* Saved folder pattern: `<yyyy-MM-dd-HHmmss->spacedeskRuntimeDiagnostics` (timestamped, containing DebugView log, driver and system logs).
* Security software list has three sections: Antivirus, Firewall, AntiSpyware.
* Diagnostic instructions are presented as **6 steps**.

Decompiled sources (`spacedeskConsole`, ILSpy):
`SCRightPanelDiagnostics.DiagnosticSwitch_Toggle` @ `0x0600007a` / `0x407100`;
`PrivateDiagnosticCollectionStart` @ `0x06000083` / `0x407774`;
`PrivateDiagnosticCollectionStop` @ `0x06000084` / `0x407a00`;
`PrivateTargetFolderCreate` @ `0x06000087` / `0x407de0` (folder name `yyyy-MM-dd-HHmmss-spacedeskRuntimeDiagnostics`);
`PrivateSystemLogsCollect` @ `0x0600008a` / `0x408094`;
`PrivateSpacedeskLogsCollect` @ `0x0600008b` / `0x408620`;
`SCWmiQuery.SecurityProducts` @ `0x06000192` / `0x413adc`;
`SCWmiQuery.OperatingSystemInfo` @ `0x0600018e` / `0x4130f4`;
`SCWmiQuery.spacedeskDeviceDriverInfo` @ `0x0600018f` / `0x4132dc`.

## 9. Troubleshoot (`SCRightPanelTroubleshoot.xaml(.cs)`)

Checks run in order: server status → driver errors → detached clients → incompatible
software (Splashtop, MCT, Frescologic, Nvidia ShadowPlay, CH Product, Amyuni USB, Samsung
USB) → active VPN → firewall/antivirus → missing binaries. Each yields a pass/fail line
with a short explanation.

Decompiled sources (`spacedeskConsole.SCRightPanelTroubleshoot`, ILSpy):
`TroubleshootResultGet` @ `0x060000be` / `0x40a7f8`;
`Run` @ `0x060000bf` / `0x40a89c`;
`PrivateDriverStatusCheck` @ `0x060000c3` / `0x40aa28`;
`PrivateIncompatibleSoftwareCheck` @ `0x060000c4` / `0x40aa88`;
`PrivateVpnCheck` @ `0x060000c6` / `0x40acd4`;
`PrivateSecurityProductCheck` @ `0x060000c7` / `0x40ad44`;
`PrivateDetachedClientCheck` @ `0x060000c8` / `0x40ae0c`;
`PrivatespacedeskBinariesCheck` @ `0x060000c9` / `0x40aeec`.

## 10. Expiry

`SCSettings.spacedeskHasExpired`: expired when today is after **2027-12-31**
(`CONST.SPACEDESK_EXPIRY_YEAR/MONTH/DAY`).

Decompiled source: `SCSettings.spacedeskHasExpired` @ `0x060000f6` / `0x40d11c`;
constants `SPACEDESK_EXPIRY_YEAR = 2027`, `MONTH = 12`, `DAY = 31` in `SConsole.CONST`.

## 11. Rebuild implementation notes (our version)

* Stack: Rust + eframe/egui 0.31, project in `app/`; entry point `app/src/main.rs`.
* Window: default 920 x 700, minimum 480 x 400; header collapses from 72 to 60 px when the window is shorter than 450 px; footer 30 px. Palette values in section 1 are used directly in `app/src/theme.rs`.
* Navigation sidebar default width **272 px** (estimated for readability); the evidenced minimum remains 200 px (`GRID_WIDTH_MIN`). The original's default column width was not captured in the evidence.
* All state is a local simulation (`app/src/model.rs`): server switches with a short switching/restart state, automatic/manual start, encryption password generation (8 uppercase hex chars), connection loss delay in ms and close delay in raw seconds (`-1` infinite, `<= -2` or invalid falls back), LAN/Android USB/iOS USB toggles, demo clients and network adapters, connections filters/tabs and delete rules, video wall 0-100 assignment, default wall 3840 x 2160, framerate combo `{120, 90, 60, 30}` saved as 60/30, per-client position/size/rotation/contrast/brightness/quality/flip/distribution, diagnostics runtime page (tabs: Diagnostic Collection, System Information, Incompatible Products, Security Software) with 5-second collection switch and `<yyyy-MM-dd-HHmmss>-spacedeskRuntimeDiagnostics` save folder, and the 7-step troubleshoot run.
* This turn's Deep-mode pass corrected the build to match the decompiled original: connection **close delay is raw seconds** (not ms), the wall preview rectangle is **capped at 270 x 180** (not a minimum), the wall framerate combo shows the original four items, OS/license/encoding labels follow `SCClient.InfoGet` (`WindowsNative`/`FREE`/`COMMERCIAL`/`NON-COMMERCIAL`/`UNKNOWN`/`RGB (Compression OFF)`/`Software`/`Hardware`), display modes use the original `Extension`/`Duplication`/`Wall mode` strings with a `(Wall mode)` suffix, the diagnostic folder uses the original `spacedeskRuntimeDiagnostics` suffix, and footer lights respect the server-running requirement. Every rule above cites the decompiled method token + address in its section.
* `--screenshot <file.png>`: opens the normal window without activation and always-on-bottom on Windows, renders ~120 frames, saves the window image as PNG and exits; used to capture every page during verification (all pages rendered successfully).
* No Windows service, display driver or registry entry is read or written; Export console settings and Save All Information only write files in the current working folder when the user clicks those buttons.

## 12. Own-version additions (first-run tour + viewer connection guide)

These are our own additions, not recovered from the original binary.

* **First-run tour** (`app/src/panels/tour.rs`): a 6-step guided overlay shown automatically on first launch (`tour_done` persisted in `settings`). It previews the matching page behind the card (Control, Connect a Viewer, Communication Interfaces, VideoWall, Troubleshoot), supports Back/Next/Skip, clickable progress dots, keyboard `Esc`/`Left`/`Right`/`Enter`, and is replayed from the header's "Take the tour" button or the Connect a Viewer page. `--tour`/`--no-tour`/`--tour-step N` are test helpers.
* **Connect a Viewer page** (`app/src/panels/connect.rs`, nav entry below Control): shows the PC's hostname, live IPv4 address, TCP port 28252, discovery UDP port 28253, password state (ON = 8-character code required, OFF = not required), copy-details button, an "Open Display Viewer on this PC" launcher, 6-step connection instructions, and troubleshooting tips. The Control page has a matching quick card.
* **Real viewer link** (`display-viewer` binary, our own `display-console-1` JSON protocol on TCP 28252): the console's listener refuses viewers with a clear message while Server is OFF, accepts an empty password when password protection/encryption is OFF, and validates the 8-character password when it is ON. If port 28252 cannot be bound, the listener error is shown on the Connect a Viewer page and the Control card instead of claiming the link is ready.
* **Viewer improvements**: manual "Console address" entry (IP or PC name, `127.0.0.1` for the same PC), optional password hint, live status/error banner (connecting stages, authentication failure, server OFF message), and command-line `--connect <addr>` / `--password <pw>` helpers used for end-to-end testing. `DISPLAY_CONSOLE_PORT` overrides the TCP port on both apps for local tests when another service already owns 28252 (default remains 28252).
* **Fixed during this pass**: accepted viewer sockets inherited the non-blocking listener mode on Windows (causing the auth handshake to abort with os error 10035/10053); each connection is now switched back to blocking mode before the handshake.

## 13. Own-version additions (Android viewer APK)

Our own Android companion for the viewer, not recovered from the original binary.

* **App identity:** package `com.displayconsole.viewer`, label `Display Viewer`, version `1.0.0` (versionCode 1), minSdk 24 (Android 7.0), targetSdk 34; permissions INTERNET, ACCESS_NETWORK_STATE, ACCESS_WIFI_STATE. Signed APK in `android/dist/DisplayViewer-1.0.0.apk` with the self-signed key in `android/keystore/display-viewer.jks`.
* **Same link protocol as the desktop viewer** (`android/app/src/main/java/com/displayconsole/viewer/ViewerClient.java`): JSON lines over TCP 28252 (`display-console-1`), UDP discovery on 28253 reading `DISPLAY-CONSOLE v<ver> host=<name> ip=<addr> port=<port>`, proof `sha256(salt + password)` as lowercase hex, base64 JPEG frames in `frame` messages. The client reports a `stats` message after every frame, matching what the desktop viewer sends so the console's between-frame reader returns immediately.
* **Same features as the desktop viewer:** automatic scan + console list, manual address (IP, hostname, optional `:port`), optional 8-character password when protection is OFF, status banner and header pill, aspect-fit live stream with frames / MB / latency stats, Disconnect. Palette values are the same as `src/theme.rs` (own rebuild design, not original brand assets).
* **Design choice:** built with the Android framework only (no AndroidX/Gradle dependency in the build): `aapt2` + `javac --release 8` + `d8` + `zipalign` + `apksigner`. Build-tools 35+ is required with JDK 25 because d8 8.2 (build-tools 34) crashes on JDK 25 class metadata (`MethodParameters` with an unnamed synthetic parameter).
* **Verified:** APK signature v2/v3, manifest, resources and DEX inspected; protocol client passed a live JVM test against the running Console (UDP discovery, handshake, auth, 3 JPEG frames). Not yet verified: installation/UI on a physical Android device or emulator.
