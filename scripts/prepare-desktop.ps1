param(
    [string]$TargetDir = "target\release",
    [string]$StageDir = "dist\nsis-payload"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$target = if ([System.IO.Path]::IsPathRooted($TargetDir)) { $TargetDir } else { Join-Path $root $TargetDir }
$stage = if ([System.IO.Path]::IsPathRooted($StageDir)) { $StageDir } else { Join-Path $root $StageDir }

foreach ($binary in @("obsbot4windows-gui.exe", "obsbot4windows.exe", "obsbot4windowsd.exe")) {
    $from = Join-Path $target $binary
    if (-not (Test-Path -LiteralPath $from -PathType Leaf)) {
        throw "missing built binary: $from"
    }
}
if (Test-Path -LiteralPath $stage) {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $stage | Out-Null
foreach ($binary in @("obsbot4windows-gui.exe", "obsbot4windows.exe", "obsbot4windowsd.exe")) {
    Copy-Item -LiteralPath (Join-Path $target $binary) -Destination (Join-Path $stage $binary)
}
foreach ($document in @("README.md", "LICENSE", "CHANGELOG.md")) {
    Copy-Item -LiteralPath (Join-Path $root $document) -Destination (Join-Path $stage $document)
}
Write-Output "staged native desktop installer payload in $stage"
