# Driver Console — mechanics extracted from the original

This document records the constants, rules and formulas recovered from the original
`spacedeskConsole.exe` (assembly `spacedeskConsole` 1.1.1800.103, .NET Framework 4.7.1 / WPF,
SHA-256 `654a7e69295615958c5634f35fdffc3dda23f6e96dc6c2775b57c14d8b5a34ff`).

## How the functions were recovered (Deep mode)

* The native Ghidra view of this managed binary exposes only the CLR bootstrapper:
  `_CorExeMain@thunk` / `entry` at **`0x47d542`** (`jmp dword ptr [0x402000]`, 6 bytes;
  `native_function_pseudocode` returns `void entry(void) { _CorExeMain(); }`).
  `native_functions_list` reports total = 1 function.
* `native_strings_find` returned no matches for managed identifiers/UI messages because the
  file stores its .NET user strings as UTF-16 in the `#US` metadata heap (the native string
  scanner only reads ASCII data sections; its 50 hits are in `.rsrc`). `native_bytes_find`
  with `encoding: utf16le` locates the managed strings, e.g. `ConnectionLossDelayMs` at
  `0x428aef` (file offset `0x26cef`, `.text`).
* The real application functions are .NET `MethodDef` entries. `managed_members_list`
  gives each method's metadata token (`0x06……`) and RVA; **virtual address = base image
  `0x400000` + RVA**. Bodies were read with `managed_ilspy_decompile` (ILSpy) and XAML/BAML
  resources with `ilspycmd --resource …baml`. The entries below cite token and/or virtual
  address for every decompiled rule.

The rebuild in `app/` is an **own-design local simulation**: no Windows service, registry
entry or display driver is touched. Its Rust state model mirrors the recovered values and
rules while the layout, wording and branding are reimagined.

---

## 1. Window, layout and palette

| Item | Rule | Source |
| --- | --- | --- |
| Default size | 920 × 700 | `MainWindow.xaml` `Window.Width/Height` |
| Minimum size | 480 × 400 | `MainWindow.xaml` `MinWidth/MinHeight` |
| Border | 2 px `#FF017828`; transparent window with `DropShadowEffect` opacity 0.5, blur 15, color `#FF017828`, shadow depth 7 | `MainWindow.xaml` |
| Background | `#FF031903` at 0.85 opacity | `MainWindow.xaml` `Control.Background` |
| Header | `CanvasHeader` height 72 px, top margin 24, `#FF017828`; collapses to **60 px** when window height < 450. Title `spacedesk Driver Console`, Impact, `#FFB5DCBE`; `VbHeader` width 550 px (if width < 650 → width − 80) | `MainWindow.xaml`; `MainWindow.MainWindow_SizeChanged` 0x060001b7 @ **0x414f7c** |
| Header/dropdown splitter margin | `(0, 96, 0, -1)` normally; `(0, 84, 0, -1)` when window width < 650 | `MainWindow.MainWindow_SizeChanged` 0x060001b7 @ **0x414f7c** |
| Section headers | `#FF36B036`, bold, 15 px, above a 1 px separator `#FF017828` | every `SCRightPanel*.xaml` |
| Secondary label text | `#FFB0B3B1` | `SCRightPanelVideowall.xaml`, `SCRightPanelConnections.xaml` |
| Footer strip | 30 px tall, background `#FF031903`, top border 1 px `#FF017828`; indicator ellipses 10 × 10, initial fill `#FF6CBF82`, stroke `#FF276127`; labels `#FFFDFCFC`; version label `#FFFAFBFA` 13 px | `MainWindow.xaml` `VBFooterLeft`, `SPFooterLeft` |
| Footer indicator colours after update | **LightGreen `#FF90EE90`** when lit, **DimGray `#FF696969`** when dim (`Colors.LightGreen` / `Colors.DimGray`) | `SCUtil.StatusBarSet` 0x06000153 @ **0x410a5c** |
| Navigation minimum width | 200 px (`GRID_WIDTH_MIN = 200.0`) | `SConsole.CONST.GRID_WIDTH_MIN`; `MainWindow.PrivateContentArrange` 0x060001bb @ **0x415354** |
| Left column | XAML `Col0` `Width=".90*"`, `MinWidth="100"`. On splitter drag `Col0.MaxWidth = MainGrid.ActualWidth − 200`; width is applied when `40 < width.Value || ActualWidth − 200 > width.Value` (the literal `40` is **not** a drag-delta minimum; effective minimum comes from `MinWidth=100`). Splitter is 3 px wide, border `#FF017828` | `MainWindow.xaml`; `MainWindow.GSplitter_DragDelta` 0x060001ad @ **0x414a80** |
| Right content frame | width = `MainGrid.ActualWidth − col0 − 5`; height = `MainGrid.ActualHeight − headerHeight − footerHeight − (height < 450 ? 100 : 90)`; if window width < col0 actual width, col0 width becomes `width / 2` | `MainWindow.PrivateContentArrange` 0x060001bb @ **0x415354** |
| Nav root items | `#009431` (`Color.FromRgb(0,148,49)`), Heavy, text 18 px, icon 23 × 26 | `SCTreeView.ItemInitialize` 0x06000107 @ **0x40d930**; `IconCreate` 0x06000108 @ **0x40dacc** |
| Nav sub items | Medium row weight, text 16 px weight 550, icon 17 × 19 | same methods |
| Nav leaf items | 13 px, weight 400; icon 17 × 19 for non-root | same methods |
| Nav metrics | icon margin `(5,5,0,0)`; text has two leading spaces and margin `(-3,4,20,0)`; TreeViewItem padding `(0,2,5,2)`; selected highlight `#FFB2DDBC` with black text; context-menu text 11 px bold DarkGreen | `SCTreeView.IconCreate` **0x40dacc**; `MainWindow.xaml` TreeView resources; `SCTreeView.ContextMenuItemAdd` 0x0600010a @ **0x40dcf4** |
| Initial selection | `LEAF_MAIN_CONTROL` (`CONTROL`), expanded | `SCTreeView.ItemAdd` 0x06000105 @ **0x40d7b8**; `SCTreeViewManager.PrivateTreeNodesInitialize` 0x06000126 @ **0x40ed48** |
| Version footer | `"Version <ver>"`; when local tray version does not contain `1.2.0`: ` + " (Expiry of free version: " + expiry.ToString("MMM dd, yyyy", en-US) + ")"` → `Version … (Expiry of free version: Dec 31, 2027)`; `0.` prefix stripped from file version; on version 1.2 the expiry and the VideoWall footer item are hidden | `MainWindow.StatusBarUpdate` 0x060001a5 @ **0x4144ac**; `VersionLocalGet_` 0x060001c7 @ **0x415a30**; `SCSettings.IsSpacedeskCurrentVersion1_2` 0x060000f8 @ **0x40d1e8** |

