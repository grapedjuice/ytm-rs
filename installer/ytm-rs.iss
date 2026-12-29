; Inno Setup script for Aeri. The app was called ytm-rs before: its exe, its folder in
; %APPDATA% and this script keep that name.
; Build: cargo build --release, then
;   iscc installer\ytm-rs.iss
; Output: installer\Output\aeri-setup-<version>.exe
; ARM64: cargo build --release --target aarch64-pc-windows-msvc, then
;   iscc /DArm64 installer\ytm-rs.iss  ->  aeri-setup-<version>-arm64.exe

#define AppName "Aeri"
; A nightly build passes its own: iscc /DAppVersion=0.2.34-nightly.20261110
#ifndef AppVersion
  #define AppVersion "0.5.1"
#endif
#define AppExe "ytm-rs.exe"
#ifdef Arm64
  #define Arch "arm64"
  #define Suffix "-arm64"
  #define BinDir "..\target\aarch64-pc-windows-msvc\release"
#else
  #define Arch "x64compatible"
  #define Suffix ""
  #define BinDir "..\target\release"
#endif

[Setup]
AppId={{6E0B7C4A-2D1F-4C8E-9B3A-7F5D1E2A9C40}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=grapedjuice
AppPublisherURL=https://aerimusic.app
AppSupportURL=https://github.com/grapedjuice/aeri/issues
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
; Not the folder of an install from before the rename: RemoveOldShortcuts empties that one.
UsePreviousGroup=no
; Per-user install by default (no UAC prompt); the user can pick all-users instead.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed={#Arch}
ArchitecturesInstallIn64BitMode={#Arch}
MinVersion=10.0
OutputBaseFilename=aeri-setup-{#AppVersion}{#Suffix}
Compression=lzma2/ultra
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\assets\icon\icon.ico
UninstallDisplayIcon={app}\{#AppExe}
CloseApplications=yes

#ifdef Arm64
[Messages]
; Setup shows this when the processor isn't allowed, and on ARM64 that only happens on an
; Intel or AMD PC, where the default "doesn't support this version of Windows" misleads (#117).
WindowsVersionNotSupported=This is the Aeri installer for Windows on ARM PCs, and this PC has an Intel or AMD processor.%n%nDownload aeri-setup-{#AppVersion}.exe instead, the one without -arm64 in its name.
#endif

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#BinDir}\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
; Settings › App icon's icons, where every user can read them, for the shortcuts below.
Source: "..\assets\icon\variants\*.ico"; DestDir: "{app}\icons"; Flags: ignoreversion

[Icons]
; With the app icon picked in Settings, so an update doesn't put the classic one back.
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"; IconFilename: "{code:ShortcutIcon}"
Name: "{group}\Uninstall {#AppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; IconFilename: "{code:ShortcutIcon}"; Tasks: desktopicon; Check: ShouldCreateDesktopIcon

[Registry]
; aeri:// links (jam invites, themes), and the ytm-rs:// ones from before the rename.
; HKA is HKCU for per-user installs, HKLM for all-users. The installed app also re-registers itself under HKCU on launch
; (an all-users uninstall removes those in CurUninstallStepChanged).
Root: HKA; Subkey: "Software\Classes\ytm-rs"; ValueType: string; ValueName: ""; ValueData: "URL:ytm-rs Protocol"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\ytm-rs"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\ytm-rs\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"",0"
Root: HKA; Subkey: "Software\Classes\ytm-rs\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" ""%1"""
Root: HKA; Subkey: "Software\Classes\aeri"; ValueType: string; ValueName: ""; ValueData: "URL:aeri Protocol"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\aeri"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\aeri\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"",0"
Root: HKA; Subkey: "Software\Classes\aeri\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" ""%1"""
; Settings › General › Open when you sign in writes this value; it goes with the app.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "ytm-rs"; Flags: uninsdeletevalue dontcreatekey

[UninstallDelete]
; Installers downloaded by the in-app updater.
Type: filesandordirs; Name: "{userappdata}\ytm-rs\data\updates"
; The app's own Start menu shortcut on an all-users install, for a custom app icon, by its
; name now and from before the rename.
Type: files; Name: "{userprograms}\{#AppName}\{#AppName}.lnk"
Type: files; Name: "{userprograms}\{#AppName}\ytm-rs.lnk"
Type: dirifempty; Name: "{userprograms}\{#AppName}"
Type: files; Name: "{userprograms}\ytm-rs\ytm-rs.lnk"
Type: dirifempty; Name: "{userprograms}\ytm-rs"

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[Code]
const
  // Settings › App icon's icons but Classic, as named in appicon.rs (a test checks).
  IconVariants = ',official,smilering,gear,wave,vinyl,lyrics,duet,kawarp,fluent,';
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{6E0B7C4A-2D1F-4C8E-9B3A-7F5D1E2A9C40}_is1';

var
  WasInstalled: Boolean;
  HadDesktopIcon: Boolean;
  DesktopTaskAdjusted: Boolean;

function IsAlreadyInstalled(): Boolean;
begin
  Result := RegKeyExists(HKA, UninstallKey) or FileExists(ExpandConstant('{app}\{#AppExe}'));
end;

function DesktopShortcutExists(): Boolean;
begin
  Result := FileExists(ExpandConstant('{autodesktop}\{#AppName}.lnk'))
    or FileExists(ExpandConstant('{autodesktop}\ytm-rs.lnk'));
end;

function HasExplicitTasksParam(): Boolean;
var
  I: Integer;
  Arg: String;
begin
  Result := False;
  for I := 1 to ParamCount do
  begin
    Arg := Uppercase(ParamStr(I));
    if (Pos('/TASKS=', Arg) = 1) or (Pos('/MERGETASKS=', Arg) = 1) then
    begin
      Result := True;
      Exit;
    end;
  end;
end;

// Silent updates keep the previous tasks from the registry, which would put the desktop
// shortcut back after the user deleted it. Only recreate it when one was still there, or
// when the caller asked for tasks explicitly.
function ShouldCreateDesktopIcon(): Boolean;
begin
  Result := (not WizardSilent) or (not WasInstalled) or HadDesktopIcon or HasExplicitTasksParam();
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  // On an interactive upgrade, don't pre-check the desktop shortcut task if the user
  // deleted the shortcut since the last install. Adjusted once so re-checking it sticks.
  if (CurPageID = wpSelectTasks) and (not DesktopTaskAdjusted) then
  begin
    DesktopTaskAdjusted := True;
    if IsAlreadyInstalled() and (not DesktopShortcutExists()) and (not HasExplicitTasksParam()) then
      WizardSelectTasks('!desktopicon');
  end;
end;

// The icon for the app's shortcuts: the one picked in Settings › App icon (the app saves its
// name in its data folder) when it's one of IconVariants and in {app}\icons, else the exe's
// own, the classic one. The app points its shortcuts at the same file (appicon.rs).
function ShortcutIcon(Param: String): String;
var
  Saved: AnsiString;
  Id, Ico: String;
begin
  Result := ExpandConstant('{app}\{#AppExe}');
  if not LoadStringFromFile(ExpandConstant('{userappdata}\ytm-rs\data\app_icon'), Saved) then
    Exit;
  Id := Trim(String(Saved));
  // Only a name from the list: never a path, nor an icon an older version left behind.
  if (Id = '') or (Pos(',', Id) > 0) or (Pos(',' + Id + ',', IconVariants) = 0) then
    Exit;
  Ico := ExpandConstant('{app}\icons\') + Id + '.ico';
  if FileExists(Ico) then
    Result := Ico;
end;

// Removes the shortcuts an install from before the rename left, each only once the one by
// the new name is there: the desktop one stays if this install made no new one.
procedure RemoveOldShortcuts(Folder: String);
begin
  if FileExists(ExpandConstant('{group}\{#AppName}.lnk')) then
  begin
    DeleteFile(Folder + '\ytm-rs.lnk');
    DeleteFile(Folder + '\Uninstall ytm-rs.lnk');
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  // Snapshot before [Files] copies the exe and [Icons] checks ShouldCreateDesktopIcon.
  if CurStep = ssInstall then
  begin
    WasInstalled := IsAlreadyInstalled();
    HadDesktopIcon := DesktopShortcutExists();
    Exit;
  end;
  // After [Icons], and once nothing can roll the install back.
  if CurStep <> ssPostInstall then
    Exit;
  RemoveOldShortcuts(ExpandConstant('{autoprograms}\ytm-rs'));
  RemoveDir(ExpandConstant('{autoprograms}\ytm-rs'));
  // Going back to a version from before the rename puts them in the new folder.
  RemoveOldShortcuts(ExpandConstant('{group}'));
  if FileExists(ExpandConstant('{autodesktop}\{#AppName}.lnk')) then
    DeleteFile(ExpandConstant('{autodesktop}\ytm-rs.lnk'));
end;

// Removes the link scheme the app registered for this user at launch, if it still opens this
// install's exe: a per-user install beside this one has the same key.
procedure RemoveUserScheme(Scheme: String);
var
  Key, Command: String;
begin
  Key := 'Software\Classes\' + Scheme;
  if RegQueryStringValue(HKCU, Key + '\shell\open\command', '', Command)
    and (CompareText(Command, ExpandConstant('"{app}\{#AppExe}" "%1"')) = 0) then
    RegDeleteKeyIncludingSubkeys(HKCU, Key);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  // A per-user install's own keys are those in [Registry], which go with it.
  if (CurUninstallStep <> usPostUninstall) or not IsAdminInstallMode then
    Exit;
  RemoveUserScheme('aeri');
  RemoveUserScheme('ytm-rs');
end;
