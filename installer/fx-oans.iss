; FX OANS installer (Inno Setup 6). The AppId is an earlier program's, so that it takes that one's
; place rather than standing beside it: both answer the same address and patch the same aircraft.
; /UPDATE=t[w][s] is how FX OANS updates itself: the maps that are switched on are brought up to
; date, no others are added, and the program opens again (w: with its window, s: serving).
; Build with: build.ps1

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#define AppName "FX OANS"
#define AppExe "FX OANS.exe"
#define Root ".."
; Another one for testing the installer without touching an installed copy.
#ifndef MyAppId
  #define MyAppId "{{6B2E8F3A-4C1D-4E7B-9A55-3F0C2D8E1A47}"
#endif

[Setup]
AppId={#MyAppId}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=FX OANS
AppPublisherURL=https://github.com/toerkenelmo/FXOANS
AppSupportURL=https://github.com/toerkenelmo/FXOANS/issues
AppUpdatesURL=https://github.com/toerkenelmo/FXOANS/releases
VersionInfoVersion={#AppVersion}
; Installs for the current user by default, so no administrator prompt; the page
; offering an install for all users is there for those who want it.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={localappdata}\Programs\FXOANS
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern
SetupIconFile={#Root}\assets\fx-oans.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
LicenseFile={#Root}\LICENSE
OutputDir={#Root}\dist
OutputBaseFilename=FX-OANS-Setup-{#AppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
; No AppMutex: it stops the setup before PrepareToInstall can ask a running copy to quit.
CloseApplications=no

ShowLanguageDialog=auto

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"

[Tasks]
Name: "a220map"; Description: "Install the airport moving map for the Synaptic A220 into Microsoft Flight Simulator 2020 and 2024"; GroupDescription: "Simulators:"
Name: "a320oans"; Description: "Fenix A320: OANS"; GroupDescription: "Simulators:"
Name: "a330oans"; Description: "Add the A330 OANS airport moving map to the Headwind A330's navigation displays"; GroupDescription: "Simulators:"
Name: "oans"; Description: "iniBuilds A350 V2 + A380: OANS"; GroupDescription: "Simulators:"
Name: "a380x"; Description: "FlyByWire A380X (Windows asks for administrator permission)"; GroupDescription: "Simulators:"; Flags: unchecked
Name: "startup"; Description: "Open FX OANS in the notification area when Windows starts"; GroupDescription: "Starting up:"; Flags: unchecked
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Root}\target\release\fx-oans.exe"; DestDir: "{app}"; DestName: "{#AppExe}"; Flags: ignoreversion
Source: "{#Root}\packages\msfs-a220-amm\*"; DestDir: "{app}\msfs\zzz-amdb-a220-amm"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Root}\dist\packages\msfs-a320-oans\*"; DestDir: "{app}\msfs\amdb-a320-oans"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Root}\dist\packages\msfs-a350-oans\*"; DestDir: "{app}\msfs\amdb-a350-oans"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Root}\packages\msfs-a330-oans\*"; DestDir: "{app}\msfs\amdb-a330-oans"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Root}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Root}\CHANGELOG.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Root}\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[InstallDelete]
Type: filesandordirs; Name: "{app}\msfs\amdb-a320-oans"
Type: filesandordirs; Name: "{app}\msfs\amdb-a350-oans"
Type: files; Name: "{app}\AMDB Bridge.exe"
Type: files; Name: "{app}\amdb-bridge.exe"
Type: files; Name: "{app}\amdbgen.exe"
Type: files; Name: "{app}\FBI.exe"
Type: files; Name: "{autoprograms}\FBI.lnk"
Type: files; Name: "{autodesktop}\FBI.lnk"
Type: files; Name: "{app}\WebView2Loader.dll"
Type: files; Name: "{autoprograms}\AMDB Bridge.lnk"
Type: files; Name: "{autodesktop}\AMDB Bridge.lnk"

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Parameters: "--adopt"; Flags: runhidden waituntilterminated
Filename: "{app}\{#AppExe}"; Parameters: "--install-a220"; StatusMsg: "Installing the A220 moving map..."; Tasks: a220map; Check: not IsUpdate; Flags: runhidden waituntilterminated
Filename: "{app}\{#AppExe}"; Parameters: "--install-a320-oans"; StatusMsg: "Adding the A320 OANS to the Fenix A320..."; Tasks: a320oans; Check: not IsUpdate; Flags: runhidden waituntilterminated
; Unticked, a copy already in the simulator is still brought up to this version.
Filename: "{app}\{#AppExe}"; Parameters: "--update-a320-oans"; StatusMsg: "Updating the A320 OANS..."; Tasks: not a320oans; Check: not IsUpdate; Flags: runhidden waituntilterminated
Filename: "{app}\{#AppExe}"; Parameters: "--install-a330-oans"; StatusMsg: "Adding the A330 OANS to the Headwind A330..."; Tasks: a330oans; Check: not IsUpdate; Flags: runhidden waituntilterminated
Filename: "{app}\{#AppExe}"; Parameters: "--update-a330-oans"; StatusMsg: "Updating the A330 OANS..."; Tasks: not a330oans; Check: not IsUpdate; Flags: runhidden waituntilterminated
Filename: "{app}\{#AppExe}"; Parameters: "--install-oans"; StatusMsg: "A350 + A380 OANS..."; Tasks: oans; Check: not IsUpdate; Flags: runhidden waituntilterminated
Filename: "{app}\{#AppExe}"; Parameters: "--setup-navigraph on"; StatusMsg: "FlyByWire A380X..."; Tasks: a380x; Check: not IsUpdate; Flags: runhidden waituntilterminated
Filename: "{app}\{#AppExe}"; Parameters: "--run-at-login on"; Tasks: startup; Check: not IsUpdate; Flags: runhidden waituntilterminated
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,FX OANS}"; Flags: postinstall nowait skipifsilent
Filename: "{app}\{#AppExe}"; Parameters: "--update-maps"; Check: IsUpdate; Flags: runhidden waituntilterminated
Filename: "{app}\{#AppExe}"; Parameters: "{code:OpenAgain}"; Check: IsUpdate; Flags: nowait runasoriginaluser

[UninstallRun]
; Takes the A220 map back out of every simulator (restoring any map it set aside), and
; removes the start-up entries, the A350 patch, the hosts-file redirect and certificate.
Filename: "{app}\{#AppExe}"; Parameters: "--uninstall"; RunOnceId: "FXOANSCleanup"; Flags: runhidden waituntilterminated

[Code]
var
  Installed: Boolean;

function IsUpdate(): Boolean;
begin
  Result := ExpandConstant('{param:UPDATE|}') <> '';
end;

function OpenAgain(Param: String): String;
begin
  Result := '';
  if Pos('w', ExpandConstant('{param:UPDATE|}')) = 0 then
    Result := '--tray ';
  if Pos('s', ExpandConstant('{param:UPDATE|}')) > 0 then
    Result := Result + '--serve';
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    Installed := True;
end;

{ An update that did not go through leaves the old version: open that again. }
procedure DeinitializeSetup();
var
  Code: Integer;
begin
  if IsUpdate and not Installed then
  try
    Exec(ExpandConstant('{app}\{#AppExe}'), OpenAgain(''), '', SW_SHOWNORMAL, ewNoWait, Code);
  except
  end;
end;

{ Signal the quit event a running copy listens on, then wait for it to let go of its
  single-instance mutex -- and so of the .exe -- before files are replaced. The copy is not
  started again to ask it: launching the .exe would itself lock the file the update must
  replace, which is what once made the update roll back with "file in use". The event and
  mutex carry a descriptor that lets this installer, running as the user, signal a copy that
  elevated itself for the Navigraph redirect. }
function OpenEventW(DesiredAccess: LongWord; InheritHandle: Boolean; Name: string): THandle;
  external 'OpenEventW@kernel32.dll stdcall';
function OpenMutexW(DesiredAccess: LongWord; InheritHandle: Boolean; Name: string): THandle;
  external 'OpenMutexW@kernel32.dll stdcall';
function SetEventApi(hEvent: THandle): Boolean;
  external 'SetEvent@kernel32.dll stdcall';
function CloseHandleApi(hObject: THandle): Boolean;
  external 'CloseHandle@kernel32.dll stdcall';

procedure QuitRunningCopy();
var
  Event, Mutex: THandle;
  I: Integer;
begin
  Event := OpenEventW($0002, False, 'AMDBBridge.Quit');  { EVENT_MODIFY_STATE }
  if Event <> 0 then
  begin
    SetEventApi(Event);
    CloseHandleApi(Event);
  end;
  { Up to ~20 s for the copy to close and drop the mutex; gone already means nothing to wait for. }
  for I := 1 to 100 do
  begin
    Mutex := OpenMutexW($00100000, False, 'AMDBBridge.Instance');  { SYNCHRONIZE }
    if Mutex = 0 then
      Exit;
    CloseHandleApi(Mutex);
    Sleep(200);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  QuitRunningCopy();
  Result := '';
end;

function InitializeUninstall(): Boolean;
begin
  QuitRunningCopy();
  Result := True;
end;

{ Built airports can run to gigabytes; they are the user's to keep or delete. }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Data: String;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    Data := ExpandConstant('{localappdata}\amdb-bridge');
    if DirExists(Data) and not UninstallSilent() then
      if MsgBox('Also delete FX OANS''s settings and the airports it built?' + #13#10#13#10 +
                'These are in ' + Data + ' (or the folder you chose for them). Keep them if you plan to reinstall.',
                mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
        DelTree(Data, True, True, True);
  end;
end;
