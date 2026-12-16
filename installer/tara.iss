; Builds TaraSetup.exe with Inno Setup 6:  iscc installer\tara.iss
; (build tara.exe first with: cargo build --release)

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif

[Setup]
AppId={{7C2C4E9B-3B53-4B7E-9A55-8E1B6F0D2A41}
AppName=Tara
AppVersion={#AppVersion}
AppPublisher=MithunSidhaarth
AppPublisherURL=https://github.com/MithunSidhaarth/tara
; per-user install: no admin prompt
PrivilegesRequired=lowest
DefaultDirName={autopf}\Tara
DisableDirPage=yes
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\target\installer
OutputBaseFilename=TaraSetup
SetupIconFile=..\assets\tara.ico
UninstallDisplayIcon={app}\tara.exe
UninstallDisplayName=Tara
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=no

[Tasks]
Name: "startup"; Description: "Start Tara when Windows starts"
Name: "desktopicon"; Description: "Put a Tara shortcut on the desktop"; Flags: unchecked

[InstallDelete]
; so unticking the box on a reinstall really turns it off
Type: files; Name: "{userstartup}\Tara.lnk"

[Files]
Source: "..\target\release\tara.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\ui\fonts\LICENSE-*.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Tara"; Filename: "{app}\tara.exe"
Name: "{autodesktop}\Tara"; Filename: "{app}\tara.exe"; Tasks: desktopicon
Name: "{userstartup}\Tara"; Filename: "{app}\tara.exe"; Tasks: startup

[Run]
Filename: "{app}\tara.exe"; Description: "Open Tara now"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/F /IM tara.exe"; Flags: runhidden; RunOnceId: "StopTara"

[Code]
// Tara has no taskbar button, so close a running copy (old or new) before replacing it.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM tara.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Sleep(400);
  Result := '';
end;
