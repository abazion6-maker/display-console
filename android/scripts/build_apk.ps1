# Builds and signs the Display Viewer Android APK without Gradle.
# Requires: JDK 17+ (javac, jar, keytool) and Android SDK build-tools + a platform (android.jar).
# Usage:  powershell -ExecutionPolicy Bypass -File scripts\build_apk.ps1 [-Sdk <android-sdk>] [-Version 1.0.0]
param(
    [string]$Sdk = "",
    [string]$OutDir = "",
    [string]$Version = "1.1.1",
    [int]$VersionCode = 7,
    [string]$Keystore = $env:HKM_ANDROID_KEYSTORE,
    [string]$KeyAlias = $env:HKM_ANDROID_KEY_ALIAS,
    [string]$StorePasswordFile = $env:HKM_ANDROID_STORE_PASSWORD_FILE,
    [string]$KeyPasswordFile = $env:HKM_ANDROID_KEY_PASSWORD_FILE,
    [switch]$AllowUnsigned
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

if (-not $Sdk) { $Sdk = $env:ANDROID_SDK_ROOT }
if (-not $Sdk) { $Sdk = $env:ANDROID_HOME }
if (-not $Sdk) {
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA "Android\Sdk"),
        (Join-Path $env:LOCALAPPDATA "Temp\opencode\android-setup\sdk"),
        "C:\Android\Sdk"
    )
    foreach ($c in $candidates) {
        if (Test-Path (Join-Path $c "build-tools")) { $Sdk = $c; break }
    }
}
if (-not $Sdk -or -not (Test-Path $Sdk)) { throw "Android SDK not found. Pass -Sdk <path> or set ANDROID_SDK_ROOT." }
if (-not $OutDir) { $OutDir = Join-Path $root "dist" }

$bt = Get-ChildItem (Join-Path $Sdk "build-tools") -Directory | Sort-Object { [version]($_.Name -replace '[^0-9.].*$','') } -Descending | Select-Object -First 1
if (-not $bt) { throw "No build-tools installed in $Sdk." }
$aapt2 = Join-Path $bt.FullName "aapt2.exe"
$d8 = Join-Path $bt.FullName "d8.bat"
$zipalign = Join-Path $bt.FullName "zipalign.exe"
$apksigner = Join-Path $bt.FullName "apksigner.bat"
foreach ($t in @($aapt2, $d8, $zipalign, $apksigner)) {
    if (-not (Test-Path $t)) { throw "Missing build tool: $t" }
}
$platform = Get-ChildItem (Join-Path $Sdk "platforms") -Directory | Sort-Object Name -Descending | Select-Object -First 1
if (-not $platform) { throw "No Android platform installed in $Sdk." }
$androidJar = Join-Path $platform.FullName "android.jar"

$build = Join-Path $root "build"
$gen = Join-Path $build "gen"
$classes = Join-Path $build "classes"
$dex = Join-Path $build "dex"
if (Test-Path $build) { Remove-Item -Recurse -Force $build }
New-Item -ItemType Directory -Force -Path $gen, $classes, $dex | Out-Null

$manifest = Join-Path $root "app\src\main\AndroidManifest.xml"
$res = Join-Path $root "app\src\main\res"
$java = Join-Path $root "app\src\main\java"

Write-Host "==> Compiling resources (aapt2)"
& $aapt2 compile --dir $res -o (Join-Path $build "res.zip")
if ($LASTEXITCODE -ne 0) { throw "aapt2 compile failed" }

Write-Host "==> Linking resources and manifest (aapt2)"
& $aapt2 link -o (Join-Path $build "base.apk") -I $androidJar --manifest $manifest --java $gen --min-sdk-version 24 --target-sdk-version 34 --version-code $VersionCode --version-name $Version --auto-add-overlay (Join-Path $build "res.zip")
if ($LASTEXITCODE -ne 0) { throw "aapt2 link failed" }

Write-Host "==> Compiling Java"
$sources = @()
$sources += (Get-ChildItem $gen -Recurse -Filter *.java | ForEach-Object { $_.FullName })
$sources += (Get-ChildItem $java -Recurse -Filter *.java | ForEach-Object { $_.FullName })
$sourcesFile = Join-Path $build "sources.txt"
Set-Content -Path $sourcesFile -Value ($sources | ForEach-Object { '"' + ($_ -replace '\\','/') + '"' }) -Encoding ASCII
& javac -encoding UTF-8 -source 8 -target 8 -Xlint:-options -bootclasspath $androidJar -d $classes "@$sourcesFile"
if ($LASTEXITCODE -ne 0) { throw "javac failed" }

Write-Host "==> Dexing (d8)"
$classesJar = Join-Path $build "classes.jar"
& jar --create --file $classesJar -C $classes .
if ($LASTEXITCODE -ne 0) { throw "jar create failed" }
& $d8 --release --lib $androidJar --min-api 24 --output $dex $classesJar
if ($LASTEXITCODE -ne 0) { throw "d8 failed" }

Write-Host "==> Packaging APK"
& jar --update --file (Join-Path $build "base.apk") -C $dex classes.dex
if ($LASTEXITCODE -ne 0) { throw "jar update failed" }
& $zipalign -f 4 (Join-Path $build "base.apk") (Join-Path $build "aligned.apk")
if ($LASTEXITCODE -ne 0) { throw "zipalign failed" }

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$apk = Join-Path $OutDir "DisplayViewer-$Version.apk"
if ($AllowUnsigned) {
    $apk = Join-Path $OutDir "DisplayViewer-$Version-unsigned.apk"
    Copy-Item -LiteralPath (Join-Path $build "aligned.apk") -Destination $apk -Force
    Write-Warning "Unsigned APK created for build/CI checks only; Android cannot install it as an update."
} else {
    $repoRoot = (Resolve-Path (Join-Path $root "..")).Path.TrimEnd('\') + '\'
    foreach ($secretPath in @($Keystore, $StorePasswordFile, $KeyPasswordFile)) {
        if (-not $secretPath -or -not (Test-Path $secretPath)) {
            throw "Provide a private signing key and password files outside the repository using HKM_ANDROID_KEYSTORE, HKM_ANDROID_KEY_ALIAS, HKM_ANDROID_STORE_PASSWORD_FILE, and HKM_ANDROID_KEY_PASSWORD_FILE."
        }
        $resolvedSecret = [IO.Path]::GetFullPath((Resolve-Path -LiteralPath $secretPath).Path)
        if ($resolvedSecret.StartsWith($repoRoot, [StringComparison]::OrdinalIgnoreCase)) {
            throw "Signing keys and password files must be stored outside the repository."
        }
    }
    if (-not $KeyAlias) { throw "Set HKM_ANDROID_KEY_ALIAS to the alias in the supplied private keystore." }
    & $apksigner sign --ks $Keystore --ks-key-alias $KeyAlias --ks-pass "file:$StorePasswordFile" --key-pass "file:$KeyPasswordFile" --out $apk (Join-Path $build "aligned.apk")
    if ($LASTEXITCODE -ne 0) { throw "apksigner sign failed" }
    & $apksigner verify --verbose --print-certs $apk
    if ($LASTEXITCODE -ne 0) { throw "apksigner verify failed" }
}

$size = (Get-Item $apk).Length
Write-Host ("APK built: {0} ({1:N0} bytes)" -f $apk, $size)
