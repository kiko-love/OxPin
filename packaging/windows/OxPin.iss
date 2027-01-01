[Setup]
AppId={{A5F8510B-16E5-4DAE-8C2C-7E94E283195A}
AppName=OxPin
AppVersion=0.6.0
AppPublisher=OxPin contributors
AppPublisherURL=https://github.com/kiko-love/OxPin
AppSupportURL=https://github.com/kiko-love/OxPin/issues
AppUpdatesURL=https://github.com/kiko-love/OxPin/releases
DefaultDirName={localappdata}\Programs\OxPin
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
DisableDirPage=no
WizardStyle=modern
SetupIconFile=..\OxPin.ico
UninstallDisplayIcon={app}\OxPin.ico
UninstallDisplayName=OxPin
Compression=lzma2
SolidCompression=yes
OutputDir=..\..\dist\setup
OutputBaseFilename=OxPin-0.6.0-preview-windows-x64-setup
VersionInfoVersion=0.6.0.0
CloseApplications=yes
RestartApplications=no
UsePreviousTasks=yes

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "zh"; MessagesFile: "ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "package\OxPin.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "package\*"; Excludes: "\OxPin.exe"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\OxPin.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "OxPin.iss"; DestDir: "{app}\source\packaging\windows"; Flags: ignoreversion
Source: "Build.ps1"; DestDir: "{app}\source\packaging\windows"; Flags: ignoreversion
Source: "..\Make-Icon.ps1"; DestDir: "{app}\source\packaging"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\OxPin"; Filename: "{app}\OxPin.exe"; IconFilename: "{app}\OxPin.ico"; WorkingDir: "{app}"
Name: "{userdesktop}\OxPin"; Filename: "{app}\OxPin.exe"; IconFilename: "{app}\OxPin.ico"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\OxPin.exe"; Parameters: "--settings"; Description: "{cm:LaunchProgram,OxPin}"; Flags: nowait postinstall skipifsilent

[Code]
function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID = wpSelectDir) and FileExists(ExpandConstant('{app}\OxPin.exe')) and
     not FileExists(ExpandConstant('{app}\unins000.exe')) then
  begin
    if ActiveLanguage = 'zh' then
      MsgBox('请另选安装目录，以保留现有便携版。', mbError, MB_OK)
    else
      MsgBox('Choose another folder to keep your portable copy.', mbError, MB_OK);
    Result := False;
  end;
end;
