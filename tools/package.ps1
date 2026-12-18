# Builds the portable release: dist\bt-surround-portable.zip
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$stage = Join-Path $root "dist\bt-surround"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $stage | Out-Null

Copy-Item target\release\bt-surround.exe $stage
Copy-Item README.md, LICENSE $stage
Set-Content -Path (Join-Path $stage "portable") -Value "Settings are stored next to bt-surround.exe while this file exists." -Encoding utf8

$zip = Join-Path $root "dist\bt-surround-portable.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path "$stage\*" -DestinationPath $zip
Write-Host "Created $zip"
