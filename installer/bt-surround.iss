; BT Surround installer (Inno Setup 6.3+ / 7)
; Build with: powershell -File tools\build-installer.ps1

#define AppName "BT Surround"
#ifndef AppVersion
  #define AppVersion "0.2.0"
#endif
#define AppExe "bt-surround.exe"

[Setup]
AppId={{7C2E5D8B-4F1A-4B6E-9D3C-2A8F1E6B5C40}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=BT Surround (open source)
AppPublisherURL=https://github.com/reverseRAFID/bt-surround
AppSupportURL=https://github.com/reverseRAFID/bt-surround/issues
DefaultDirName={autopf}\BT Surround
DefaultGroupName=BT Surround
DisableProgramGroupPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.19041
OutputDir=..\dist
OutputBaseFilename=bt-surround-setup-{#AppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
LicenseFile=..\LICENSE
UninstallDisplayName={#AppName}
UninstallDisplayIcon={app}\{#AppExe}
CloseApplications=force
SetupLogging=yes
UsedUserAreasWarning=no

[Types]
Name: "full"; Description: "App and virtual audio driver"
Name: "app"; Description: "App only"
Name: "custom"; Description: "Custom"; Flags: iscustom

[Components]
Name: "app"; Description: "BT Surround app"; Types: full app custom; Flags: fixed
Name: "driver"; Description: "BT Surround Speakers virtual audio driver (Windows test mode)"; Types: full; Check: TestSigningOn

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "..\target\release\bt-surround.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\driver\out\BtSurroundVad.sys"; DestDir: "{app}\driver"; Flags: ignoreversion; Components: driver
Source: "..\driver\out\BtSurroundVad.inf"; DestDir: "{app}\driver"; Flags: ignoreversion; Components: driver
Source: "..\driver\out\btsurroundvad.cat"; DestDir: "{app}\driver"; Flags: ignoreversion; Components: driver
Source: "..\driver\LICENSE-MS-PL.txt"; DestDir: "{app}\driver"; Flags: ignoreversion; Components: driver
Source: "..\driver\NOTICE.md"; DestDir: "{app}\driver"; Flags: ignoreversion; Components: driver

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "Launch {#AppName}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Close the app, then remove the driver and every trace of it (devices, driver store,
; service, endpoint records, test certificate) and put the Windows output back.
Filename: "{sys}\taskkill.exe"; Parameters: "/F /IM {#AppExe}"; Flags: runhidden; RunOnceId: "CloseApp"
Filename: "{app}\{#AppExe}"; Parameters: "--uninstall-driver"; Flags: runhidden waituntilterminated; RunOnceId: "RemoveDriver"

[UninstallDelete]
; Settings (normal and portable locations) and anything else left in the install folder.
Type: filesandordirs; Name: "{userappdata}\BtSurround"
Type: filesandordirs; Name: "{app}"

[Code]
function TestSigningOn: Boolean;
var
  Opts: String;
begin
  Result := RegQueryStringValue(HKLM, 'SYSTEM\CurrentControlSet\Control', 'SystemStartOptions', Opts)
    and (Pos('TESTSIGNING', Uppercase(Opts)) > 0);
end;

procedure InitializeWizard;
begin
  if not TestSigningOn then
    MsgBox('Windows test mode is off, so the BT Surround Speakers virtual driver will not be installed.' + #13#10#13#10 +
      'The app still works with Steam Streaming Speakers or VB-Cable. ' +
      'See the README for how to enable test mode for the driver.', mbInformation, MB_OK);
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
begin
  if (CurStep = ssPostInstall) and WizardIsComponentSelected('driver') then
  begin
    WizardForm.StatusLabel.Caption := 'Installing the BT Surround Speakers driver (confirm the Windows prompt)...';
    if not Exec(ExpandConstant('{app}\{#AppExe}'),
      '--install-driver "' + ExpandConstant('{app}\driver\BtSurroundVad.inf') + '"',
      '', SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
      MsgBox('The virtual audio driver could not be installed (code ' + IntToStr(Code) + ').' + #13#10 +
        'The app still works with Steam Streaming Speakers or VB-Cable.', mbError, MB_OK);
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Code: Integer;
begin
  if (CurUninstallStep = usPostUninstall) and TestSigningOn and not UninstallSilent then
    if MsgBox('Windows test mode is still on (it was needed for the BT Surround driver).' + #13#10#13#10 +
      'Turn it off now? It takes effect after a reboot. Choose No if you use other test-signed drivers.',
      mbConfirmation, MB_YESNO) = IDYES then
      Exec(ExpandConstant('{sys}\bcdedit.exe'), '/set testsigning off', '', SW_HIDE, ewWaitUntilTerminated, Code);
end;
