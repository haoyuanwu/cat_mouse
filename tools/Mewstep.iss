#ifndef MewstepExe
  #define MewstepExe AddBackslash(SourcePath) + "..\dist\Mewstep.exe"
#endif
#define Product "爪爪跟班 Mewstep"
#define Version GetFileProductVersionString(MewstepExe)
#define ProjectURL "https://github.com/haoyuanwu/cat_mouse"
#if Version == ""
  #error The Windows executable needs a product version. Build with the Windows SDK installed.
#endif

[Setup]
AppId=app.mewstep.desktop
AppName={#Product}
AppVersion={#Version}
AppPublisher=Mewstep
AppPublisherURL={#ProjectURL}
AppSupportURL={#ProjectURL}/issues
AppUpdatesURL={#ProjectURL}/releases
VersionInfoVersion={#GetVersionNumbersString(MewstepExe)}
VersionInfoTextVersion={#Version}
VersionInfoProductName={#Product}
VersionInfoProductTextVersion={#Version}
VersionInfoDescription={#Product} Setup
VersionInfoOriginalFileName=Mewstep-Setup.exe
SetupArchitecture=x64
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.15063
PrivilegesRequired=lowest
DefaultDirName={userpf}\Mewstep
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\Mewstep.exe
SetupIconFile=..\assets\mewstep.ico
WizardStyle=modern dynamic
ShowLanguageDialog=auto
RestartApplications=no
Compression=lzma2/max
SolidCompression=yes
OutputDir=..\dist
OutputBaseFilename=Mewstep-Setup

[Languages]
Name: "zhcn"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
zhcn.CloseMewstep=爪爪跟班正在运行。请右键点击系统托盘中的猫咪，选择「退出爪爪跟班」，再重试。
en.CloseMewstep=Mewstep is running. Right-click the cat in the notification area, choose the last menu item to quit, then retry.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#MewstepExe}"; DestDir: "{app}"; DestName: "Mewstep.exe"

[Icons]
Name: "{userprograms}\{#Product}"; Filename: "{app}\Mewstep.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\{#Product}"; Filename: "{app}\Mewstep.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\Mewstep.exe"; WorkingDir: "{app}"; Description: "{cm:LaunchProgram,{#Product}}"; Flags: nowait postinstall skipifsilent

[Code]
// Both portable and installed builds own this tray window. Let the user
// close the app normally so the optional system cursor is restored.
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if FindWindowByWindowName('Mewstep.Tray.1') <> 0 then
    Result := CustomMessage('CloseMewstep');
end;

function InitializeUninstall(): Boolean;
begin
  Result := False;
  while FindWindowByWindowName('Mewstep.Tray.1') <> 0 do
  begin
    if UninstallSilent then Exit;
    if SuppressibleMsgBox(CustomMessage('CloseMewstep'), mbInformation,
        MB_RETRYCANCEL, IDCANCEL) <> IDRETRY then Exit;
  end;
  Result := True;
end;