The original persists window position/size in `HKCU\SOFTWARE\datronicsoft\spacedeskConsole`
(`LastWindowPositionX/Y`, `LastWindowSizeX/Y`) and restores `(100, 100)` if the saved
position is not on an active screen (`PrivateWindowSettingsPreviousRestore` 0x060001ba @
**0x415228**). Our rebuild keeps the recovered defaults (920 × 700, min 480 × 400) in memory.

## 2. Navigation tree

Order created by `SCTreeViewManager.PrivateTreeNodesInitialize` (0x06000126 @ **0x40ed48**):

1. `CONTROL` (computer icon)
2. `COMMUNICATION INTERFACES` → `LAN Network Adapters`, `USB Cable Driver Android `, `USB Cable Driver iOS ` (constants carry trailing spaces)
3. `CONNECTIONS` → `USB `, `Local Area Network `, `Disconnected (previous)`
4. `VIDEOWALL` → `Video Wall0`, `Video Wall1` (auto-created when missing), each with assigned clients, plus `Unassigned`
5. `DIAGNOSTICS` → `System Information`, `Security Software Products Installed`, `Incompatible Software Products`

Notes:

* `CONST.LEAF_SUB_TROUBLESHOOT = "Troubleshoot"` and `SCTreeViewManager.PrivateOnItemSelect`
  handle it (**0x40e854**), but the decompiled `PrivateTreeNodesInitialize` of this build does
  **not** add a Troubleshoot node to the tree. Our rebuild keeps a Troubleshoot page as an
  own-version addition (see §11–12).
* Dynamic status suffixes (exact concatenations): `VIDEOWALL (ON|OFF)`; `DIAGNOSTICS (ON|OFF)`;
  `LAN Network Adapters (ON|OFF|UNAVAILABLE)`; `USB Cable Driver Android (ON|OFF|UNAVAILABLE)`;
  `USB Cable Driver iOS (ON|OFF|UNAVAILABLE)`; connected groups `USB ( N connected)` and
  `Local Area Network ( N connected)`. VideoWall/CTRL status updates:
  `PrivateVideowallTreeItemStatusUpdate` 0x0600012b @ **0x40f27c**;
  `PrivateDiagnosticsTreeItemStatusUpdate` 0x0600012c @ **0x40f318**;
  `PrivateUpdateNetworkAdapterLeaf` 0x06000128 @ **0x40f0f0**;
  `PrivateAndroidUsbDriverStatusUpdate` 0x06000133 @ **0x40f8d0**;
  `PrivateiOSUsbCableDriverUpdate` 0x06000134 @ **0x40f928**;
  `PrivateTreeviewItemCountConnectedSet` 0x0600012d @ **0x40f3a4**.
* Context menu (`PrivateContextMenuShow` 0x06000136 @ **0x40fa60**): for a client, *Assign to
  Wall<n>* for each existing wall key except its current wall, *Unassign* when assigned,
  *Delete* only when **not** connected; lists with >1 child: *Sort A  Z* / *Sort Z  A*
  (`SCTreeView.Sort` 0x0600010b @ **0x40dde8**, sorts by `Uid`); *Clear All Clients* on
  `Disconnected (previous)` / `Unassigned`; *Clear All Video Walls* on `VIDEOWALL` when walls
  exist. Right-click menu items are valid only when `SCClient.IsValidForContextMenu` passes
  (`SCClient` 0x0600002a @ **0x403c3c**).
* `Delete` key deletes the selected client (`TreeViewItem_KeyDown` 0x06000111 @ **0x40e190**).
* Client tree labels are built by `SCClient.Prepend` (0x06000025 @ **0x403840**):
  `<description> <DeviceTypeString> | [Wall<n> | ---- | ]<id>` when videowall mode is enabled;
  device types: 0 `(Display)`, 3 `(Microphone)`, 4 `(Camera)`, other `(Unidentified)`.
  `ClipPrefix` (0x06000027 @ **0x4039e0**) strips everything up to the last `" | "` or after
  `"Video "`.

## 3. Server header and status

* Server toggle ON/OFF calls `MainMVCController.ServerStopStart` (**0x402a90**), sets
  `IsTogglePending = true` until the service start/stop finishes (`ViewInfoGet` 0x0600000e @
  **0x402a73**).
* `MainWindow.MVCViewUpdate` (0x060001c4 @ **0x4158f4**): while pending → `Server: switching...`,
  progress bar indeterminate, both radio buttons unchecked; else `Server: ON (connected)` when
  `SCSettings.HasClientConnected()` (0x060000f1 @ **0x40cd88**), `Server: ON (idle)` when
  running with no clients, otherwise `Server: OFF`.
* `MainWindow.StatusBarUpdate` (0x060001a5 @ **0x4144ac**) and `SCUtil.StatusBarSet`
  (0x06000153 @ **0x410a5c**):
  * `USB Android: ON/OFF` ← `SCSettings.IsAndroidUsbCableEnabled` (registry `"1"` **and**
    server running; 0x060000ea @ **0x40ca04**).
  * `USB iOS: ON/OFF` ← `SCSettings.IsIosUsbCableEnabled` (registry `"1"` **and** server
    running; 0x060000eb @ **0x40ca74**).
  * `Videowall: ON/OFF` ← `SCSettings.IsVideowallEnabled` (registry `"1"` **and** server
    running, plus `false` when version 1.2; 0x060000f3 @ **0x40cf64**).
  * `Diagnostic: ON/OFF` ← `!pending && SCSettings.IsDiagnosticEnabled()` (**not**
    server-gated; registry `"1"` only; 0x060000f4 @ **0x40cfe0**).
  * Every light is lit only when `!bIsTogglePending` and the respective setting is ON;
    the dot is `LightGreen` lit / `DimGray` dim; label text is set regardless.
  * `Server` dot is lit iff `!pending && server running`.
* The footer version format and 1.2 special cases are in §1.

