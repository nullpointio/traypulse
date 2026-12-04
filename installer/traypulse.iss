; TrayPulse installer (Inno Setup 6).
; One progress bar, no wizard pages, no admin rights: installs per user, adds a
; Startup folder shortcut, then starts TrayPulse.
; Build: ISCC /DAppVersion=X.Y.Z installer\traypulse.iss  (after cargo build --release)

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
; Never change AppId: upgrades and the uninstaller find the install by it.
AppId={{583CA3D4-3197-428B-AC7B-0EDFE420939F}
AppName=TrayPulse
AppVersion={#AppVersion}
AppPublisher=nullpointio
AppPublisherURL=https://github.com/nullpointio/traypulse
AppSupportURL=https://github.com/nullpointio/traypulse/issues
; A fixed path keeps the tray icon GUIDs, and so the tray order, across upgrades.
DefaultDirName={localappdata}\Programs\TrayPulse
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableWelcomePage=yes
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableFinishedPage=yes
; TrayPulse is closed in [Code] instead, without a prompt.
CloseApplications=no
UninstallDisplayName=TrayPulse
UninstallDisplayIcon={app}\traypulse.exe
SetupIconFile=..\assets\traypulse.ico
; Tells the shell icons changed, so an upgrade shows the new app icon at once.
ChangesAssociations=yes
OutputDir=..\target\installer
OutputBaseFilename=traypulse-setup-v{#AppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Files]
Source: "..\target\release\traypulse.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userstartup}\TrayPulse"; Filename: "{app}\traypulse.exe"
Name: "{userprograms}\TrayPulse"; Filename: "{app}\traypulse.exe"

[Run]
Filename: "{app}\traypulse.exe"; Flags: nowait

[Code]
const
  WM_CLOSE = $0010;

{ Asks a running TrayPulse to quit, so it removes its own tray icons; kills it
  if it has not quit after two seconds. }
procedure StopTrayPulse;
var
  Wnd: HWND;
  I, ResultCode: Integer;
begin
  Wnd := FindWindowByClassName('TrayPulse');
  if Wnd = 0 then
    Exit;
  PostMessage(Wnd, WM_CLOSE, 0, 0);
  for I := 1 to 20 do
  begin
    if FindWindowByClassName('TrayPulse') = 0 then
      Exit;
    Sleep(100);
  end;
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/f /im traypulse.exe', '', SW_HIDE,
    ewWaitUntilTerminated, ResultCode);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopTrayPulse;
  Result := '';
end;

function InitializeUninstall(): Boolean;
begin
  StopTrayPulse;
  Result := True;
end;
