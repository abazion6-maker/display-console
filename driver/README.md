# HKM Virtual Display Driver (UMDF 2 / IddCx 1.4)

Native Windows Indirect Display Driver (**Option 2**) that adds 1 to 4 virtual extended monitors directly in **Windows Settings -> System -> Display** so **HKM DISPLAY CONSOLE** can stream them without physical dummy plugs or external display drivers.

## Layout

| File | Purpose |
| --- | --- |
| `HkmVirtualDisplay.h` / `.cpp` | UMDF 2 + `IddCx 1.4` driver with dynamic EDID v1.3 generation, configurable monitor count (`1..4`), resolution/refresh presets, and D3D11/DXGI swap-chain frame draining |
| `HkmVirtualDisplay.inf` | Display-class INF (`Root\HkmVirtualDisplay`) using `WUDFRd` + `IndirectKmd` |
| `scripts/build_driver.ps1` | Compiles `HkmVirtualDisplay.dll`, validates `HkmVirtualDisplay.inf` (`InfVerif.exe`), generates `HkmVirtualDisplay.cat` (`Inf2Cat.exe`), and signs outputs (`signtool.exe`) |
| `scripts/install_driver.ps1` | Writes `HKLM\SOFTWARE\HKMDisplayConsole\VirtualDisplay`, trusts the dev cert, installs the driver via `pnputil`, creates `Root\HkmVirtualDisplay` via SetupAPI, and restarts the adapter |
| `scripts/uninstall_driver.ps1` | Removes `Root\HkmVirtualDisplay` and deletes the OEM package from the Windows driver store |
| `dist/` | Built `HkmVirtualDisplay.dll`, `HkmVirtualDisplay.inf`, `HkmVirtualDisplay.cat`, and `HkmVirtualDisplayDev.cer` |

## Prerequisites to Build

- Visual Studio 2022 Build Tools (Desktop C++ x64)
- Windows SDK `10.0.26100.0`
- Windows Driver Kit `10.0.26100.0` (either installed system-wide or via `Microsoft.Windows.WDK.x64` NuGet package passed with `-WdkRoot`)

```powershell
powershell -ExecutionPolicy Bypass -File app\driver\scripts\build_driver.ps1 -WdkRoot "C:\path\to\wdk\c"
```

## Installing (Test-Signed Development Driver)

Because public production signing requires an EV code-signing certificate and Microsoft WHQL/Attestation submission, the included `dist/` package is test-signed with a local development certificate.

1. Open an **elevated PowerShell** prompt and enable Test Signing (once per machine):
   ```powershell
   bcdedit /set testsigning on
   ```
   Reboot Windows after enabling Test Signing.
2. Run the installer (or click **Install / Apply** inside **HKM DISPLAY CONSOLE -> Dashboard & Control -> Virtual Display Driver**):
   ```powershell
   powershell -ExecutionPolicy Bypass -File app\driver\scripts\install_driver.ps1 -MonitorCount 1 -Width 1920 -Height 1080 -Refresh 60
   ```
3. Open **Windows Settings -> System -> Display** and confirm **HKM Display 1** appears as an extended monitor.
4. Click **Refresh** in **HKM DISPLAY CONSOLE**'s **Live Screen & Viewer Preview** panel and assign the virtual screen to any connected **Display Viewer**.

## Uninstalling

```powershell
powershell -ExecutionPolicy Bypass -File app\driver\scripts\uninstall_driver.ps1
```

## Registry Configuration

`HKLM\SOFTWARE\HKMDisplayConsole\VirtualDisplay` (`REG_DWORD` values):

| Value | Range | Default |
| --- | --- | --- |
| `MonitorCount` | `1..4` | `1` |
| `PreferredWidth` | `640..3840` | `1920` |
| `PreferredHeight` | `480..2160` | `1080` |
| `PreferredRefresh` | `30..144` | `60` |
