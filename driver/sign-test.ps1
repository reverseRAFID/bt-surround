# Test-signs driver\out with a self-signed certificate (for Windows test mode only).
# Creates the certificate in the current user's store on first run; no admin needed.
$ErrorActionPreference = "Stop"
$here = $PSScriptRoot
$out = "$here\out"
$kit = Get-ChildItem "$here\packages" -Directory -Filter "Microsoft.Windows.WDK.x64.*" | Select-Object -First 1
if (-not $kit) { throw "Run build.ps1 first" }
$bin = "$($kit.FullName)\c\bin\10.0.26100.0"
$signtool = "$bin\x64\signtool.exe"
if (-not (Test-Path $signtool)) {
    $signtool = (Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" | Select-Object -Last 1).FullName
}
$inf2cat = "$bin\x86\Inf2Cat.exe"

$subject = "CN=BT Surround Test Signing"
$cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object Subject -eq $subject | Select-Object -First 1
if (-not $cert) {
    $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject $subject `
        -CertStoreLocation Cert:\CurrentUser\My -KeyAlgorithm RSA -KeyLength 3072 `
        -HashAlgorithm SHA256 -NotAfter (Get-Date).AddYears(3)
    Write-Host "Created test certificate $($cert.Thumbprint)"
}
Export-Certificate -Cert $cert -FilePath "$out\BtSurroundTest.cer" | Out-Null

& $signtool sign /fd sha256 /sha1 $cert.Thumbprint /s My "$out\BtSurroundVad.sys"
if ($LASTEXITCODE -ne 0) { throw "signing the .sys failed" }

Remove-Item "$out\btsurroundvad.cat" -ErrorAction SilentlyContinue
& $inf2cat "/driver:$out" "/os:10_X64" | Out-Null
if ($LASTEXITCODE -ne 0) { throw "inf2cat failed" }

& $signtool sign /fd sha256 /sha1 $cert.Thumbprint /s My "$out\btsurroundvad.cat"
if ($LASTEXITCODE -ne 0) { throw "signing the catalog failed" }
Write-Host "Test-signed package in $out"