## 4. Control panel (`SCRightPanelControl`, `SCSettings`)

| Setting | Default | Rule |
| --- | --- | --- |
| Automatic start at boot | ON (automatic) | `Server\ServerStartType`: `0` = automatic, `1` = manual. `SCSettings.IsSpacedeskStartTypeAutomatic` (0x060000ff @ **0x40d544**) returns true when missing or not `"1"`. Toggle runs `sc config spacedeskService start=auto` / `start=demand` and writes 0/1 (`CBServerStartType_Toggle` 0x06000068 @ **0x406334**); requires admin restart prompt. Panel Load reads service `StartType`: `Automatic` → 0 else 1 (`Load` 0x06000062 @ **0x405c98**). |
| Password protection / encryption | OFF | `Service\EncryptionSslEnable`: missing → false, value `"0"` → false, any other value → true (`IsEncryptionEnabled` 0x060000f9 @ **0x40d240**). Toggle stops server, writes `1`/`0` DWORD, restarts server (`EncryptionSwitch_Toggle` 0x0600006a @ **0x406454**). |
| Encryption password | 8 chars | 8 × `random.Next(0, 16).ToString("X")` → uppercase hex `0–9A–F`; persisted as string `Service\EncryptionPassword`; generated on Load when missing/empty (`EncryptionPasswordSet_` 0x0600006d @ **0x406608**; `Load` **0x405c98**). Password box is read-only; `OnPasswordChanged` (0x0600006c @ **0x406558**) regenerates when cleared and restarts the server when changed while running and encryption is checked. |
| Connection loss delay | 45 s | `Service\ConnectionLossDelayMs`. Handler (`TbConnectionLossDelay_KeyDown` 0x06000066 @ **0x406158**): current getter value (default 45); invalid parse → current; `<= -2` → current; `-1` stays `-1`; otherwise stored = **seconds × 1000**. Also writes legacy `ConnectionLossDelay = seconds`. Getter (`ConnectionLossDelayGet` 0x060000fd @ **0x40d404**): missing → writes default; `-1` or `uint.MaxValue` → `-1`; otherwise `ms / 1000` (a non-integer stored string parses to 0 and returns 0). |
| Connection close delay | 0 s | `VideoWallDisconnectDelay` in `spacedesk` settings. Handler (`TbConnectionCloseDelay_KeyDown` 0x06000067 @ **0x406260**): current getter value (default 0); invalid parse or `<= -2` → current; `-1` infinite; otherwise stores **raw seconds** (no ×1000). Getter (`ConnectionCloseDelayGet` 0x060000fe @ **0x40d4a8**): missing → writes default; `-1` or `uint.MaxValue` → `-1`; otherwise raw value. |
| Clear spacedesk Settings | — | Dialog title `Clear spacedesk Settings`, text `This action will delete all spacedesk settings.\nDo you wish to continue?`; clears clients (`SCClientManager.Clear` 0x0600003e @ **0x404a14**), walls (`SCVideowallManager.Clear` 0x0600017f @ **0x41255c**), settings (`SCSettings.Clear` 0x060000fc @ **0x40d368**), deletes `HKLM\SOFTWARE\datronicsoft\spacedesk`, restarts server if any of encryption/LAN/Android USB/iOS USB/VideoWall was enabled and server was running (`BtnClearspacedeskSettings_Click` 0x06000064 @ **0x405fb0**; `SettingsClear_` 0x0600006e @ **0x406664**). After clear: encryption OFF, LAN ON, Android USB OFF, iOS USB OFF, VideoWall OFF, automatic start, new 8-hex password generated on Load. |
| Clear Windows Display Settings | — | Dialog title `Clear All Windows Display Settings`, text `This action will delete all Windows display settings.\nDo you wish to continue?`; deletes `SOFTWARE\datronicsoft\spcdsk\ConnectorsAdapter0`, `…\v3DDK\ConnectorsAdapter0` and `…\v3DDK\Enum`, clears settings, runs `REG DELETE HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers\Connectivity /f` and `…\Configuration /f` (`BtnClearAllDisplaySettings_Click` 0x06000065 @ **0x406078**). |
| Export spacedesk Settings | — | Folder dialog description `Select the location where you want to save the exported registry.`; exports `HKEY_LOCAL_MACHINE\SOFTWARE\datronicsoft` (`BtnExportSettings_Click` 0x06000063 @ **0x405f00**). |

## 5. Communication interfaces

* TCP port: **28252** (`CONST.SPACEDESK_TCP_PORT = "28252"`).
* `SCSettings.IsNetworkConnectionEnabled` (0x060000fa @ **0x40d2a8**) and
  `IsLocalAreaNetworkEnabled` (0x060000ec @ **0x40cae4**): `Service\NetworkConnectionEnabled`;
  missing or any value other than `"0"` → **ON** (default ON).
* `IsAndroidUsbCableEnabled` (0x060000ea @ **0x40ca04**) and
  `IsIosUsbCableEnabled` (0x060000eb @ **0x40ca74**): both require registry value `"1"`
  **and** `IsSpacedeskServerRunning` (`ServiceController.Status == Running`, 0x060000e9 @
  **0x40c9b0**); otherwise false.
* Toggles (enabled only while server running; disabled text/border Gray vs White/Green):
  `LanSwitchToggle` 0x060000a9 @ **0x409ca0**, `USBAndroidToggle` 0x060000ad @ **0x409e88**,
  `USBAppleToggle` 0x060000b1 @ **0x40a080** write `1`/`0` to their service values, start a
  **5-second** progress bar (`ProgressBarStart(0,100,5)` 0x060001a9 @ **0x414728**), and on
  completion (`pbBar_ValueChanged` 0x060000b3 @ **0x40a224**) stop and restart the server.
* Adapter enumeration (`SCNetworkInterface.Enumerate` 0x06000059 @ **0x405798**): takes
  network interfaces in **reverse index order**; for each adapter uses the first
  DNS-eligible IPv4 unicast address. Field naming in the original is swapped relative to
  intuition: `strName = networkInterface.Description`, `strDesc = networkInterface.Name`
  (alias); `speed` is bits/s and displayed as `speed / 1 000 000` Mbps (only divided when
  > 0) (`StringListGet` 0x0600005c @ **0x405988**).
