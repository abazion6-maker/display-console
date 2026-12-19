param(
    [int]$MonitorCount = 1,
    [int]$Width = 1920,
    [int]$Height = 1080,
    [int]$Refresh = 60,
    [switch]$ConfigureOnly
)

$ErrorActionPreference = "Stop"

# Require Administrator privileges.
$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw "Please run install_driver.ps1 as Administrator."
}

$MonitorCount = [Math]::Max(1, [Math]::Min(4, $MonitorCount))
$Width = [Math]::Max(640, [Math]::Min(3840, $Width))
$Height = [Math]::Max(480, [Math]::Min(2160, $Height))
$Refresh = [Math]::Max(30, [Math]::Min(144, $Refresh))

# Persist HKM Virtual Display configuration in registry.
$regPath = "HKLM:\SOFTWARE\HKMDisplayConsole\VirtualDisplay"
New-Item -Path $regPath -Force | Out-Null
New-ItemProperty -Path $regPath -Name "MonitorCount" -Value $MonitorCount -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $regPath -Name "PreferredWidth" -Value $Width -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $regPath -Name "PreferredHeight" -Value $Height -PropertyType DWord -Force | Out-Null
New-ItemProperty -Path $regPath -Name "PreferredRefresh" -Value $Refresh -PropertyType DWord -Force | Out-Null
Write-Output "Saved config: $MonitorCount monitor(s), ${Width}x${Height} @ ${Refresh} Hz"

$driverDir = Split-Path -Parent $PSScriptRoot
$distDir = Join-Path $driverDir "dist"
$infPath = Join-Path $distDir "HkmVirtualDisplay.inf"
$cerPath = Join-Path $distDir "HkmVirtualDisplayDev.cer"

if (-not $ConfigureOnly) {
    if (-not (Test-Path $infPath)) {
        throw "Driver INF not found at $infPath. Run build_driver.ps1 first."
    }

    if (Test-Path $cerPath) {
        Write-Output "Trusting HKM development certificate..."
        Import-Certificate -FilePath $cerPath -CertStoreLocation "Cert:\LocalMachine\Root" | Out-Null
        Import-Certificate -FilePath $cerPath -CertStoreLocation "Cert:\LocalMachine\TrustedPublisher" | Out-Null
    }

    Write-Output "Installing driver package via pnputil..."
    pnputil /add-driver "$infPath" /install
    if ($LASTEXITCODE -ne 0 -and $LASTEXITCODE -ne 3010 -and $LASTEXITCODE -ne 259) {
        throw "pnputil failed with exit code $LASTEXITCODE. Note: test-signed drivers require Windows Test Signing mode (bcdedit /set testsigning on + reboot)."
    }

    # Ensure root-enumerated virtual display device node exists (pure SetupAPI, no devcon needed).
    $existing = pnputil /enum-devices /hardwareid "Root\HkmVirtualDisplay" 2>$null | Select-String "Instance ID:"
    if (-not $existing) {
        Write-Output "Creating Root\HkmVirtualDisplay device node..."
        Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class HkmRootDevice {
    [StructLayout(LayoutKind.Sequential)]
    public struct SP_DEVINFO_DATA {
        public uint cbSize;
        public Guid ClassGuid;
        public uint DevInst;
        public IntPtr Reserved;
    }

    [DllImport("setupapi.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern IntPtr SetupDiCreateDeviceInfoList(ref Guid ClassGuid, IntPtr hwndParent);

    [DllImport("setupapi.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern bool SetupDiCreateDeviceInfo(IntPtr DeviceInfoSet, string DeviceName, ref Guid ClassGuid, string DeviceDescription, IntPtr hwndParent, uint CreationFlags, ref SP_DEVINFO_DATA DeviceInfoData);

    [DllImport("setupapi.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern bool SetupDiSetDeviceRegistryProperty(IntPtr DeviceInfoSet, ref SP_DEVINFO_DATA DeviceInfoData, uint Property, byte[] PropertyBuffer, uint PropertyBufferSize);

    [DllImport("setupapi.dll", SetLastError = true)]
    public static extern bool SetupDiCallClassInstaller(uint InstallFunction, IntPtr DeviceInfoSet, ref SP_DEVINFO_DATA DeviceInfoData);

    [DllImport("setupapi.dll", SetLastError = true)]
    public static extern bool SetupDiDestroyDeviceInfoList(IntPtr DeviceInfoSet);

    public static void Create(string hwId, string desc) {
        Guid displayClass = new Guid("4d36e968-e325-11ce-bfc1-08002be10318");
        IntPtr set = SetupDiCreateDeviceInfoList(ref displayClass, IntPtr.Zero);
        if (set == new IntPtr(-1)) throw new Exception("SetupDiCreateDeviceInfoList failed: " + Marshal.GetLastWin32Error());
        try {
            var data = new SP_DEVINFO_DATA();
            data.cbSize = (uint)Marshal.SizeOf(data);
            if (!SetupDiCreateDeviceInfo(set, "HkmVirtualDisplay", ref displayClass, desc, IntPtr.Zero, 1, ref data))
                throw new Exception("SetupDiCreateDeviceInfo failed: " + Marshal.GetLastWin32Error());
            byte[] buf = Encoding.Unicode.GetBytes(hwId + "\0\0");
            if (!SetupDiSetDeviceRegistryProperty(set, ref data, 1, buf, (uint)buf.Length))
                throw new Exception("SetupDiSetDeviceRegistryProperty failed: " + Marshal.GetLastWin32Error());
            if (!SetupDiCallClassInstaller(0x19, set, ref data))
                throw new Exception("SetupDiCallClassInstaller(REGISTERDEVICE) failed: " + Marshal.GetLastWin32Error());
        } finally {
            SetupDiDestroyDeviceInfoList(set);
        }
    }
}
"@
        [HkmRootDevice]::Create("Root\HkmVirtualDisplay", "HKM Virtual Display Adapter")
        pnputil /scan-devices | Out-Null
    }
}

# Restart active virtual display instance so registry changes take effect immediately.
$lines = pnputil /enum-devices /hardwareid "Root\HkmVirtualDisplay" 2>$null
foreach ($line in $lines) {
    if ($line -match 'Instance ID:\s*(\S+)') {
        $inst = $Matches[1]
        Write-Output "Restarting $inst..."
        pnputil /restart-device "$inst" | Out-Null
    }
}
Write-Output "HKM Virtual Display configuration applied. Open Windows Display Settings to arrange your extended monitor(s)."
