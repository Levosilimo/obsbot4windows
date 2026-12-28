param(
    [string]$TargetDir = "target\release",
    [string]$OutputDir = "dist"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$metadataText = (& cargo metadata --manifest-path (Join-Path $root "Cargo.toml") --no-deps --format-version 1 --locked) -join "`n"
if ($LASTEXITCODE -ne 0) {
    throw "cargo metadata failed"
}
$metadata = $metadataText | ConvertFrom-Json
$package = @($metadata.packages) | Where-Object { $_.name -eq "obsbot4windows" } | Select-Object -First 1
if (-not $package) {
    throw "obsbot4windows package is missing from cargo metadata"
}
$version = $package.version
$target = if ([System.IO.Path]::IsPathRooted($TargetDir)) { $TargetDir } else { Join-Path $root $TargetDir }
$output = if ([System.IO.Path]::IsPathRooted($OutputDir)) { $OutputDir } else { Join-Path $root $OutputDir }
$stageName = "obsbot4windows-$version-windows-x86_64"
$stage = Join-Path $output $stageName
$zip = Join-Path $output "$stageName.zip"
$sums = Join-Path $output "SHA256SUMS.txt"
$utf8 = New-Object System.Text.UTF8Encoding($false)

if (Test-Path -LiteralPath $stage) {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $stage | Out-Null

foreach ($binary in @("obsbot4windows.exe", "obsbot4windowsd.exe", "obsbot4windows-gui.exe")) {
    $from = Join-Path $target $binary
    if (-not (Test-Path -LiteralPath $from -PathType Leaf)) {
        throw "missing built binary: $from"
    }
    Copy-Item -LiteralPath $from -Destination (Join-Path $stage $binary)
}
foreach ($document in @("README.md", "LICENSE", "CHANGELOG.md")) {
    Copy-Item -LiteralPath (Join-Path $root $document) -Destination (Join-Path $stage $document)
}

$entries = Get-ChildItem -LiteralPath $stage -File | Sort-Object Name | ForEach-Object {
    $hash = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $($_.Name)"
}
$sumsInner = Join-Path $stage "SHA256SUMS.txt"
[System.IO.File]::WriteAllText($sumsInner, (($entries -join "`n") + "`n"), $utf8)

if (Test-Path -LiteralPath $zip) {
    Remove-Item -LiteralPath $zip -Force
}
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [System.IO.Compression.ZipFile]::Open($zip, [System.IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($file in Get-ChildItem -LiteralPath $stage -File | Sort-Object Name) {
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
            $archive,
            $file.FullName,
            "$stageName/$($file.Name)",
            [System.IO.Compression.CompressionLevel]::Optimal
        ) | Out-Null
    }
} finally {
    $archive.Dispose()
}
$artifacts = @(Get-Item -LiteralPath $zip)
$setupName = "obsbot4windows-$version-windows-x86_64-setup.exe"
foreach ($extra in @($setupName, "$setupName.sig", "latest.json")) {
    $candidate = Join-Path $output $extra
    if (Test-Path -LiteralPath $candidate -PathType Leaf) {
        $artifacts += Get-Item -LiteralPath $candidate
    }
}
$checksumLines = $artifacts | Sort-Object Name -Unique | ForEach-Object {
    $hash = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $($_.Name)"
}
[System.IO.File]::WriteAllText($sums, (($checksumLines -join "`n") + "`n"), $utf8)
Remove-Item -LiteralPath $stage -Recurse -Force

Write-Output "packaged $zip"