* Adapter detail page (`NetworkInterfaceStatusUpdate_` 0x060000a2 @ **0x40969c**) shows
  `TbNetAdapterName = strName` (description), `Interface Alias = strDesc` (name), type, IP,
  `speed / 1 000 000` + `" Mbps"`, profile, and `Active Connections: N`.
* Network profile: runs `powershell Get-NetConnectionProfile`, reads 7 characters after
  `"NetworkCategory: "` (`NetProfileGet` 0x0600005e @ **0x405b0c**).
* Active TCP connections (`ActiveTCPConnectionUpdate` 0x0600005a @ **0x4058b8**):
  `TcpState.Established` and `LocalEndPoint.ToString().Contains("28252")`.
* VPN check (`IsVPNActive` 0x0600005f @ **0x405b88**): adapter interface type string is
  `Ppp`, `Tunnel` or `53`; info text `VPN: <description>|<ip>`.
* Status messages (`StatusUpdate_` 0x060000b4 @ **0x40a2e0**):
  * Android driver available only when WMI device `spacedesk Android Control` reports
    `ConfigManagerErrorCode == "0"` (`SCWmiQuery.spacedeskDeviceDriverStatueGet` 0x06000191 @
    **0x4139d0**); otherwise text is `spacedesk Android Control: Not Installed!` or
    `spacedesk Android Control: <ErrorCodeToString>`.
  * Samsung conflict when service `ss_conn_service` or `ss_conn_service2` exists; exact
    multi-line warning is `CONST.SP_ANDROID_SAMSUNGUSB_TEXT` (constant, no method).
  * Android informational text `CONST.SP_ANDROID_USBINFO_TEXT`; iOS `CONST.SP_APPLE_USBINFO_TEXT`.
  * Apple availability: installed `AppleInc.iTunes` or `AppleInc.AppleDevices` app package
    and running/non-stopped Apple Mobile Device service/process; messages
    `SP_IOS_USBINFO_SERVICE_TEXT_STOPPED`, `SP_IOS_USBINFO_PROCESS_TEXT_STOPPED`,
    `SP_IOS_USBINFO_TEXT_UNINSTALLED` (`IsAppleServiceAvailable` 0x060000ee @ **0x40cbac**).

## 6. Connections (`SCRightPanelConnections`, `SCClient`, `SCClientManager`)

* Tabs (XAML): `Root Connections`, `Connections active`, `Connections inactive`, `Clients`.
  Tree groups: `USB`, `Local Area Network`, `Disconnected (previous)`.
* Client identity: `LbClientID` = identification uppercase; description as stored.
* Enums (numeric values): `ClientOSType { Unknown=0, WindowsNative=1, WindowsUWP=2,
  Android=3, iOS=4, Undefined=5 }`; `LicenseType { None=0, NonCommercialBasic=1,
  NonCommercialAdvanced=2, BusinessAndroid=3, BusinessWindowsUWP=4, BusinessIOS=5 }`;
  `spacedeskDisconnectType { Client=0, Server=1, ConnectionLoss=2, ConnectionTimeOut=3 }`;
  `spacedeskErrorServer { None=0, GpuNoMemory=1, ReservedUnused=2, InvalidPacket=3,
  EncoderH264InitFailed=4, EncodingH264Failed=5 }`; `spacedeskClientDisconnectReason
  { DisconnectedGracefully=0, DecoderH264InitFailed=1, DecodingH264Failed=2 }`.
* `SCClient.InfoGet` (0x0600003b @ **0x40473c**):
  * **OS label**: if `Undefined > os`, show `"HTML5"` for Unknown, else enum name
    (`WindowsNative`, `WindowsUWP`, `Android`, `iOS`); for `Undefined` itself the label is
    empty. (`OSTypeGet` 0x06000038 @ **0x40458c**; default when missing is `Undefined`.)
  * **License label**: only when `LicensingType` is present: `FREE` if
    `ClientOSType.WindowsNative >= os` (Unknown=0 or WindowsNative=1) **and**
    `LicenseType.None >= license` (None=0); `COMMERCIAL` if license is BusinessAndroid,
    BusinessWindowsUWP or BusinessIOS; otherwise `NON-COMMERCIAL`.
  * **Encoding label** (`EncodingType` registry): `0`→`UNKNOWN`, `1`→`RGB (Compression OFF)`,
    `4`→`Software`, `5`→`Hardware`, other values → empty string.
  * **Connection type**: `IsUSB` → `USB`, else `Network`. `IsUSB` (0x06000037 @ **0x404500**)
    is only true for Android/iOS/Unknown OS and then if the description has fewer than 4
    `.`-separated parts, **or** does not contain `:`, **or** contains `\\?\USB#VID`.
* `SCClient.DisplayModeGet` (0x06000032 @ **0x40414c**):
  * Resolves target ID and adapter LUID from `TargetIdandLuidGet` (0x06000031 @
    **0x404090**); if either is empty returns two spaces `"  "`.
  * Detached → `Detached`.
  * Extended → `Extension` + (`" (Wall mode)"` if assigned to a wall **and**
    `IsVideowallEnabled()`, else `" mode"`); Duplicated → `Duplication` + same suffix.
    In diagnostics mode (`bDiagnostics=true`) the CCD display info is appended after a space.
  * If connected → the computed text; if not connected → the computed text only when an
    extended/duplicated desktop was detected, otherwise `"  "`.
  * `CONST` also defines `MODE_DETACHED="Detached"`, `MODE_VIDEOWALL="Wall mode"`,
    `MODE_DISCONNECTED="Disconnected"`, used as labels elsewhere/constants.
* Disconnect reasons (`SCSettings.spacedeskDisconnectReasonStringGet` 0x060000f5 @
  **0x40d048**): Client → `Disconnected properly`, `Error: Viewer H264 decoder initialization
  failed`, `Error: Viewer H264 decoding failed`; Server → `Disconnected properly`,
  `Error: Render graphics adapter is out of memory`, `Error: Invalid packet received`,
  `Error: H264 encoder initialization failed`, `Error: H264 encoding failed`; ConnectionLoss
  → `Error: Connection Loss`; default/ConnectionTimeOut → `Error: Connection Timed Out`.
