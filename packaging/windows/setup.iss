; Compile with scripts/build-installer.ps1 from a built Windows distribution.
[Setup]
AppId={{1B3F31BE-3689-41AC-9BD4-59590382803A}
AppName={cm:ProductName}
AppVersion={#AppVersion}
AppPublisher=willimt
AppPublisherURL=https://github.com/willimt/FolioFerry
AppSupportURL=https://github.com/willimt/FolioFerry/issues
DefaultDirName={localappdata}\Programs\FolioFerry
DefaultGroupName=FolioFerry
UsePreviousGroup=no
DisableProgramGroupPage=yes
AllowNoIcons=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern
SetupIconFile=..\..\assets\icons\FolioFerry.ico
UninstallDisplayIcon={app}\FolioFerry.exe
Compression=lzma2
SolidCompression=yes
OutputBaseFilename=FolioFerry-{#AppVersion}-windows-x64-setup
VersionInfoVersion={#AppVersion}.0
VersionInfoCompany=willimt
VersionInfoProductName=页渡 · FolioFerry
VersionInfoDescription=FolioFerry Setup
ChangesAssociations=yes

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "zh"; MessagesFile: "ChineseSimplified.isl"

[CustomMessages]
en.ProductName=FolioFerry
zh.ProductName=页渡 · FolioFerry

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#PayloadDir}\FolioFerry.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\pdfium.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\vcruntime140.dll"; DestDir: "{app}"; Flags: ignoreversion
; This marker enables the reader's existing per-user incremental updater.
Source: "{#PayloadDir}\FolioFerry.portable"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\dictionaries\ecdict-en-zh-v1.tsv.gz"; DestDir: "{app}\dictionaries"; Flags: ignoreversion
Source: "{#PayloadDir}\licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{group}\{cm:ProductName}"; Filename: "{app}\FolioFerry.exe"
Name: "{userdesktop}\{cm:ProductName}"; Filename: "{app}\FolioFerry.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\FolioFerry.exe"; Description: "{cm:LaunchProgram,{cm:ProductName}}"; Flags: nowait postinstall skipifsilent

[INI]
Filename: "{app}\FolioFerry.install.ini"; Section: "Setup"; Key: "Language"; String: "{language}"

[UninstallDelete]
Type: files; Name: "{app}\FolioFerry.install.ini"
; Only remove the updater's managed store. The reader's profile and fallback
; FolioFerryData directory can contain the user's notes and reading history.
Type: filesandordirs; Name: "{app}\FolioFerryVersions"
Type: filesandordirs; Name: "{app}\PaperRippleVersions"

[Code]
var
  LegacyUpgrade: Boolean;

function OwnsAssociation(const Brand, Launcher: String): Boolean;
var
  Command: String;
begin
  Result := RegQueryStringValue(HKCU, 'Software\Classes\' + Brand + '.PDF\shell\open\command', '', Command)
    and (CompareText(Command, '"' + ExpandConstant('{app}\') + Launcher + '" "%1"') = 0);
end;

procedure RemoveCapabilities(const Brand: String);
var
  Registered, Caps: String;
begin
  Caps := 'Software\' + Brand + '\Capabilities';
  RegDeleteKeyIncludingSubkeys(HKCU, Caps);
  if RegQueryStringValue(HKCU, 'Software\RegisteredApplications', Brand, Registered)
     and (CompareText(Registered, Caps) = 0) then
    RegDeleteValue(HKCU, 'Software\RegisteredApplications', Brand);
end;

procedure CurStepChanged(Step: TSetupStep);
var
  Launcher, Command, Icon, Caps: String;
  OldHandler, NewHandler: Boolean;
begin
  if Step = ssInstall then
    LegacyUpgrade := FileExists(ExpandConstant('{app}\PaperRipple.exe'))
      and FileExists(ExpandConstant('{app}\PaperRipple.install.ini'));
  if (Step <> ssPostInstall) or not LegacyUpgrade then Exit;
  { Remove obsolete installer-owned files only after the new launcher is in place. }
  DeleteFile(ExpandConstant('{userprograms}\PaperRipple\PaperRipple.lnk'));
  RemoveDir(ExpandConstant('{userprograms}\PaperRipple'));
  DeleteFile(ExpandConstant('{userdesktop}\PaperRipple.lnk'));
  DeleteFile(ExpandConstant('{app}\PaperRipple.exe'));
  DeleteFile(ExpandConstant('{app}\PaperRipple.portable'));
  DeleteFile(ExpandConstant('{app}\PaperRipple.install.ini'));
  OldHandler := OwnsAssociation('PaperRipple', 'PaperRipple.exe');
  { An incrementally updated reader may have registered the new ProgID from the old root. }
  NewHandler := OwnsAssociation('FolioFerry', 'PaperRipple.exe') or
    (OldHandler and not RegKeyExists(HKCU, 'Software\Classes\FolioFerry.PDF'));
  Launcher := ExpandConstant('{app}\FolioFerry.exe');
  Command := '"' + Launcher + '" "%1"';
  Icon := '"' + Launcher + '",0';
  if OldHandler then
  begin
    { Windows may retain a UserChoice for the old ProgID. Keep it functional. }
    RegWriteStringValue(HKCU, 'Software\Classes\PaperRipple.PDF\shell\open\command', '', Command);
    RegWriteStringValue(HKCU, 'Software\Classes\PaperRipple.PDF\DefaultIcon', '', Icon);
    RemoveCapabilities('PaperRipple');
  end;
  if not NewHandler then Exit;
  RegWriteStringValue(HKCU, 'Software\Classes\FolioFerry.PDF', '', 'PDF');
  RegWriteStringValue(HKCU, 'Software\Classes\FolioFerry.PDF\shell\open\command', '', Command);
  RegWriteStringValue(HKCU, 'Software\Classes\FolioFerry.PDF\DefaultIcon', '', Icon);
  Caps := 'Software\FolioFerry\Capabilities';
  RegWriteStringValue(HKCU, Caps, 'ApplicationName', CustomMessage('ProductName'));
  RegWriteStringValue(HKCU, Caps, 'ApplicationDescription', CustomMessage('ProductName') + ' PDF');
  RegWriteStringValue(HKCU, Caps, 'ApplicationIcon', Icon);
  RegWriteStringValue(HKCU, Caps + '\FileAssociations', '.pdf', 'FolioFerry.PDF');
  RegWriteStringValue(HKCU, 'Software\RegisteredApplications', 'FolioFerry', Caps);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step <> usPostUninstall then Exit;
  if OwnsAssociation('FolioFerry', 'FolioFerry.exe') then
  begin
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Classes\FolioFerry.PDF');
    RemoveCapabilities('FolioFerry');
  end;
  if OwnsAssociation('PaperRipple', 'FolioFerry.exe') then
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Classes\PaperRipple.PDF');
end;
