; Compile with scripts/build-installer.ps1 from a built Windows distribution.
[Setup]
AppId={{1B3F31BE-3689-41AC-9BD4-59590382803A}
AppName={cm:ProductName}
AppVersion={#AppVersion}
AppPublisher=willimt
AppPublisherURL=https://github.com/willimt/FolioFerry
AppSupportURL=https://github.com/willimt/FolioFerry/issues
DefaultDirName={code:DefaultInstallDirectory}
DisableDirPage=no
DisableReadyPage=no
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
CreateUninstallRegKey=CanRegisterUninstall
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
en.ChooseWritableDir=Setup cannot write to this folder:%n%n%1%n%nChoose a different installation folder.
zh.ChooseWritableDir=安装程序无法写入这个文件夹：%n%n%1%n%n请另外选择一个可写的安装位置。
en.LocalUninstall=Windows does not allow an Installed apps entry here. To uninstall, run the uninstaller (unins*.exe) in the installation folder.
zh.LocalUninstall=当前权限无法添加「已安装的应用」条目。卸载时请打开安装目录中的卸载程序（unins*.exe）。
en.LocalLaunch=The Start menu is read-only. Open FolioFerry.exe in the installation folder to launch the reader.
zh.LocalLaunch=开始菜单不可写。以后可在安装目录中双击 FolioFerry.exe 启动页渡。

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked; Check: CanWriteInstallDirectory(ExpandConstant('{userdesktop}'))

[Files]
Source: "{#PayloadDir}\FolioFerry.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\pdfium.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\vcruntime140.dll"; DestDir: "{app}"; Flags: ignoreversion
; This marker enables the reader's existing per-user incremental updater.
Source: "{#PayloadDir}\FolioFerry.portable"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PayloadDir}\dictionaries\ecdict-en-zh-v1.tsv.gz"; DestDir: "{app}\dictionaries"; Flags: ignoreversion
Source: "{#PayloadDir}\licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{group}\{cm:ProductName}"; Filename: "{app}\FolioFerry.exe"; Check: CanCreateStartMenuShortcut
Name: "{userdesktop}\{cm:ProductName}"; Filename: "{app}\FolioFerry.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\FolioFerry.exe"; Description: "{cm:LaunchProgram,{cm:ProductName}}"; Flags: nowait postinstall skipifsilent runascurrentuser; BeforeInstall: RestoreReaderTemp; AfterInstall: RestoreSetupTemp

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
  SuggestedDirectory: String;
  CheckedUninstallKey, CanWriteUninstallKey: Boolean;

function CanWriteInstallDirectory(Dir: String): Boolean;
var
  Parent, Probe: String;
begin
  Result := False;
  while not DirExists(Dir) do
  begin
    if FileExists(Dir) then Exit;
    Parent := ExtractFileDir(Dir);
    if (Parent = '') or (Parent = Dir) then Exit;
    Dir := Parent;
  end;
  try
    Probe := GenerateUniqueName(Dir, '.tmp');
    if (Probe = '') or not CreateDir(Probe) then Exit;
    try
      Result := SaveStringToFile(Probe + '\write.tmp', 'test', False);
    finally
      DeleteFile(Probe + '\write.tmp');
      RemoveDir(Probe);
    end;
  except
    Log('Directory write check failed: ' + Dir + ': ' + GetExceptionMessage);
  end;
end;

function DefaultInstallDirectory(Param: String): String;
var
  Locations: TArrayOfString;
  I: Integer;
begin
  if SuggestedDirectory = '' then
  begin
    SetArrayLength(Locations, 3);
    Locations[0] := ExpandConstant('{localappdata}\Programs\FolioFerry');
    Locations[1] := ExpandConstant('{localappdata}\Apps\FolioFerry');
    Locations[2] := ExpandConstant('{%USERPROFILE}\Applications\FolioFerry');
    if GetEnv('FOLIOFERRY_SETUP_SOURCE_DIR') <> '' then
    begin
      SetArrayLength(Locations, 4);
      Locations[3] := AddBackslash(GetEnv('FOLIOFERRY_SETUP_SOURCE_DIR')) + 'Applications\FolioFerry';
    end;
    SuggestedDirectory := Locations[0];
    for I := 0 to GetArrayLength(Locations) - 1 do
      if CanWriteInstallDirectory(Locations[I]) then
      begin
        SuggestedDirectory := Locations[I];
        Break;
      end;
  end;
  Result := SuggestedDirectory;
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID <> wpSelectDir) or WizardSilent then Exit;
  Result := CanWriteInstallDirectory(WizardDirValue);
  if not Result then
    SuppressibleMsgBox(FmtMessage(CustomMessage('ChooseWritableDir'), [WizardDirValue]),
      mbError, MB_OK, IDOK);
end;

function CanCreateStartMenuShortcut: Boolean;
begin
  Result := CanWriteInstallDirectory(ExpandConstant('{group}'));
end;

function CanRegisterUninstall: Boolean;
var
  Probe: String;
begin
  if not CheckedUninstallKey then
  begin
    Probe := 'Software\Microsoft\Windows\CurrentVersion\Uninstall\FolioFerry-check-' +
      ExtractFileName(ExpandConstant('{tmp}'));
    if not RegKeyExists(HKCU64, Probe) then
    begin
      CanWriteUninstallKey := RegWriteDWordValue(HKCU64, Probe, 'SystemComponent', 1);
      if CanWriteUninstallKey then RegDeleteKeyIncludingSubkeys(HKCU64, Probe);
    end;
    CheckedUninstallKey := True;
  end;
  Result := CanWriteUninstallKey;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID <> wpReady then Exit;
  if not CanCreateStartMenuShortcut then WizardForm.ReadyMemo.Lines.Add(CustomMessage('LocalLaunch'));
  if not CanRegisterUninstall then WizardForm.ReadyMemo.Lines.Add(CustomMessage('LocalUninstall'));
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if not CanWriteInstallDirectory(WizardDirValue) then
    Result := FmtMessage(CustomMessage('ChooseWritableDir'), [WizardDirValue]);
end;

function SetEnv(Name, Value: String): Boolean;
  external 'SetEnvironmentVariableW@kernel32.dll stdcall';

procedure RestoreReaderTemp;
begin
  if GetEnv('FOLIOFERRY_SETUP_WORK') = '' then Exit;
  SetEnv('TMP', GetEnv('FOLIOFERRY_PARENT_TMP'));
  SetEnv('TEMP', GetEnv('FOLIOFERRY_PARENT_TEMP'));
end;

procedure RestoreSetupTemp;
var
  Work: String;
begin
  Work := GetEnv('FOLIOFERRY_SETUP_WORK');
  if Work = '' then Exit;
  SetEnv('TMP', Work);
  SetEnv('TEMP', Work);
end;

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
