; Huefletch installer for Windows (Inno Setup 6).
;
; Built by Scripts/build-windows-installer.ps1, which publishes the app first:
;   ISCC.exe /DVersion=0.9.0 /DArch=x64 /DSourceDir=<publish folder> /DOutputDir=<folder> Huefletch.iss
;
; A per-user install: no administrator rights, in %LOCALAPPDATA%\Programs\Huefletch.
; It also installs or updates the Lightroom plug-in (asking to close Lightroom
; Classic when it is open), so the user only has to open Lightroom.
;
; A newer installer run over an older version replaces the whole program
; folder (no stale files) and never touches the user's keymap, settings and
; plug-in backups, which live in %APPDATA%\Huefletch. Uninstalling removes the
; app and its "open at login" entry, and keeps that folder and the Lightroom
; plug-in, as removing the app does on the Mac.
;
; Huefletch's "Update now" runs it as
;   <setup>.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS /HUEFLETCHRELAUNCH
; after checking its signed checksum, then quits. /HUEFLETCHRELAUNCH makes the
; installer wait for that Huefletch to be gone and open the new version at the end.

#ifndef Version
  #error Pass the version: /DVersion=x.y.z
#endif
#ifndef SourceDir
  #error Pass the published app: /DSourceDir=<folder with Huefletch.exe>
#endif
#ifndef Arch
  #define Arch "x64"
#endif
#ifndef OutputDir
  #define OutputDir "."
#endif

[Setup]
; Never change the AppId: Windows uses it to recognise upgrades.
AppId={{6EF094F6-359F-4563-B2CF-7F70924850AF}
AppName=Huefletch
AppVersion={#Version}
AppVerName=Huefletch {#Version}
AppPublisher=Huefletch
VersionInfoVersion={#NumericVersion}
DefaultDirName={localappdata}\Programs\Huefletch
; The plug-in cannot open Huefletch from a path with ", % or ^, so the folder is fixed.
DisableDirPage=yes
DefaultGroupName=Huefletch
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
#if Arch == "arm64"
ArchitecturesAllowed=arm64
#else
ArchitecturesAllowed=x64compatible
#endif
ArchitecturesInstallIn64BitMode={#Arch == "arm64" ? "arm64" : "x64compatible"}
MinVersion=10.0.17763
; A running Huefletch is closed before its files are replaced.
AppMutex=Local\org.huefletch.classic
CloseApplications=yes
RestartApplications=no
OutputDir={#OutputDir}
OutputBaseFilename=Huefletch-{#Version}-windows-{#Arch}-setup
SetupIconFile=..\Huefletch.App\Assets\Huefletch.ico
UninstallDisplayIcon={app}\Huefletch.exe
UninstallDisplayName=Huefletch
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[InstallDelete]
; An upgrade starts from an empty program folder. User data is never here.
Type: filesandordirs; Name: "{app}\*"

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{userprograms}\Huefletch"; Filename: "{app}\Huefletch.exe"; Parameters: "--show-window"

[Run]
Filename: "{app}\Huefletch.exe"; Parameters: "--show-window"; Description: "Open Huefletch"; Flags: nowait postinstall skipifsilent
; After "Update now" (silent, /HUEFLETCHRELAUNCH): the new version, in the background.
Filename: "{app}\Huefletch.exe"; Parameters: "--after-update"; Flags: nowait; Check: StartedByHuefletch

[Registry]
; Written by General → "Open at login"; only removed here.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Huefletch"; Flags: uninsdeletevalue dontcreatekey

[UninstallDelete]
Type: filesandordirs; Name: "{app}"

[Code]
const
  { Huefletch.exe --install-plugin exit codes (PluginInstaller.CommandLineOutcome). }
  PluginDone = 0;
  LightroomIsOpen = 2;
  { Held by the Huefletch that started this installer from "Update now" until it has quit (UpdateInstaller.cs). }
  UpdatingMutex = 'Local\org.huefletch.classic.updating';
  { How long to wait for it, in milliseconds. }
  QuitWait = 30000;

{ /HUEFLETCHRELAUNCH on the command line: Huefletch's "Update now" started this installer. }
function StartedByHuefletch(): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), '/HUEFLETCHRELAUNCH') = 0 then
    begin
      Result := True;
      Exit;
    end;
end;

{ Before AppMutex is checked: the Huefletch that started this update is quitting.
  Wait until it is gone, so its files are free (after the wait, CloseApplications
  still closes a copy that is left). }
function InitializeSetup(): Boolean;
var
  Waited: Integer;
begin
  Result := True;
  if not StartedByHuefletch() then
    Exit;
  Waited := 0;
  while CheckForMutexes(UpdatingMutex) and (Waited < QuitWait) do
  begin
    Sleep(200);
    Waited := Waited + 200;
  end;
  if Waited > 0 then
    Log(Format('Waited %d ms for Huefletch to quit.', [Waited]));
end;

function InstallPlugin(): Integer;
var
  ResultCode: Integer;
begin
  if not Exec(ExpandConstant('{app}\Huefletch.exe'), '--install-plugin', '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
    ResultCode := -1;
  Result := ResultCode;
end;

{ After the files are in place: the plug-in, so the user only has to open Lightroom. }
procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
begin
  if CurStep <> ssPostInstall then
    Exit;
  repeat
    Code := InstallPlugin();
    if (Code <> LightroomIsOpen) or WizardSilent then
      Break;
  until MsgBox('Lightroom Classic is open. Close it, then click Retry to install the Huefletch plug-in.' + #13#10#13#10 +
               'Click Cancel to skip it and install it later from Huefletch, with Lightroom Classic closed.',
               mbInformation, MB_RETRYCANCEL) <> IDRETRY;
  if (Code <> PluginDone) and (Code <> LightroomIsOpen) and not WizardSilent then
    MsgBox('The Lightroom plug-in could not be installed now. Huefletch shows why and installs it from its first-run guide.',
           mbInformation, MB_OK);
end;
