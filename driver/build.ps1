# Builds the BT Surround virtual audio driver (x64) into driver\out\.
#
# Requirements (one time):
#   - Visual Studio 2022 Build Tools with: C++ build tools, "Windows Driver Kit Build Tools"
#     (Component.Microsoft.Windows.DriverKit.BuildTools) and Spectre-mitigated libs
#     (Microsoft.VisualStudio.Component.VC.Runtimes.x86.x64.Spectre)
#   - nuget.exe on PATH, or pass -NuGet <path>
param(
    [string]$Configuration = "Release",
    [string]$NuGet = "nuget.exe"
)
$ErrorActionPreference = "Stop"
$here = $PSScriptRoot
Set-Location $here

& $NuGet restore packages.config -PackagesDirectory "$here\packages" -NonInteractive
if ($LASTEXITCODE -ne 0) { throw "nuget restore failed" }

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
# The WDK only defines tool paths for 64-bit hosts, so use the amd64 MSBuild.
$msbuild = & $vswhere -products * -latest -find "MSBuild\**\Bin\amd64\MSBuild.exe" | Select-Object -First 1
if (-not $msbuild) { throw "64-bit MSBuild not found (install Visual Studio 2022 Build Tools)" }

foreach ($proj in "EndpointsCommon\EndpointsCommon.vcxproj", "BtSurroundVad\BtSurroundVad.vcxproj") {
    # Signing is done separately (sign-test.ps1 for test mode, attestation signing for release).
    & $msbuild $proj /m /nr:false /p:Configuration=$Configuration /p:Platform=x64 /p:SignMode=Off /v:minimal /nologo
    if ($LASTEXITCODE -ne 0) { throw "build failed: $proj" }
}

$bin = "$here\BtSurroundVad\x64\$Configuration"
$out = "$here\out"
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item "$bin\BtSurroundVad.sys", "$bin\BtSurroundVad.inf" $out -Force
Write-Host "Driver package in $out"
