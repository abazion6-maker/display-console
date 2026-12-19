param(
    [string]$WdkRoot = "",
    [string]$Config = "Release",
    [switch]$SkipSign
)

$ErrorActionPreference = "Stop"
$driverDir = Split-Path -Parent $PSScriptRoot
$outDir = Join-Path $driverDir "dist"
$objDir = Join-Path $driverDir "build"
New-Item -ItemType Directory -Force -Path $outDir, $objDir | Out-Null

# Locate WDK headers/libs (explicit param, env var, Program Files, or NuGet cache).
if (-not $WdkRoot) { $WdkRoot = $env:WDK_ROOT }
if (-not $WdkRoot) {
    $candidates = @(
        "C:\Program Files (x86)\Windows Kits\10",
        "$env:USERPROFILE\.nuget\packages\microsoft.windows.wdk.x64\10.0.26100.6584\c"
    )
    foreach ($c in $candidates) {
        if (Test-Path (Join-Path $c "Include\10.0.26100.0\um\iddcx\1.4\IddCx.h")) {
            $WdkRoot = $c
            break
        }
    }
}
if (-not $WdkRoot -or -not (Test-Path (Join-Path $WdkRoot "Include\10.0.26100.0\um\iddcx\1.4\IddCx.h"))) {
    throw "WDK 10.0.26100.0 (IddCx 1.4) not found. Install Microsoft.Windows.WDK.x64 or pass -WdkRoot <path>."
}

$sdkRoot = "C:\Program Files (x86)\Windows Kits\10"
$sdkVer = "10.0.26100.0"
$umdfVer = "2.25"
$iddVer = "1.4"

$vcvars = "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
if (-not (Test-Path $vcvars)) {
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    if (Test-Path $vswhere) {
        $vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        $vcvars = Join-Path $vsPath "VC\Auxiliary\Build\vcvars64.bat"
    }
}
if (-not (Test-Path $vcvars)) {
    throw "MSVC vcvars64.bat not found."
}

$cpp = Join-Path $driverDir "HkmVirtualDisplay.cpp"
$obj = Join-Path $objDir "HkmVirtualDisplay.obj"
$dll = Join-Path $outDir "HkmVirtualDisplay.dll"
$infSrc = Join-Path $driverDir "HkmVirtualDisplay.inf"
$infDst = Join-Path $outDir "HkmVirtualDisplay.inf"

