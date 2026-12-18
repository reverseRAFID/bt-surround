# Installs the test-signed BT Surround virtual audio device. Run as administrator,
# with test signing enabled (bcdedit /set testsigning on, then reboot).
$ErrorActionPreference = "Stop"
$here = $PSScriptRoot
$out = "$here\out"

$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) { throw "Run this script as administrator" }

if (-not ((bcdedit /enum "{current}") -match "testsigning\s+Yes")) {
    throw "Test signing is off. Run 'bcdedit /set testsigning on' as administrator (Secure Boot must be off) and reboot."
}
foreach ($f in "BtSurroundVad.sys", "BtSurroundVad.inf", "btsurroundvad.cat", "BtSurroundTest.cer") {
    if (-not (Test-Path "$out\$f")) { throw "Missing $out\$f - run build.ps1 and sign-test.ps1 first" }
}

# Trust the test certificate on this machine (removed again by uninstall.ps1).
certutil -addstore -f Root "$out\BtSurroundTest.cer" | Out-Null
certutil -addstore -f TrustedPublisher "$out\BtSurroundTest.cer" | Out-Null

$devcon = Get-ChildItem "$here\packages" -Recurse -Filter devcon.exe | Where-Object FullName -match "\\x64\\" | Select-Object -First 1
if (-not $devcon) { throw "devcon.exe not found (run build.ps1 to restore the WDK)" }

$existing = & $devcon.FullName find "Root\BtSurroundVad"
if ($existing -match "BtSurroundVad") {
    & $devcon.FullName update "$out\BtSurroundVad.inf" "Root\BtSurroundVad"
} else {
    & $devcon.FullName install "$out\BtSurroundVad.inf" "Root\BtSurroundVad"
}
if ($LASTEXITCODE -ne 0) { throw "devcon failed ($LASTEXITCODE)" }
Write-Host "Installed. 'BT Surround Speakers' should now appear in Windows sound settings."
