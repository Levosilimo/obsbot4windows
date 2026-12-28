param(
    [string]$TargetDir = "target\release",
    [string]$OutputDir = "dist",
    [string]$ReleaseRepo = "Levosilimo/obsbot4windows",
    [string]$PublicKey = ""
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$metadataText = (& cargo metadata --manifest-path (Join-Path $root "Cargo.toml") --no-deps --format-version 1 --locked) -join "`n"
if ($LASTEXITCODE -ne 0) {
    throw "cargo metadata failed"
}
$metadata = $metadataText | ConvertFrom-Json
$package = @($metadata.packages | Where-Object { $_.name -eq "obsbot4windows" } | Select-Object -First 1)
if (-not $package) {
    throw "obsbot4windows package is missing from cargo metadata"
}
$version = $package.version
$target = if ([System.IO.Path]::IsPathRooted($TargetDir)) { $TargetDir } else { Join-Path $root $TargetDir }
$output = if ([System.IO.Path]::IsPathRooted($OutputDir)) { $OutputDir } else { Join-Path $root $OutputDir }
New-Item -ItemType Directory -Force -Path $output | Out-Null
$stage = Join-Path $output "nsis-payload"
$assetName = "obsbot4windows-$version-windows-x86_64-setup.exe"
$installer = Join-Path $output $assetName

& (Join-Path $PSScriptRoot "sign-windows.ps1") -Stage binaries -TargetDir $target
if ($LASTEXITCODE -ne 0) {
    throw "signing application binaries failed"
}
& (Join-Path $PSScriptRoot "prepare-desktop.ps1") -TargetDir $target -StageDir $stage
if ($LASTEXITCODE -ne 0) {
    throw "preparing installer payload failed"
}

$makensis = (Get-Command makensis.exe -ErrorAction SilentlyContinue).Source
if (-not $makensis) {
    foreach ($candidate in @("${env:ProgramFiles(x86)}\NSIS\makensis.exe", "$env:ProgramFiles\NSIS\makensis.exe")) {
        if ($candidate -and (Test-Path -LiteralPath $candidate -PathType Leaf)) {
            $makensis = $candidate
            break
        }
    }
}
if (-not $makensis) {
    throw "makensis.exe was not found; install NSIS on the packaging host"
}
$script = Join-Path $root "packaging\windows\installer.nsi"
$installerDir = Join-Path $root "packaging\windows"
Push-Location $installerDir
try {
    & $makensis "/DVERSION=$version" "/DSOURCE_DIR=$stage" "/DOUTFILE=$installer" $script
    if ($LASTEXITCODE -ne 0) {
        throw "makensis failed with exit code $LASTEXITCODE"
    }
} finally {
    Pop-Location
}
if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) {
    throw "missing built installer: $installer"
}
& (Join-Path $PSScriptRoot "sign-windows.ps1") -Stage installer -InstallerPath $installer -Version $version
if ($LASTEXITCODE -ne 0) {
    throw "signing installer failed"
}
$signatureFile = "$installer.sig"
if (-not (Test-Path -LiteralPath $signatureFile -PathType Leaf)) {
    throw "missing updater signature: $signatureFile; set TAURI_SIGNING_PRIVATE_KEY"
}
$signature = (Get-Content -LiteralPath $signatureFile -Raw).Trim()
$url = "https://github.com/$ReleaseRepo/releases/download/v$version/$assetName"
$pubDate = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
if ([string]::IsNullOrWhiteSpace($PublicKey)) {
    $updaterSource = Get-Content -LiteralPath (Join-Path $root "crates\obsbot4windows-gui-core\src\updater.rs") -Raw
    $pubMatch = [regex]::Match($updaterSource, 'UPDATE_PUBLIC_KEY: &str = "([^"]+)"')
    if (-not $pubMatch.Success) {
        throw "UPDATE_PUBLIC_KEY not found in updater.rs"
    }
    $PublicKey = $pubMatch.Groups[1].Value
}
$signer = Join-Path $target "obsbot4windows-updater-sign.exe"
& $signer --verify $PublicKey $installer $version $signatureFile
if ($LASTEXITCODE -ne 0) {
    throw "updater signature verification failed for $installer"
}
$manifest = [ordered]@{
    version = $version
    pub_date = $pubDate
    platforms = [ordered]@{
        "windows-x86_64" = [ordered]@{
            signature = $signature
            url = $url
        }
    }
}
$utf8 = New-Object System.Text.UTF8Encoding($false)
$latest = Join-Path $output "latest.json"
[System.IO.File]::WriteAllText($latest, ($manifest | ConvertTo-Json -Depth 5) + "`n", $utf8)
if (Test-Path -LiteralPath $stage) {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
Write-Output "packaged native installer $installer"
Write-Output "packaged $latest"