Write-Output "==> Compiling HkmVirtualDisplay.dll (UMDF $umdfVer / IddCx $iddVer)"
$incArgs = @(
    "/I`"$driverDir`"",
    "/I`"$WdkRoot\Include\wdf\umdf\$umdfVer`"",
    "/I`"$WdkRoot\Include\$sdkVer\um\iddcx\$iddVer`"",
    "/I`"$WdkRoot\Include\$sdkVer\um`"",
    "/I`"$WdkRoot\Include\$sdkVer\shared`"",
    "/I`"$sdkRoot\Include\$sdkVer\um`"",
    "/I`"$sdkRoot\Include\$sdkVer\shared`""
) -join " "

$libPaths = @(
    "/LIBPATH:`"$WdkRoot\Lib\wdf\umdf\x64\$umdfVer`"",
    "/LIBPATH:`"$WdkRoot\Lib\$sdkVer\um\x64\iddcx\$iddVer`"",
    "/LIBPATH:`"$WdkRoot\Lib\$sdkVer\um\x64`"",
    "/LIBPATH:`"$sdkRoot\Lib\$sdkVer\um\x64`""
) -join " "

$compileCmd = "`"$vcvars`" >nul && cl.exe /nologo /std:c++17 /O2 /W4 /EHsc /MD /DUNICODE /D_UNICODE /DWIN32_LEAN_AND_MEAN /DNOMINMAX /DUMDF_VERSION_MAJOR=2 /DUMDF_VERSION_MINOR=25 /DIDDCX_VERSION_MAJOR=1 /DIDDCX_VERSION_MINOR=4 /c $incArgs `"$cpp`" /Fo`"$obj`""
$linkCmd = "`"$vcvars`" >nul && link.exe /nologo /DLL /OUT:`"$dll`" /IMPLIB:`"$objDir\HkmVirtualDisplay.lib`" /SUBSYSTEM:WINDOWS /NODEFAULTLIB:kernel32.lib /EXPORT:FxDriverEntryUm,PRIVATE $libPaths `"$obj`" WdfDriverStubUm.lib iddcxstub.lib ntdll.lib mincore.lib d3d11.lib dxgi.lib advapi32.lib kernel32.lib"

cmd.exe /c $compileCmd
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cmd.exe /c $linkCmd
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Copy-Item -Force $infSrc $infDst

$infVerif = Join-Path $WdkRoot "tools\$sdkVer\x64\infverif.exe"
if (Test-Path $infVerif) {
    Write-Output "==> Validating INF (InfVerif)"
    & $infVerif /v /w $infDst
    if ($LASTEXITCODE -ne 0) {
        Write-Warning "InfVerif exited with code $LASTEXITCODE"
        exit $LASTEXITCODE
    }
}

$inf2Cat = Join-Path $WdkRoot "bin\$sdkVer\x86\Inf2Cat.exe"
if (Test-Path $inf2Cat) {
    Write-Output "==> Generating catalog (Inf2Cat)"
    & $inf2Cat /driver:$outDir /os:10_VB_X64,10_NI_X64
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

if (-not $SkipSign) {
    $signtool = Join-Path $sdkRoot "bin\$sdkVer\x64\signtool.exe"
    $certFile = Join-Path $driverDir "certs\HkmVirtualDisplayDev.pfx"
    $cerFile = Join-Path $outDir "HkmVirtualDisplayDev.cer"
    if (-not (Test-Path $certFile)) {
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $certFile) | Out-Null
        $rsa = [System.Security.Cryptography.RSA]::Create(2048)
        $req = New-Object System.Security.Cryptography.X509Certificates.CertificateRequest(
            "CN=HKM DISPLAY CONSOLE Virtual Display Dev",
            $rsa,
            [System.Security.Cryptography.HashAlgorithmName]::SHA256,
            [System.Security.Cryptography.RSASignaturePadding]::Pkcs1
        )
        $eku = New-Object System.Security.Cryptography.OidCollection
        [void]$eku.Add([System.Security.Cryptography.Oid]::new("1.3.6.1.5.5.7.3.3"))
        $req.CertificateExtensions.Add(
            (New-Object System.Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension($eku, $false))
        )
        $req.CertificateExtensions.Add(
            (New-Object System.Security.Cryptography.X509Certificates.X509KeyUsageExtension(
                [System.Security.Cryptography.X509Certificates.X509KeyUsageFlags]::DigitalSignature,
                $false
            ))
        )
        $cert = $req.CreateSelfSigned([DateTimeOffset]::UtcNow.AddDays(-1), [DateTimeOffset]::UtcNow.AddYears(3))
        [IO.File]::WriteAllBytes($certFile, $cert.Export([System.Security.Cryptography.X509Certificates.X509ContentType]::Pfx, "hkmdev"))
        [IO.File]::WriteAllBytes($cerFile, $cert.Export([System.Security.Cryptography.X509Certificates.X509ContentType]::Cert))
    }
    Write-Output "==> Signing DLL and CAT (signtool)"
    & $signtool sign /f $certFile /p hkmdev /fd SHA256 $dll
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $cat = Join-Path $outDir "HkmVirtualDisplay.cat"
    if (Test-Path $cat) {
        & $signtool sign /f $certFile /p hkmdev /fd SHA256 $cat
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
}

Write-Output "Driver package ready in $outDir"
Get-ChildItem $outDir | Format-Table Name, Length
