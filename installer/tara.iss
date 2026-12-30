; Tara — per-user Windows installer (Inno Setup 6)
;
; Build:  iscc installer\tara.iss        (build the exe first: cargo build --release)
; Output: target\installer\TaraSetup.exe
;
; Design goals (see installer\README.md):
;   - per-user: installs under %LOCALAPPDATA%, never prompts for admin
;   - Start-menu shortcut; optional "start with Windows" (OFF by default)
;   - clean uninstall that removes only what this installer put down
;   - MIT license page shown during install
;   - no telemetry, no network calls, no registry Run key

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif

[Setup]
; Same AppId as the existing widgets-installer script, so both describe ONE app identity.
AppId={{7C2C4E9B-3B53-4B7E-9A55-8E1B6F0D2A41}
AppName=Tara
AppVersion={#AppVersion}
AppPublisher=Mithun Sidhaarth A M
AppPublisherURL=https://github.com/MithunSidhaarth/tara

; --- per-user / no admin ---
PrivilegesRequired=lowest
; Forbid elevation outright: no dialog or command-line override to an admin install.
PrivilegesRequiredOverridesAllowed=
; At 'lowest' privileges {autopf} resolves to %LOCALAPPDATA%\Programs — a per-user path.
DefaultDirName={autopf}\Tara
DisableDirPage=yes
DisableProgramGroupPage=yes

; --- MIT license page (shown during install) ---
LicenseFile=..\LICENSE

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
; OFF by default: the user opts in to starting Tara with Windows.
Name: "startup";     Description: "Start Tara when Windows starts";        Flags: unchecked
Name: "desktopicon"; Description: "Put a Tara shortcut on the desktop";    Flags: unchecked

[InstallDelete]
; On a reinstall, honour an un-ticked "start with Windows" box.
Type: files; Name: "{userstartup}\Tara.lnk"

[Files]
Source: "..\target\release\tara.exe"; DestDir: "{app}"; Flags: ignoreversion
; NOTE: fonts under ui\fonts appear to be compiled into tara.exe by Slint's build.rs.
;       If a build proves they load from disk at runtime, add them here and ship their
;       LICENSE-*.txt. Left out of this spike on purpose — see README.md, item 4.

[Icons]
Name: "{autoprograms}\Tara"; Filename: "{app}\tara.exe"
Name: "{autodesktop}\Tara";  Filename: "{app}\tara.exe"; Tasks: desktopicon
Name: "{userstartup}\Tara";  Filename: "{app}\tara.exe"; Tasks: startup

[Run]
Filename: "{app}\tara.exe"; Description: "Open Tara now"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Tara has no taskbar button; stop a running copy so uninstall can remove the exe.
Filename: "{sys}\taskkill.exe"; Parameters: "/F /IM tara.exe"; Flags: runhidden; RunOnceId: "StopTara"

[Code]
// Close any running copy (old or new) before replacing the exe.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM tara.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Sleep(400);
  Result := '';
end;
