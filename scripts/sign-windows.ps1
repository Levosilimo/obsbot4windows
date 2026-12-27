param(
    [Parameter(Mandatory = $true)]
    [ValidateSet("binaries", "installer")]
    [string]$Stage,
    [string]$TargetDir = "target\release"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$target = if ([System.IO.Path]::IsPathRooted($TargetDir)) { $TargetDir } else { Join-Path $root $TargetDir }

if ([string]::IsNullOrWhiteSpace($env:WINDOWS_CERTIFICATE_PFX_BASE64)) {
    Write-Output "No WINDOWS_CERTIFICATE_PFX_BASE64 secret; leaving $Stage unsigned"
    exit 0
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

    $sign = {
        param([string]$File)
        & $signtoolPath sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /f $pfx /p $env:WINDOWS_CERTIFICATE_PASSWORD $File
        if ($LASTEXITCODE -ne 0) {
            throw "signtool failed for $File"
        }
        Write-Output "signed $File"
    }

    if ($Stage -eq "binaries") {
        $binaries = @("obsbot4windows-gui.exe", "obsbot4windows.exe", "obsbot4windowsd.exe") |
            ForEach-Object { Join-Path $target $_ } |
            Where-Object { Test-Path -LiteralPath $_ -PathType Leaf }
        if (-not $binaries) {
            throw "no binaries found in $target to sign"
        }
        foreach ($binary in $binaries) {
            & $sign $binary
        }
        exit 0
    }

    $bundle = Join-Path $target "bundle\nsis"
    if (-not (Test-Path -LiteralPath $bundle -PathType Container)) {
        throw "missing NSIS bundle directory: $bundle"
    }
    $installer = Get-ChildItem -LiteralPath $bundle -File -Filter "*-setup.exe" |
        Sort-Object LastWriteTime -Descending |
        Select-Object -First 1
    if (-not $installer) {
        throw "missing NSIS installer in $bundle"
    }
    & $sign $installer.FullName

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
        throw "TAURI_SIGNING_PRIVATE_KEY is required to refresh the updater signature after signing the installer"
    }
    Push-Location (Join-Path $root "app")
    try {
        & npx tauri signer sign --app-version $package.version $installer.FullName
        if ($LASTEXITCODE -ne 0) {
            throw "tauri signer sign failed for $($installer.FullName)"
        }
    } finally {
        Pop-Location
    }
    Write-Output "refreshed updater signature for $($installer.FullName)"
} finally {
    Remove-Item -LiteralPath $pfx -Force -ErrorAction SilentlyContinue
}
