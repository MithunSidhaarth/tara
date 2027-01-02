; Tara: per-user Windows installer (Inno Setup 6.3 or newer)
;
; Build:  cargo build --release, then  iscc /DAppVersion=<version in Cargo.toml> installer\tara.iss
; Output: target\installer\TaraSetup.exe
;
;   - per-user: installs under %LOCALAPPDATA%, never asks for admin
;   - starting with Windows is off unless the user ticks it, here or in Tara's Settings.
;     Both use ONE entry: the "Tara" value under HKCU ...\CurrentVersion\Run.
;   - uninstall removes that entry whoever wrote it, keeps the settings, and offers to
;     delete the screen time record

#ifndef AppVersion
  #error Pass the version: iscc /DAppVersion=x.y.z installer\tara.iss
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

; Setup would otherwise tick "start with Windows" again on every update, even after the
; user switched it off inside Tara.
UsePreviousTasks=no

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
; Tara's windows live on the desktop layer and hide instead of closing when asked, so
; PrepareToInstall ends tara.exe first. This is the backstop.
CloseApplications=yes
CloseApplicationsFilter=tara.exe
RestartApplications=no

[Tasks]
; Not offered when Tara already starts with Windows: that is switched off in Tara's Settings.
Name: "startup";     Description: "Start Tara when I sign in to Windows";   Flags: unchecked; Check: not StartsWithWindows
Name: "desktopicon"; Description: "Put a Tara shortcut on the desktop";    Flags: unchecked

[InstallDelete]
; Older versions used a shortcut in the Startup folder. [Registry] carries it over, and with
; both of them Tara would be started twice.
Type: files; Name: "{userstartup}\Tara.lnk"

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Tara"; ValueData: """{app}\tara.exe"""; Tasks: startup; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Tara"; ValueData: """{app}\tara.exe"""; Check: HadStartupShortcut; Flags: uninsdeletevalue

[Files]
Source: "..\target\release\tara.exe"; DestDir: "{app}"; Flags: ignoreversion
; The fonts are inside tara.exe, and their licence has to travel with them.
Source: "..\ui\fonts\LICENSE-*.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}\licenses"; DestName: "LICENSE-Tara.txt"; Flags: ignoreversion
Source: "..\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Tara"; Filename: "{app}\tara.exe"
Name: "{autodesktop}\Tara";  Filename: "{app}\tara.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\tara.exe"; Description: "Open Tara now"; Flags: nowait postinstall skipifsilent

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

var
  ShortcutFound: Boolean;

// Read before [InstallDelete] removes the shortcut.
function InitializeSetup: Boolean;
begin
  ShortcutFound := FileExists(ExpandConstant('{userstartup}\Tara.lnk'));
  Result := True;
end;

function HadStartupShortcut: Boolean;
begin
  Result := ShortcutFound;
end;

function StartsWithWindows: Boolean;
begin
  Result := ShortcutFound or RegValueExists(HKEY_CURRENT_USER, RunKey, 'Tara');
end;

// Setup runs without admin rights, so this can only end the user's own Tara.
procedure KillRunningTara;
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM tara.exe /F', '', SW_HIDE,
       ewWaitUntilTerminated, ResultCode);
  // ResultCode 128 just means nothing was running — fine. Let Windows release the handles.
  Sleep(500);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  // Runs before the Restart Manager acts, so the files are free by the time it checks.
  KillRunningTara;
end;

// The settings stay, so a reinstall finds them. Screen time is a record of which apps were
// used and for how long, so the user is asked. A silent uninstall keeps it.
procedure OfferToDeleteScreenTime;
var
  Data: String;
begin
  Data := ExpandConstant('{userappdata}\Tara\screentime');
  if not (FileExists(Data + '.json') or FileExists(Data + '.bad.json')) then
    Exit;
  if SuppressibleMsgBox('Delete the screen time Tara recorded on this PC?' + #13#10#13#10 +
       'Your other Tara settings are kept either way.',
       mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
  begin
    DeleteFile(Data + '.json');
    // .bad.json, .bad-2.json and so on: copies Tara kept of a damaged record
    DelTree(Data + '.bad*.json', False, True, False);
    DeleteFile(Data + '.json.tmp');
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
  begin
    KillRunningTara;
    // also when Tara's own switch wrote it: it would point at a deleted program
    RegDeleteValue(HKEY_CURRENT_USER, RunKey, 'Tara');
  end;
  if CurUninstallStep = usPostUninstall then
    OfferToDeleteScreenTime;
end;