* Client detail fields actually shown: OS type, Connection type, License type, Display mode,
  Target ID, Adapter LUID, Encoding type; statistics section = Connection Date (stored string
  or `--`), Connection Time (`connection ongoing` while connected; otherwise `--` or
  `TimeSpan(stop − start)`), Connected at / Disconnected at (registry time formatted
  `hh:mm:ss tt` when not `"0"`), Disconnect Reason (`--` when missing). `ConnectionTimeGet`
  0x0600002e @ **0x403ec4**; `PrivateClientStatisticsUpdate` 0x06000074 @ **0x406b34**.
  Resolution, IP/hostname and bit-rate/frame-rate/latency statistics in our UI are
  own-version additions, not in this original.
* Diagnostic client list (`SCClientManager.DiagConnectionListGet` 0x06000043 @ **0x404d20**):
  header `Connection Count: N\n`; each line
  `   => [USB|Network - <OS> - License:<license>] <description> | <id> (<display mode>)\n`,
  USB clients listed before network clients. A text `(display mode)` is
  `DisplayModeGet(item, true)`.
* `SCClient.IsConnected` (0x06000028 @ **0x403a7c**): for a wall `Wall<n>` true if any client
  with `WallIndex=n` has `ClientConnected == "1"`; for a client: volatile
  `ClientConnected` is non-empty and not `"0"`.
* Delete rules: `SCClientManager.Delete` (0x06000040 @ **0x404b5c**) removes one subkey;
  `DeleteAll` (0x0600003f @ **0x404aa8**) removes only subkeys that are not walls, not
  connected, and parse as a GUID.

## 7. Video wall (`SCRightPanelVideowall`, `SCVideowallManager`, `SCWallRectangle`)

### Walls and assignment

* Wall index valid range **0–100** (`CONST.WALL_INDEX_MAX = 100`). Empty input unassigns.
  Invalid/non-numeric input resets the textbox to the client's current wall and shows the
  red italic hint `*Accepted value: 0 - 100` (`#FFCE4F4F`, 8 px) —
  `SCVideowallManager.Assign` 0x0600017c @ **0x4123b8**;
  `SCRightPanelVideowall.TbWallIndex_KeyDown` 0x060000db @ **0x40bac8**;
  `SCRightPanelVideowall.xaml` `LbWallIndexInfo`.
* Default wall size constant **3840 × 2160** (`CONST.VALUE_DEFAULT_WALL_WIDTH/HEIGHT`).
  Wall width/height registry values are stored per `Wall<n>` key on Enter when
  `int.TryParse` succeeds; invalid input reloads the stored value (`TbWallWidth_KeyDown`
  0x060000d7 @ **0x40b7e8**; `TbWallHeight_KeyDown` 0x060000d8 @ **0x40b8c0**).
* Creative walls `Wall0` and `Wall1` are auto-created by the tree when no wall key exists
  (`SCTreeViewManager.PrivateVideowallConnectionUpdate` 0x0600012e @ **0x40f49c**;
  `PrivateDefaultCreativeWallCreate` 0x0600012f @ **0x40f5bc**).
* **Framerate combo**: actual XAML items are **`60 fps`** and **`30 fps`** (`SelectedIndex=1`
  initially). `SCVideowallManager.m_FPS = {120, 90, 60, 30}` (`.cctor` 0x06000186 @
  **0x412bec**) is declared but never referenced. Save rule:
  `num = (CbWallFPS.SelectedIndex == 0) ? 60 : 30` (`CbWallFPS_SelectionChanged` 0x060000d9
  @ **0x40b998**). Load rule (`WallSettingsUpdate` 0x06000183 @ **0x41277c**): no stored FPS
  → index 0 (60 fps); stored `60` → index 0; any other stored value → index 1 (30 fps).
* Video Wall Mode toggle requires the server running, writes `1`/`0` to both
  `Service\VideoWallEnabled` and `spacedesk\VideoWallEnabled`, shows a **5-second** progress
  bar, then stops/starts the server (`VideowallModeToggle` 0x060000d5 @ **0x40b650**;
  `SCRightPanelVideowall.pbBar_ValueChanged` 0x060000d6 @ **0x40b730**). Version 1.2 hides
  the checkbox.
* Wall status text: `LabelVideoWall = WALL<n>` uppercase; `LabelVideoWallStatus = "-  Connected"`
  or `"-  Disconnected"`; target ID / adapter LUID come from the wall's volatile values
  (`WallSettingsUpdate` **0x41277c**).

### Wall preview drawing (`SCWallRectangle`, `SCWndWallPreview`)

* Preview canvas is 420 × 260, background `#FF1D3225` at 0.3 opacity; default wall rectangle
  344 × 188 (`VALUE_DEFAULT_RECT_WALL_WIDTH/HEIGHT`), positioned at (35, 35), fill
  `#FF102C17`, stroke `#FFFBFDFB`, stroke thickness 2; `WallRectText` 50 px bold Tahoma,
  white at 0.2 opacity (`SCRightPanelVideowall.xaml`, `SCWndWallPreview.xaml`).
* `SCWallRectangle.Adjust` (0x06000188 @ **0x412e58**) first resets width/height to 344/188;
  then if the wall width parses and differs from 3840: `scaled = width * 344 / 3840` and
  `WallRect.Width = (270 <= scaled) ? 270 : scaled`; for height vs 2160:
  `scaled = height * 188 / 2160`, `WallRect.Height = (180 <= scaled) ? 180 : scaled`
  (so the scaled size is **capped** at 270 × 180). Non-parsing input keeps 344/188.
* `DimensionCalculate` (0x06000189 @ **0x412f28**): if either client dimension or wall
  dimension does not parse as int → 0; `ratio = wallDim / clientDim`;
  result = `RectDimension / ratio` (equivalently `clientDim * RectDimension / wallDim`).
* `ClientRectOriginCalculate` (0x0600018b @ **0x413020**): if the registry origin is not
  null → `origin * RectDimension / wallDim`, else 0. In `Draw` (0x06000187 @ **0x412c0c**)
  Canvas left = x-origin + default rectangle's Canvas.Top (35), top = y-origin + default
  rectangle's Canvas.Left (35) — both offsets are 35 in the default layout.
* `ClientRectCreate` (0x0600018a @ **0x412fa4**): fill = green `#008000` when the client is
  connected **and** `IsVideowallEnabled()`, otherwise DimGray; white stroke 1.5 px; opacity
  0.5; ZIndex 0; ClipToBounds true.
