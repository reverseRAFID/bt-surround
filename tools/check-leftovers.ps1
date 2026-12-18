# Lists every trace BT Surround can leave on a PC. Empty sections = clean.
# Run as administrator for the complete picture (driver store, certificates).
$mark = "BT Surround"
function Section($name, $items) {
    $items = @($items | Where-Object { $_ })
    if ($items.Count) { Write-Host "[!] $name"; $items | ForEach-Object { Write-Host "      $_" } }
    else { Write-Host "[ok] $name" }
}

Section "Device nodes (incl. ghosts)" (Get-PnpDevice -ErrorAction SilentlyContinue |
    Where-Object { $_.FriendlyName -like "*$mark*" -or $_.HardwareID -contains "Root\BtSurroundVad" } |
    ForEach-Object { "$($_.Status)  $($_.FriendlyName)  $($_.InstanceId)" })

$drivers = @(); $cur = $null
foreach ($l in (pnputil /enum-drivers 2>$null)) {
    if ($l -match "Published Name\s*:\s*(\S+)") { $cur = $Matches[1] }
    if ($l -match "Original Name\s*:\s*btsurroundvad\.inf") { $drivers += $cur }
}
Section "Driver store packages" $drivers

Section "Service" (Get-Service BtSurroundVad -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name) ($($_.Status))" })
Section "Service registry key" (Get-Item "HKLM:\SYSTEM\CurrentControlSet\Services\BtSurroundVad" -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })

$ep = foreach ($flow in "Render", "Capture") {
    Get-ChildItem "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\$flow" -ErrorAction SilentlyContinue | ForEach-Object {
        $p = Get-ItemProperty "$($_.PSPath)\Properties" -ErrorAction SilentlyContinue
        if ($p -and ($p.PSObject.Properties.Value -match $mark)) { "$flow\$($_.PSChildName)" }
    }
}
Section "Audio endpoint records" $ep

Section "Certificates (machine)" $(foreach ($s in "Root", "TrustedPublisher") {
    Get-ChildItem "Cert:\LocalMachine\$s" | Where-Object Subject -like "*$mark*" | ForEach-Object { "$s  $($_.Subject)" } })

Section "Settings" (@("$env:APPDATA\BtSurround") | Where-Object { Test-Path $_ })
Section "Program files" (@("$env:ProgramFiles\BT Surround", "${env:ProgramFiles(x86)}\BT Surround") | Where-Object { Test-Path $_ })
Section "Start menu / desktop shortcuts" (@(
    "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\BT Surround.lnk",
    "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\BT Surround.lnk",
    "$env:PUBLIC\Desktop\BT Surround.lnk", "$env:USERPROFILE\Desktop\BT Surround.lnk") | Where-Object { Test-Path $_ })
Section "Uninstall entry" (Get-ChildItem "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", "HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall" -ErrorAction SilentlyContinue |
    Where-Object { (Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue).DisplayName -eq $mark } | ForEach-Object { $_.PSChildName })
