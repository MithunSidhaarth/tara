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
;   - no telemetry, no network calls
;   - optional autostart uses ONE mechanism: an HKCU ...\Run "Tara" value (the same
;     value the in-app "Start with Windows" toggle writes), never a Startup-folder
;     shortcut. Uninstall deletes that value unconditionally (see [Code]), so a Run
;     entry can never outlive the app — closing the Reviewer's M-1.

#ifndef AppVersion
  #define AppVersion "0.1.1"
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

; 'x64compatible' (native x64 + ARM64 able to run x64) needs Inno Setup 6.3 or newer.
; On Inno 6.0-6.2, change both lines below to 'x64' (that drops ARM64-on-x64 support).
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
; Closing a running Tara: the Restart Manager (CloseApplications) asks tara.exe to close
; gracefully, but Tara's window lives on the desktop (Progman) layer and HIDES instead of
; exiting on a close request, so that graceful close times out and setup stops. So we also
; force-close tara.exe in PrepareToInstall (and on uninstall) — see [Code]. That runs
; before the Restart Manager acts, so by the time CloseApplications checks, nothing is
; holding the files. CloseApplications stays on as a harmless backstop for any stray copy.
; At PrivilegesRequired=lowest the taskkill is non-elevated, so it can only end THIS user's
; own processes — it never touches another account's Tara.
CloseApplications=yes
CloseApplicationsFilter=tara.exe
RestartApplications=no

[Tasks]
; OFF by default: the user opts in to starting Tara with Windows.
Name: "startup";     Description: "Start Tara when I sign in to Windows";   Flags: unchecked
Name: "desktopicon"; Description: "Put a Tara shortcut on the desktop";    Flags: unchecked

[InstallDelete]
; Legacy cleanup: older installers put a Startup-folder shortcut. We no longer use one
; (autostart is the HKCU Run value below), so remove any stale .lnk on install.
Type: files; Name: "{userstartup}\Tara.lnk"

[Registry]
; Autostart = the SAME HKCU ...\Run "Tara" value the in-app toggle writes, so the two
; can never disagree. Written only when the user ticks the task; uninsdeletevalue also
; removes it on uninstall. The [Code] step below deletes it unconditionally as a
; backstop (covers the case where the app, not the installer, wrote it).
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Tara"; ValueData: """{app}\tara.exe"""; Tasks: startup; Flags: uninsdeletevalue

[Files]
Source: "..\target\release\tara.exe"; DestDir: "{app}"; Flags: ignoreversion
; Fonts are embedded into tara.exe (app.slint imports the TTFs; Slint embeds them),
; so no .ttf ships. But OFL 1.1 still requires each font's licence to travel with the
; product, so the OFL texts install to {app}\licenses (Reviewer H1). Dev 1 keeps the
; set under ui\fonts\ in sync with the final type system and also shows them in-app.
Source: "..\ui\fonts\OFL-*.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
; Third-party (Rust crate) licence summary — ships beside the font licences.
Source: "..\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Tara"; Filename: "{app}\tara.exe"
Name: "{autodesktop}\Tara";  Filename: "{app}\tara.exe"; Tasks: desktopicon
; No {userstartup} shortcut: autostart is the HKCU Run value in [Registry] above.

[Run]
Filename: "{app}\tara.exe"; Description: "Open Tara now"; Flags: nowait postinstall skipifsilent

[Code]
// Force-close any running Tara so its files can be replaced/removed. The Restart Manager
// (CloseApplications) can't do it on its own because Tara's window lives on the desktop
// (Progman) layer and hides instead of exiting when asked to close, so its graceful close
// times out and setup stops. taskkill is non-elevated here (PrivilegesRequired=lowest), so
// it can only end THIS user's own tara.exe — never another account's.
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

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
  begin
    // Close the running copy first so the uninstaller can delete tara.exe.
    KillRunningTara;
    // M-1 backstop: always remove the HKCU Run "Tara" value, whether the installer or the
    // in-app toggle wrote it. Otherwise a Run entry could point at a deleted exe. User
    // settings in %APPDATA%\Tara (config.json) are deliberately left in place so a
    // reinstall keeps the user's layout/groups.
    RegDeleteValue(HKEY_CURRENT_USER, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Tara');
  end;
end;