* `ClientRectRotate` (0x0600018c @ **0x41307c**): if angle > 0, `RotateTransform(-angle)`.
* Preview label (`SCWndWallPreview.Initialize` 0x06000196 @ **0x413dac**): `" VIDEO WALL<n>"`
  and, when wall width/height exist, appends `" (<width> x <height>)"`; `WallRectText = WALL<n>`.

### Per-client settings

| Setting | Range | Default |
| --- | --- | --- |
| Contrast | −100 … 100 | 0 |
| Brightness | −100 … 100 | 0 |
| Image quality | 1 … 100 | XAML `Value=70`, but `SCVideowallManager.SettingsPerClientUpdate` (**0x4128d0**) sets `Value = 0.0` when `CompressionQuality` is missing, and the Slider minimum 1 clamps it to **1** |
| Flip (mirroring) | checkbox → `MirrorFlip` 0/1 | off |

* Contrast/brightness sliders: XAML `Minimum=-100 Maximum=100` (no explicit Value → 0).
  Quality slider: `Minimum=1 Maximum=100 Value=70` (`SCRightPanelVideowall.xaml`).
* Slider values are written on mouse-up as `(int)Value` when `IsVideowallEnabled`:
  `SliderContrast_ButtonUp` 0x060000e2 @ **0x40c0f0**;
  `SliderBrightness_ButtonUp` 0x060000e3 @ **0x40c1d4**;
  `SliderQuality_ButtonUp` 0x060000e4 @ **0x40c2b8**;
  `CheckBoxFlipped_Toggle` 0x060000e5 @ **0x40c39c**.
* Position/size/rotation fields (OriginX, OriginY, Rotation, Width, Height) accept
  `int.TryParse` on Enter; invalid input reloads the client (`TbOriginX_KeyDown`
  0x060000dc @ **0x40bbe4**; `TbOriginY_KeyDown` **0x40bcd8**; `TbRotationAngle_KeyDown`
  0x060000de @ **0x40bdcc**; `TbDisplayWidth_KeyDown` 0x060000df @ **0x40bec0**;
  `TbDisplayHeight_KeyDown` 0x060000e0 @ **0x40bfb4**). Fields other than wall index are
  enabled only when videowall mode is ON and the client is assigned
  (`SettingsPerClientUpdate` **0x4128d0**).
* Original UI note: `Note: Press Enter key to apply new values.`
* `Distribution / Index` (0/1) and the `quality_name` High/Medium/Low label in our UI are
  own-version additions; they do not exist in the decompiled original.

## 8. Diagnostics (`SCRightPanelDiagnostics`)

* XAML tabs: `Main`, `Info`, `Incompatible`, `Firewall`.
* Toggling `Diagnostic Collection` (`DiagnosticSwitch_Toggle` 0x0600007a @ **0x407100**):
  starts a **5-second** progress bar, writes `DiagnosticEnabled` `1`/`0` immediately, updates
  `Diagnostic status: True/False` and `Runtime Diagnostic Collection Started/Stopped`,
  updates the tree label. `PrivateDiagnosticCollectionStart` (0x06000083 @ **0x407774**)
  starts DebugView + WPP traces + restarts the server when collecting starts; Stop
  (0x06000084 @ **0x407a00**) deletes debug levels, stops traces and kills DebugView. The
  progress-bar completion handler only clears the busy state; it does **not** restart the
  server for diagnostics.
* DebugView paths: executable `C:\Users\Public\Downloads\DebugView\Dbgview.exe`; log
  `C:\Users\Public\Downloads\Debugview.log`; download zip from
  `https://download.sysinternals.com/files/DebugView.zip`; download dir
  `C:\Users\Public\Downloads` (`CONST.SP_PATH_DEBUGVIEW_EXE/LOG`, `URL_SYSINTERNALS_DOWNLAOD_PATH`).
* Refusal messages (exact):
  * Download button (`BtnDownloadDebugView_Click` 0x06000079 @ **0x407054**):
    `Diagnostic mode is ON. \nPlease switch OFF first.` (title `Diagnostics Info`).
  * Save button (`BtnSaveAllDiagInfo_Click` 0x0600007c @ **0x407350**):
    `Diagnostic mode is still ON. \nPlease switch OFF first.` (title `Diagnostics Info`).
* Saving creates `<yyyy-MM-dd-HHmmss>-spacedeskRuntimeDiagnostics` (local time) under the
  selected folder using `mkdir` (`PrivateTargetFolderCreate` 0x06000087 @ **0x407de0**), then
  collects DebugView log, 7 driver ETL logs, `setupapi.dev.log`, up to 3 newest WDF dumps,
  spacedesk crash dumps, newest minidump, `pnputil -e` (`PnpUtilInfo.txt`), `dxdiag`
  (`spacedeskDiag.txt`), `spacedeskSetup.log`, `spacedesklist.xml`, registry export
  `spacedeskregistry.txt`, and appends status/troubleshoot/runtime logs
  (`PrivateSystemLogsCollect` 0x0600008a @ **0x408094**;
  `PrivateSpacedeskLogsCollect` 0x0600008b @ **0x408620**).
* Security software tab (`PrivateFirewallProductsGet` 0x06000081 @ **0x40768c**;
  `SCWmiQuery.SecurityProducts` 0x06000192 @ **0x413adc**): three WMI `root\SecurityCenter2`
  classes `AntivirusProduct`, `FirewallProduct`, `AntiSpywareProduct`; default texts
  `No Third Party Antivirus software detected!`, `No Third Party Firewall software detected!`,
  `No Third Party AntiSpyware software detected!`; each product lists `Product`, `GUID`,
  `Path`; empty sections show `Antivirus Product: 0` etc. and a dashed line.
* Six collection steps (`SCRightPanelDiagnostics.Load` 0x06000078 @ **0x406f2c**):
  1. Download the DebugView.
  2. Check the Diagnostic Collection box.
  3. Reproduce the issue e.g. by connecting the spacedesk Viewer app.
  4. Uncheck the Diagnostic Collection box.
  5. Click "Save All Information" button (this might take a while to finish).
  6. Compress/Zip the folder which contains the logs, then send to spacedesk Support forum.
* System Information: `SCWmiQuery.OperatingSystemInfo` (0x0600018e @ **0x4130f4**) prints
  Machine Name, Operating System, Architecture, Build (Version), Language, SystemDirectory;
  driver info lists spacedesk devices from `Win32_PnPEntity` where Manufacturer is
  `datronicsoft`/`datronicsoft Technology GmbH` (`spacedeskDeviceDriverInfo` 0x0600018f @
  **0x4132dc**).
