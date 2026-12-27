param(
    [string]$TargetDir = "target\release"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$target = if ([System.IO.Path]::IsPathRooted($TargetDir)) { $TargetDir } else { Join-Path $root $TargetDir }
$cli = Join-Path $target "obsbot4windows.exe"
if (-not (Test-Path -LiteralPath $cli -PathType Leaf)) {
    throw "missing built CLI binary: $cli; run cargo build --release --locked -p obsbot4windows --bin obsbot4windows"
}
$destinationDir = Join-Path $root "app\src-tauri\binaries"
New-Item -ItemType Directory -Force -Path $destinationDir | Out-Null
$destination = Join-Path $destinationDir "obsbot4windows-x86_64-pc-windows-msvc.exe"
Copy-Item -LiteralPath $cli -Destination $destination -Force
Write-Output "prepared desktop sidecar $destination"
