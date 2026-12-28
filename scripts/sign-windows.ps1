param(
    [Parameter(Mandatory = $true)]
    [ValidateSet("binaries", "installer")]
    [string]$Stage,
    [string]$TargetDir = "target\release",
    [string]$InstallerPath = "",
    [string]$Version = ""
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$target = if ([System.IO.Path]::IsPathRooted($TargetDir)) { $TargetDir } else { Join-Path $root $TargetDir }

function Invoke-Authenticode {
    param([string]$File)
    if ([string]::IsNullOrWhiteSpace($env:WINDOWS_CERTIFICATE_PFX_BASE64)) {
        Write-Output "No WINDOWS_CERTIFICATE_PFX_BASE64 secret; leaving $File unsigned"
        return
    }
    if ([string]::IsNullOrWhiteSpace($env:WINDOWS_CERTIFICATE_PASSWORD)) {
        throw "WINDOWS_CERTIFICATE_PASSWORD is required when WINDOWS_CERTIFICATE_PFX_BASE64 is set"
    }
    $tempRoot = if ([string]::IsNullOrWhiteSpace($env:RUNNER_TEMP)) { [System.IO.Path]::GetTempPath() } else { $env:RUNNER_TEMP }
    $pfx = Join-Path $tempRoot ("obsbot4windows-" + [guid]::NewGuid().ToString("N") + ".pfx")
    [System.IO.File]::WriteAllBytes($pfx, [Convert]::FromBase64String($env:WINDOWS_CERTIFICATE_PFX_BASE64))
    try {
        $signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Recurse -Filter signtool.exe -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match "\\x64\\" } |
            Sort-Object FullName -Descending |
            Select-Object -First 1
        if (-not $signtool) {
            $command = Get-Command signtool.exe -ErrorAction SilentlyContinue
            if ($command) {
                $signtoolPath = $command.Source
            } else {
                throw "signtool.exe was not found"
            }
        } else {
            $signtoolPath = $signtool.FullName
        }
        & $signtoolPath sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /f $pfx /p $env:WINDOWS_CERTIFICATE_PASSWORD $File
        if ($LASTEXITCODE -ne 0) {
            throw "signtool failed for $File"
        }
        Write-Output "signed $File"
    } finally {
        Remove-Item -LiteralPath $pfx -Force -ErrorAction SilentlyContinue
    }
}

if ($Stage -eq "binaries") {
    $binaries = @("obsbot4windows-gui.exe", "obsbot4windows.exe", "obsbot4windowsd.exe") |
        ForEach-Object { Join-Path $target $_ } |
        Where-Object { Test-Path -LiteralPath $_ -PathType Leaf }
    if (-not $binaries) {
        throw "no binaries found in $target to sign"
    }
    if ([string]::IsNullOrWhiteSpace($env:WINDOWS_CERTIFICATE_PFX_BASE64)) {
        Write-Output "No WINDOWS_CERTIFICATE_PFX_BASE64 secret; leaving binaries unsigned"
        exit 0
    }
    foreach ($binary in $binaries) {
        Invoke-Authenticode $binary
    }
    exit 0
}

if ([string]::IsNullOrWhiteSpace($InstallerPath) -or -not (Test-Path -LiteralPath $InstallerPath -PathType Leaf)) {
    throw "missing installer path: $InstallerPath"
}
if ([string]::IsNullOrWhiteSpace($Version)) {
    throw "-Version is required to sign the installer"
}
Invoke-Authenticode $InstallerPath

$metadataText = (& cargo metadata --manifest-path (Join-Path $root "Cargo.toml") --no-deps --format-version 1 --locked) -join "`n"
if ($LASTEXITCODE -ne 0) {
    throw "cargo metadata failed"
}
$metadata = $metadataText | ConvertFrom-Json
$package = @($metadata.packages | Where-Object { $_.name -eq "obsbot4windows" } | Select-Object -First 1)
if (-not $package) {
    throw "obsbot4windows package is missing from cargo metadata"
}
if ([string]::IsNullOrWhiteSpace($env:TAURI_SIGNING_PRIVATE_KEY)) {
    throw "TAURI_SIGNING_PRIVATE_KEY is required to sign the updater installer"
}
$signer = Join-Path $target "obsbot4windows-updater-sign.exe"
if (-not (Test-Path -LiteralPath $signer -PathType Leaf)) {
    & cargo build --manifest-path (Join-Path $root "Cargo.toml") --release --locked -p obsbot4windows-updater-sign
    if ($LASTEXITCODE -ne 0) {
        throw "building updater signer failed"
    }
}
& $signer --app-version $Version $InstallerPath
if ($LASTEXITCODE -ne 0) {
    throw "updater signer failed for $InstallerPath"
}
Write-Output "refreshed updater signature for $InstallerPath"
