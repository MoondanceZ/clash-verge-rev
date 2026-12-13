#define R2SHA "7E4CC3B1057E217C8B21DFEF513A21CBE4CD4DD5AE89D57FA51E2CF00F3174BB"
#define R1SHA "386D1E815AFA3E1E77F1F8C60E6792F18994D377A8A46A93633FCCD8353955AB"
#define Client "clash-verge.exe"
#ifndef TrafficSHA
  #error "Pass the release binary SHA-256 using /DTrafficSHA"
#endif
#ifdef FixtureRoot
  #define InstallDir FixtureRoot + "\Clash Verge"
#else
  #define InstallDir "D:\Clash Verge"
#endif
#define Caption "Clash Verge 2.5.10"
#define SourceDir "..\..\..\target\release"

[Setup]
AppId=ClashVergeTrafficUpgrade
AppName=Clash Verge
AppVersion=2.5.10
AppVerName={#Caption}
VersionInfoVersion=2.5.10.4
VersionInfoDescription={#Caption}
DefaultDirName={#InstallDir}
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=no
UsePreviousAppDir=no
CreateAppDir=no
Uninstallable=no
CreateUninstallRegKey=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
#ifdef FixtureRoot
OutputDir={#FixtureRoot}
#else
OutputDir=..\..\..\dist
#endif
OutputBaseFilename=Clash-Verge-2.5.10-Traffic-R4-Upgrade-x64
SetupIconFile=..\..\icons\icon.ico
Compression=lzma2/fast
SolidCompression=yes
WizardStyle=modern
CloseApplications=no
RestartApplications=no
AllowCancelDuringInstall=no

[Languages]
Name: "zh"; MessagesFile: "compiler:Default.isl"

[LangOptions]
LanguageName=简体中文
LanguageID=$0804
LanguageCodePage=936
DialogFontName=Microsoft YaHei UI
DialogFontSize=9

[Messages]
SetupAppTitle=安装
SetupWindowTitle=安装 %1
SetupLdrStartupMessage=即将安装 %1，是否继续？
UninstallAppTitle=卸载
UninstallAppFullTitle=卸载 %1
WelcomeLabel1=欢迎使用 Clash Verge 安装向导
WelcomeLabel2=本向导将在你的电脑上安装 Clash Verge 2.5.10。%n%n本版本新增流量统计功能。%n%n单击“下一步”继续。
ClickNext=单击“下一步”继续。
ButtonNext=下一步(&N) >
ButtonBack=< 上一步(&B)
ButtonInstall=安装(&I)
ButtonFinish=完成(&F)
ButtonCancel=取消
ButtonOK=确定
ButtonYes=是(&Y)
ButtonNo=否(&N)
ButtonBrowse=浏览(&B)...
ButtonWizardBrowse=浏览(&R)...
ButtonNewFolder=新建文件夹
ErrorTitle=错误
InformationTitle=提示
ConfirmTitle=确认
ExitSetupTitle=退出安装
ExitSetupMessage=安装尚未完成，确定要退出吗？
WizardReady=准备安装
ReadyLabel1=安装程序已准备好安装 Clash Verge。
ReadyLabel2a=单击“安装”开始，或单击“上一步”检查设置。
ReadyLabel2b=单击“安装”开始。
ReadyMemoDir=安装目录
ReadyMemoGroup=开始菜单
ReadyMemoTasks=附加任务
WizardPreparing=准备安装
WizardInstalling=正在安装
InstallingLabel=正在安装 [name]，请稍候。
StatusCreateDirs=正在创建文件夹...
StatusExtractFiles=正在解压文件...
StatusCreateIcons=正在创建快捷方式...
StatusCreateRegistryEntries=正在注册卸载入口...
StatusSavingUninstall=正在保存卸载信息...
StatusRunProgram=正在完成安装...
FinishedHeadingLabel=安装完成
FinishedLabel=Clash Verge 已安装完成。
FinishedLabelNoIcons=Clash Verge 已安装完成。
ClickFinish=单击“完成”退出安装程序。
CannotContinue=无法继续安装，请取消并检查安装位置。
SetupAborted=安装未完成，请解决问题后重试。

[Files]
Source: "{#SourceDir}\{#Client}"; Flags: dontcopy

[Run]
Filename: "{#InstallDir}\{#Client}"; WorkingDir: "{#InstallDir}"; Description: "启动 Clash Verge"; Flags: postinstall nowait skipifsilent runasoriginaluser; BeforeInstall: VerifyLaunch

[Code]
function OpenExisting(Name: String; Access, Share, Security, Creation, Flags, Template: LongWord): Integer;
  external 'CreateFileW@kernel32.dll stdcall';
function CloseFileHandle(Handle: Integer): Boolean;
  external 'CloseHandle@kernel32.dll stdcall';
function AtomicMove(FromPath, ToPath: String; Flags: LongWord): Boolean;
  external 'MoveFileExW@kernel32.dll stdcall';
function Attributes(Name: String): LongWord;
  external 'GetFileAttributesW@kernel32.dll stdcall';

function Matches(const Path, Expected: String): Boolean;
begin
  Result := FileExists(Path) and (CompareText(GetSHA256OfFile(Path), Expected) = 0);
end;

function Available(const Path: String): Boolean;
var
  Handle: Integer;
begin
  Handle := OpenExisting(Path, $40000000, 0, 0, 3, 0, 0);
  Result := Handle <> -1;
  if Result then CloseFileHandle(Handle);
end;

procedure CheckRegular(const Path: String);
begin
  if (Attributes(Path) and $400) <> 0 then
    RaiseException('请检查 Clash Verge 的安装位置。');
end;

{ Qualify a process by session, full image path and creation time. Only that
  instance is a Restart Manager resource, never all users or all file holders. }
type
  TFileTimePair = record
    Low, High: LongWord;
  end;
  TUniqueProcess = record
    PID: LongWord;
    Started: TFileTimePair;
  end;

function CurrentPID: LongWord;
  external 'GetCurrentProcessId@kernel32.dll stdcall';
function SessionForProcess(PID: LongWord; var Session: LongWord): Boolean;
  external 'ProcessIdToSessionId@kernel32.dll stdcall';
function OpenForQuery(Access: LongWord; Inherit: Integer; PID: LongWord): Integer;
  external 'OpenProcess@kernel32.dll stdcall';
function ImagePath(Handle: Integer; Flags: LongWord; Path: String; var Size: LongWord): Boolean;
  external 'QueryFullProcessImageNameW@kernel32.dll stdcall';
function ProcessTimes(Handle: Integer; var Created, Exited, Kernel, User: TFileTimePair): Boolean;
  external 'GetProcessTimes@kernel32.dll stdcall';
function RmStartSession(var Session: LongWord; Flags: LongWord; Key: String): LongWord;
  external 'RmStartSession@rstrtmgr.dll stdcall';
function RmRegisterResources(Session, FileCount, Files, AppCount: LongWord; var App: TUniqueProcess;
  ServiceCount, Services: LongWord): LongWord;
  external 'RmRegisterResources@rstrtmgr.dll stdcall';
function RmShutdown(Session, Flags, Callback: LongWord): LongWord;
  external 'RmShutdown@rstrtmgr.dll stdcall';
function RmEndSession(Session: LongWord): LongWord;
  external 'RmEndSession@rstrtmgr.dll stdcall';

function IdentifyClient(PID: LongWord; const Client: String; var App: TUniqueProcess): Boolean;
var
  Handle: Integer;
  Path: String;
  Size, Mine, Other: LongWord;
  Exited, Kernel, User: TFileTimePair;
begin
  Result := False;
  if not SessionForProcess(CurrentPID, Mine) or not SessionForProcess(PID, Other) or
     (Mine <> Other) then Exit;
  Handle := OpenForQuery($1000, 0, PID);
  if Handle = 0 then Exit;
  try
    Size := 32768;
    SetLength(Path, Size);
    if not ImagePath(Handle, 0, Path, Size) then Exit;
    SetLength(Path, Size);
    if CompareText(Path, Client) <> 0 then Exit;
    App.PID := PID;
    Result := ProcessTimes(Handle, App.Started, Exited, Kernel, User);
  finally
    CloseFileHandle(Handle);
  end;
end;

function FindClient(const Client: String; var App: TUniqueProcess): Boolean;
var
  Locator, WMI, Processes, Item: Variant;
  I: Integer;
begin
  Result := False;
  Locator := CreateOleObject('WbemScripting.SWbemLocator');
  WMI := Locator.ConnectServer('.', 'root\CIMV2');
  Processes := WMI.ExecQuery('SELECT ProcessId FROM Win32_Process WHERE Name=''{#Client}''');
  for I := 0 to Processes.Count - 1 do begin
    Item := Processes.ItemIndex(I);
    if IdentifyClient(Item.ProcessId, Client, App) then begin
      Result := True;
      Exit;
    end;
  end;
end;

function ConfirmClose: Boolean;
begin
  Result := SuppressibleMsgBox('Clash Verge 正在运行。是否关闭并继续安装？' + #13#10 +
    '关闭可能需要约 30 秒，期间代理连接可能会中断。程序无响应时将强制关闭。', mbConfirmation, MB_OKCANCEL, IDCANCEL) = IDOK;
end;

function CloseClient(const Client: String): String;
var
  App: TUniqueProcess;
  Session, Code: LongWord;
  Key: String;
  I: Integer;
begin
  Result := '';
  if Available(Client) then Exit;
  Result := '无法更新 Clash Verge。请检查文件占用和安装目录的写入权限。';
  if not FindClient(Client, App) then Exit;
  Log('Matched running client PID ' + IntToStr(App.PID));
  if not ConfirmClose then begin
    Result := '已取消关闭，安装未继续。';
    Exit;
  end;
  Result := '无法自动关闭 Clash Verge，请从系统托盘退出后重试。';
  WizardForm.PreparingLabel.Caption := '正在关闭 Clash Verge，请稍候…';
  WizardForm.PreparingLabel.Update;
  SetLength(Key, 33);
  Code := RmStartSession(Session, 0, Key);
  if Code <> 0 then begin
    Log('RmStartSession: ' + IntToStr(Code));
    Exit;
  end;
  try
    Code := RmRegisterResources(Session, 0, 0, 1, App, 0, 0);
    if Code = 0 then Code := RmShutdown(Session, 1, 0);
    Log('Restart Manager shutdown result: ' + IntToStr(Code));
  finally
    RmEndSession(Session);
  end;
  for I := 0 to 50 do begin
    if Available(Client) then begin
      Result := '';
      Exit;
    end;
    Sleep(100);
  end;
end;

procedure VerifyLaunch;
begin
  if not Matches('{#InstallDir}\{#Client}', '{#TrafficSHA}') then
    RaiseException('程序文件已变化，无法启动 Clash Verge。');
end;

var
  VerifiedSHA: String;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Folder, Client: String;
begin
  Folder := '{#InstallDir}';
  Client := Folder + '\{#Client}';
  VerifiedSHA := '';
  Result := '没有找到匹配的 Clash Verge 2.5.10 安装目录。';
  if not FileExists(Client) or not FileExists(Folder + '\verge-mihomo.exe') or
     not FileExists(Folder + '\uninstall.exe') or not DirExists(Folder + '\resources') then Exit;
  try
    CheckRegular(Folder);
    CheckRegular(Client);
    Result := '当前安装的版本不支持此次升级。';
    VerifiedSHA := GetSHA256OfFile(Client);
    if (CompareText(VerifiedSHA, '{#R1SHA}') <> 0) and
       (CompareText(VerifiedSHA, '{#R2SHA}') <> 0) and
       (CompareText(VerifiedSHA, '{#TrafficSHA}') <> 0) then Exit;
    if not FileExists(ExpandConstant('{tmp}\{#Client}')) then
      ExtractTemporaryFile('{#Client}');
    Result := '安装文件校验失败。';
    if not Matches(ExpandConstant('{tmp}\{#Client}'), '{#TrafficSHA}') then Exit;
    Result := CloseClient(Client);
  except
    Result := GetExceptionMessage;
  end;
  if Result <> '' then Log(Result);
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Client, Temp, Staged: String;
begin
  if CurStep <> ssPostInstall then Exit;
  Client := '{#InstallDir}\{#Client}';
  Temp := ExpandConstant('{tmp}\{#Client}');
  if not Matches(Temp, '{#TrafficSHA}') then RaiseException('安装文件校验失败。');
  Staged := Client + '.new-' + GetDateTimeString('yyyymmdd-hhnnss-zzz', '-', '-');
  if not CopyFile(Temp, Staged, True) then RaiseException('无法写入安装目录。');
  try
    if not Matches(Staged, '{#TrafficSHA}') or not Matches(Client, VerifiedSHA) or
       not Available(Client) then RaiseException('文件已变化或主程序正在运行，请退出后重试。');
    { Both paths are on the same volume. Replace in one operation without deleting the old client first. }
    if not AtomicMove(Staged, Client, 9) then RaiseException('无法替换主程序，请检查权限和占用。');
  finally
    if FileExists(Staged) then DeleteFile(Staged);
  end;
  Log('Replaced verified executable.');
end;
