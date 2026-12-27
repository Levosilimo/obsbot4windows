param(
    [string]$TargetDir = "target\release",
    [string]$OutputDir = "dist",
    [string]$ReleaseRepo = "Levosilimo/obsbot4windows"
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
$bundle = Join-Path $target "bundle\nsis"
if (-not (Test-Path -LiteralPath $bundle -PathType Container)) {
    throw "missing NSIS bundle directory: $bundle; run npm run tauri build in app first"
}
$escapedVersion = [regex]::Escape($version)
$installer = Get-ChildItem -LiteralPath $bundle -File -Filter "*-setup.exe" |
    Where-Object { $_.Name -match "_${escapedVersion}_x64-setup\.exe$" } |
    Select-Object -First 1
if (-not $installer) {
    throw "missing NSIS installer for version $version in $bundle"
}
$signatureFile = "$($installer.FullName).sig"
if (-not (Test-Path -LiteralPath $signatureFile -PathType Leaf)) {
    throw "missing updater signature: $signatureFile; set TAURI_SIGNING_PRIVATE_KEY and rebuild"
}
New-Item -ItemType Directory -Force -Path $output | Out-Null
$assetName = "obsbot4windows-$version-windows-x86_64-setup.exe"
$assetPath = Join-Path $output $assetName
Copy-Item -LiteralPath $installer.FullName -Destination $assetPath -Force
Copy-Item -LiteralPath $signatureFile -Destination "$assetPath.sig" -Force
$signature = (Get-Content -LiteralPath $signatureFile -Raw).Trim()
$url = "https://github.com/$ReleaseRepo/releases/download/v$version/$assetName"
$pubDate = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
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
Write-Output "packaged $assetPath"
Write-Output "packaged $latest"