* Incompatible products page (`SCRightPanelIncompatibleProducts.Load` 0x06000099 @
  **0x408fbc**): message `If this product is enabled/installed on your machine, please
  disable/uninstall it.`; legacy section message `If any of these products are present on
  your machine, please uninstall/remove then reboot.`; products: Nvidia ShadowPlay /
  In-game Overlay / Screen Recording (`nvsphelper64`), CH Product (Joystick and other
  control device drivers, `chdrvr01`), Amyuni USB Mobile Monitor (`usbmmu`, shown running
  only), Samsung USB Driver for Mobile Phones (`ss_conn_service` / `ss_conn_service2`);
  legacy drivers: `lci_proxykmd.sys / lci_proxywddm.sys splashtop`, `MCTDesktopSvr.exe /
  mctkmd.sys / mctkmdldr.sys - MCT`, `FLxHCIv.sys Fresco Logic`; uninstall uses
  `sc stop`/`sc delete` commands and message `Please reboot to apply the changes.`

## 9. Troubleshoot (`SCRightPanelTroubleshoot`)

`TroubleshootResultGet` (0x060000be @ **0x40a7f8**) and `Run` (0x060000bf @ **0x40a89c**)
run checks in this order:

1. Server status: if not running, `Detected: ` + `SCUtil.ServiceStatusCheck("spacedeskService")`
   (e.g. `spacedeskService Status: Stopped \n`).
2. Driver errors (`PrivateDriverStatusCheck` 0x060000c3 @ **0x40aa28**;
   `SCWmiQuery.spacedeskDeviceDriverWithError` 0x06000190 @ **0x413820**): pass →
   `No Error in spacedesk and/or GPU Device/s.\n`; otherwise
   `\nDetected: Error in spacedesk and/or GPU Device/s.\n` + `  => <name>\n        Error - <ErrorCodeToString>\n`
   for devices from datronicsoft/spacedesk or `Display` PNPClass whose status is `Error`.
3. Detached clients (`PrivateDetachedClientCheck` 0x060000c8 @ **0x40ae0c**): pass
   `No Detached clients.\n`; otherwise `Detected: Detached Client/s \nPlease attach it by
   switching to Extend or Duplicate via Windows Display Settings\n` + listed `SCClient.Prepend` lines.
4. Incompatible software (`PrivateIncompatibleSoftwareCheck` 0x060000c4 @ **0x40aa88**):
   checks services `lci_proxykmd`, `lci_proxywddm` (SPLASHTOP), `MCTDesktopSvr`, `mctkmd`,
   `mctkmdldr` (MCT), `FLxHCIv` (FRESCOLOGIC); if none `No Incompatible Driver Software.\n`,
   else `\nDetected: Incompatible Driver Software \n  => …\n`; then process
   `nvsphelper64` → `Detected: Nvidia ShadowPlay/In-game Overlay\n`; service `chdrvr01` →
   `Detected: CH Product installed: …`; `usbmmu` → `Detected: Amyuni USB Mobile Monitor : …`;
   `ss_conn_service` (or `ss_conn_service2`) → `Detected: Samsung USB Driver for Mobile Phones: …`.
5. Active VPN (`PrivateVpnCheck` 0x060000c6 @ **0x40acd4**): no VPN → `No Active VPN.`;
   active → `\nDetected: Active VPN\n In case of network discovery issue, please disable
   this VPN network.\n  => <VPN info>`.
6. Security products (`PrivateSecurityProductCheck` 0x060000c7 @ **0x40ad44**): none →
   `\nNo Firewall/Antivirus`; detected → `\n\nDetected: Firewall/Antivirus software \nIn
   case of network discovery issue, please make sure to add spacedesk in the exception
   list.\n` + product list.
7. Missing binaries (`PrivatespacedeskBinariesCheck` 0x060000c9 @ **0x40aeec**): checks
   `spacedeskServiceTray.exe`, `spacedeskService.exe`, `spacedeskConsole.exe`; drivers
   `spacedeskDriverBus.sys`, `spacedeskDriverAudio.sys`, `spacedeskKtmInputMouse.sys`;
   UMDF `spacedeskDisplayUmode1_0.dll` / `spacedeskDisplayUmode1_4.dll` (build ≥ 18362
   requires 1_4, lower build requires 1_0) and `spacedeskDriverHid.dll`; failure →
   `\nDetected: Missing spacedesk file/s\n  =>…`.

Troubleshooting results are shown in a single wrapping text box (`TbTroubleshootResult`).
The original build has no tree node pointing to this page (see §2); our rebuild keeps it
reachable from the sidebar.

## 10. Expiry

`SCSettings.spacedeskHasExpired` (0x060000f6 @ **0x40d11c**): expired when
`DateTime.Today > new DateTime(2027, 12, 31)` (`CONST.SPACEDESK_EXPIRY_YEAR = 2027`,
`MONTH = 12`, `DAY = 31`). The footer text always renders the date in `en-US` format
`MMM dd, yyyy` → `Dec 31, 2027` (`MainWindow.StatusBarUpdate` **0x4144ac**).

## 11. Rebuild implementation notes (our version)

* Stack: Rust + eframe/egui 0.31, project in `app/`; entry point `app/src/main.rs`.
* Window: default 920 × 700, minimum 480 × 400; header collapses 72 → 60 px under 450 px;
  footer 30 px; footer dots use LightGreen `#90EE90` lit / DimGray `#696969` dim and pending
  gating; diagnostic footer light is not server-gated; nav root colour `#009431`; version
  footer `Version 1.0.0 (Expiry of free version: Dec 31, 2027)`.
* State model (`app/src/model.rs`) uses the recovered rules: connection loss delay stored
  in ms (seconds × 1000, `-1` infinite, invalid/≤ −2 fallback), connection close delay
  stored in **raw seconds** (`-1` infinite, invalid/≤ −2 fallback), 8-char uppercase hex
  password, start type 0/1, encryption non-`"0"` truth rule, LAN default ON, Android/iOS USB
  require value `"1"` + server running, VideoWall requires value `"1"` + server running,
  diagnostics flag non-server-gated and 5-second busy progress with no server restart.
