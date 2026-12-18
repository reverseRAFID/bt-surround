# Builds dist\bt-surround-setup-<version>.exe (app + test-signed driver).
#
#   powershell -File tools\build-installer.ps1 [-Iscc <path to ISCC.exe>] [-NuGet <path to nuget.exe>]
#
# Needs: Rust, Inno Setup 6.3+/7, and for the driver part everything driver\build.ps1 needs.
param(
    [string]$Iscc = "",
    [string]$NuGet = "nuget.exe"
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$version = (Select-String Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value

cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$need = "BtSurroundVad.sys", "BtSurroundVad.inf", "btsurroundvad.cat"
if ($need | Where-Object { -not (Test-Path "driver\out\$_") }) {
    & "$root\driver\build.ps1" -NuGet $NuGet
    & "$root\driver\sign-test.ps1"
}

if (-not $Iscc) {
    $Iscc = @(
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
        "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
        "$env:ProgramFiles\Inno Setup 7\ISCC.exe",
        "$env:LOCALAPPDATA\Programs\Inno Setup 7\ISCC.exe",
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    ) | Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $Iscc) { throw "ISCC.exe (Inno Setup) not found; pass -Iscc" }

& $Iscc "/DAppVersion=$version" "installer\bt-surround.iss"
if ($LASTEXITCODE -ne 0) { throw "ISCC failed" }
Write-Host "Installer: dist\bt-surround-setup-$version.exe"
