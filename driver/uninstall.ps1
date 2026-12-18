# Removes the BT Surround virtual audio device, its driver package and the test certificate.
# Run as administrator.
$ErrorActionPreference = "Continue"
$here = $PSScriptRoot

$devcon = Get-ChildItem "$here\packages" -Recurse -Filter devcon.exe -ErrorAction SilentlyContinue | Where-Object FullName -match "\\x64\\" | Select-Object -First 1
if ($devcon) { & $devcon.FullName remove "Root\BtSurroundVad" }

# Delete our package(s) from the driver store.
$current = $null
foreach ($line in (pnputil /enum-drivers)) {
    if ($line -match "Published Name\s*:\s*(oem\d+\.inf)") { $current = $Matches[1] }
    if ($line -match "Original Name\s*:\s*btsurroundvad\.inf" -and $current) {
        pnputil /delete-driver $current /uninstall /force
    }
}

# Remove the test certificate from the machine stores.
foreach ($store in "Root", "TrustedPublisher") {
    Get-ChildItem "Cert:\LocalMachine\$store" | Where-Object Subject -eq "CN=BT Surround Test Signing" | Remove-Item
}
Write-Host "BT Surround driver removed. To leave test mode: bcdedit /set testsigning off (then reboot)."