* Video wall: default 3840 × 2160, default preview 344 × 188 capped at **270 × 180**, canvas
  420 × 260, offset 35, assignment 0–100 with `*Accepted value: 0 - 100` hint, FPS combo
  `{60, 30}` with save index 0→60 else 30 and load stored-60→index 0/missing→index 0,
  contrast/brightness −100…100 default 0, quality 1…100 effective default 1, flip 0/1.
* Connections: OS label rules (WindowsNative/WindowsUWP/Android/iOS/HTML5/Undefined empty),
  license FREE/COMMERCIAL/NON-COMMERCIAL rule using OS and license, encoding labels
  0/1/4/5, display mode `Extension mode` / `Extension (Wall mode)` / `Duplication mode` /
  `Duplication (Wall mode)` / `Detached`, diagnostic list format, disconnect reason strings.
* Diagnostics: tabs and flow mirror the original, exact refusal messages
  (`Diagnostic mode is ON. \nPlease switch OFF first.` for downloading DebugView;
  `Diagnostic mode is still ON. \nPlease switch OFF first.` for saving), folder suffix
  `spacedeskRuntimeDiagnostics`, DebugView paths, 6 steps, security default messages and
  incompatible product strings.
* `--screenshot <file.png>`: opens the normal window without activation and always-on-bottom
  on Windows, renders ~120 frames, saves the window image as PNG and exits.
* No Windows service, display driver or registry entry is read or written; exports and
  diagnostic saves only write files in the current working folder when the user clicks those
  buttons.
* This Deep-mode pass used `core_target_open` on `spacedeskConsole.exe`,
  `native_strings_find`/`native_bytes_find`, `native_function_pseudocode` (only the CLR
  thunk `0x47d542` exists natively), `managed_members_list` and `managed_ilspy_decompile` to
  re-read the methods and correct this document and the build: FPS combo corrected from the
  unreferenced `m_FPS` array to the actual two XAML items `60 fps`/`30 fps`; footer dot
  colours (LightGreen/DimGray) and pending gating; diagnostic toggle no longer restarts the
  server and writes state immediately; diagnostic save refusal text corrected; display mode
  `" mode"` suffix; quality effective default; clear-settings defaults (USB/Videowall off,
  new password, Wall0/Wall1); license label OS rule; OS variants/UWP/HTML5.

## 12. Own-version additions (first-run tour + viewer connection guide)

These are our own additions, not recovered from the original binary.

* **First-run tour** (`app/src/panels/tour.rs`): a 6-step guided overlay shown automatically
  on first launch (`tour_done` persisted in `settings`). It previews the matching page behind
  the card (Control, Connect a Viewer, Communication Interfaces, VideoWall, Troubleshoot),
  supports Back/Next/Skip, clickable progress dots, keyboard `Esc`/`Left`/`Right`/`Enter`,
  and is replayed from the header's "Take the tour" button or the Connect a Viewer page.
  `--tour`/`--no-tour`/`--tour-step N` are test helpers.
* **Connect a Viewer page** (`app/src/panels/connect.rs`, nav entry below Control): shows the
  PC's hostname, live IPv4 address, TCP port 28252, discovery UDP port 28253, password state
  (ON = 8-character code required, OFF = not required), copy-details button, an "Open Display
  Viewer on this PC" launcher, 6-step connection instructions, and troubleshooting tips.
  The Control page has a matching quick card.
* **Real viewer link** (`display-viewer` binary, our own `display-console-1` JSON protocol on
  TCP 28252): the console's listener refuses viewers with a clear message while Server is
  OFF, accepts an empty password when password protection/encryption is OFF, and validates
  the 8-character password when it is ON. If port 28252 cannot be bound, the listener error
  is shown on the Connect a Viewer page and the Control card instead of claiming the link is
  ready.
* **Viewer improvements**: manual "Console address" entry (IP or PC name, `127.0.0.1` for
  the same PC), optional password hint, live status/error banner (connecting stages,
  authentication failure, server OFF message), and command-line `--connect <addr>` /
  `--password <pw>` helpers used for end-to-end testing. `DISPLAY_CONSOLE_PORT` overrides the
  TCP port on both apps for local tests when another service already owns 28252 (default
  remains 28252).
* **Other UI additions**: per-device `Distribution / Index` selector, stream statistics
  (bit/s, fps, latency), resolution/IP rows, and the sidebar Troubleshoot page are our own
  design choices; the original's Troubleshoot logic exists in the binary but no tree node is
  created in this version.

## 13. Own-version additions (Android viewer APK)

Our own Android companion for the viewer, not recovered from the original binary.

* **App identity:** package `com.displayconsole.viewer`, label `Display Viewer`, version
  `1.0.0` (versionCode 1), minSdk 24 (Android 7.0), targetSdk 34; permissions INTERNET,
  ACCESS_NETWORK_STATE, ACCESS_WIFI_STATE. Signed APK in
  `android/dist/DisplayViewer-1.0.0.apk` with the self-signed key in
  `android/keystore/display-viewer.jks`.
* **Same link protocol as the desktop viewer**
  (`android/app/src/main/java/com/displayconsole/viewer/ViewerClient.java`): JSON lines over
  TCP 28252 (`display-console-1`), UDP discovery on 28253 reading
  `DISPLAY-CONSOLE v<ver> host=<name> ip=<addr> port=<port>`, proof
  `sha256(salt + password)` as lowercase hex, base64 JPEG frames in `frame` messages. The
  client reports a `stats` message after every frame, matching what the desktop viewer sends
  so the console's between-frame reader returns immediately.
* **Same features as the desktop viewer:** automatic scan + console list, manual address
  (IP, hostname, optional `:port`), optional 8-character password when protection is OFF,
  status banner and header pill, aspect-fit live stream with frames / MB / latency stats,
  Disconnect. Palette values are the same as `src/theme.rs` (own rebuild design, not
  original brand assets).
* **Design choice:** built with the Android framework only (no AndroidX/Gradle dependency in
  the build): `aapt2` + `javac --release 8` + `d8` + `zipalign` + `apksigner`. Build-tools
  35+ is required with JDK 25 because d8 8.2 (build-tools 34) crashes on JDK 25 class
  metadata (`MethodParameters` with an unnamed synthetic parameter).
* **Verified:** APK signature v2/v3, manifest, resources and DEX inspected; protocol client
  passed a live JVM test against the running Console (UDP discovery, handshake, auth, 3 JPEG
  frames). Not yet verified: installation/UI on a physical Android device or emulator.
