; Compile with scripts/build-installer.ps1 from a built Windows distribution.
[Setup]
AppId={{1B3F31BE-3689-41AC-9BD4-59590382803A}
AppName=PaperRipple
AppVersion={#AppVersion}
AppPublisher=willimt
AppPublisherURL=https://github.com/willimt/PaperRipple
AppSupportURL=https://github.com/willimt/PaperRipple/issues
DefaultDirName={localappdata}\Programs\PaperRipple
DefaultGroupName=PaperRipple
DisableProgramGroupPage=yes
AllowNoIcons=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern
SetupIconFile=..\..\assets\icons\PaperRipple.ico
UninstallDisplayIcon={app}\PaperRipple.exe
Compression=lzma2
SolidCompression=yes
OutputBaseFilename=PaperRipple-{#AppVersion}-windows-x64-setup
VersionInfoVersion={#AppVersion}.0
VersionInfoCompany=willimt
VersionInfoProductName=PaperRipple
VersionInfoDescription=PaperRipple Setup
ChangesAssociations=yes

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "zh"; MessagesFile: "ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#PayloadDir}\PaperRipple.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\pdfium.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\vcruntime140.dll"; DestDir: "{app}"; Flags: ignoreversion
; This marker enables the reader's existing per-user incremental updater.
Source: "{#PayloadDir}\PaperRipple.portable"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\dictionaries\ecdict-en-zh-v1.tsv.gz"; DestDir: "{app}\dictionaries"; Flags: ignoreversion
Source: "{#PayloadDir}\licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{group}\PaperRipple"; Filename: "{app}\PaperRipple.exe"
Name: "{userdesktop}\PaperRipple"; Filename: "{app}\PaperRipple.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\PaperRipple.exe"; Description: "{cm:LaunchProgram,PaperRipple}"; Flags: nowait postinstall skipifsilent

[INI]
Filename: "{app}\PaperRipple.install.ini"; Section: "Setup"; Key: "Language"; String: "{language}"

[UninstallDelete]
Type: files; Name: "{app}\PaperRipple.install.ini"
; Only remove the updater's managed store. The reader's profile and fallback
; PaperRippleData directory can contain the user's notes and reading history.
Type: filesandordirs; Name: "{app}\PaperRippleVersions"

[Code]
procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Command, Registered: String;
begin
  if Step <> usPostUninstall then Exit;
  { Settings registers the launcher only on request. A separate portable
    copy might now own these entries, so check the launcher before removing. }
  if RegQueryStringValue(HKCU, 'Software\Classes\PaperRipple.PDF\shell\open\command', '', Command)
     and (CompareText(Command, '"' + ExpandConstant('{app}\PaperRipple.exe') + '" "%1"') = 0) then
  begin
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Classes\PaperRipple.PDF');
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\PaperRipple\Capabilities');
    if RegQueryStringValue(HKCU, 'Software\RegisteredApplications', 'PaperRipple', Registered)
       and (CompareText(Registered, 'Software\PaperRipple\Capabilities') = 0) then
      RegDeleteValue(HKCU, 'Software\RegisteredApplications', 'PaperRipple');
  end;
end;
