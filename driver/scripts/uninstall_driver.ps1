$ErrorActionPreference = "Stop"

$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw "Please run uninstall_driver.ps1 as Administrator."
}

$lines = pnputil /enum-devices /hardwareid "Root\HkmVirtualDisplay" 2>$null
foreach ($line in $lines) {
    if ($line -match 'Instance ID:\s*(\S+)') {
        $inst = $Matches[1]
        Write-Output "Removing device $inst..."
        pnputil /remove-device "$inst" | Out-Null
    }
}

# Remove driver package from driver store if present.
$drivers = pnputil /enum-drivers 2>$null
$currentOem = ""
foreach ($line in $drivers) {
    if ($line -match 'Published Name\s*:\s*(oem\d+\.inf)') {
        $currentOem = $Matches[1]
    } elseif ($line -match 'HkmVirtualDisplay\.inf' -and $currentOem) {
        Write-Output "Deleting driver package $currentOem..."
        pnputil /delete-driver $currentOem /uninstall /force | Out-Null
        $currentOem = ""
    }
}

Write-Output "HKM Virtual Display Driver removed."
