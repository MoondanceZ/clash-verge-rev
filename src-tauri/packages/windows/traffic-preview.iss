#define Product "Clash Verge Traffic Preview"
#define Payload "..\..\..\dist\ClashVergeTrafficPreview"
#define Client "ClashVergeTraffic.exe"

[Setup]
AppId=ClashVergeTrafficPreview
AppName={#Product}
AppVersion=2.5.10
AppVerName={#Product} 2.5.10
AppPublisher=MoondanceZ
VersionInfoVersion=2.5.10.2
VersionInfoDescription=Clash Verge Traffic Preview for Windows x64
DefaultDirName=D:\Clash Verge\Traffic Preview
DefaultGroupName={#Product}
DisableProgramGroupPage=yes
DisableDirPage=no
DisableWelcomePage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\..\..\dist
OutputBaseFilename=Clash-Verge-Traffic-Preview-2.5.10-Setup-x64
SetupIconFile=..\..\icons\icon.ico
UninstallDisplayIcon={app}\{#Client}
UninstallDisplayName={#Product}
UninstallFilesDir={app}\uninstall
Compression=lzma2/fast
SolidCompression=yes
WizardStyle=modern
CloseApplications=no
RestartApplications=no
UsePreviousAppDir=yes
AllowNoIcons=yes
DirExistsWarning=no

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
WelcomeLabel1=安装 Clash Verge 流量统计测试版
WelcomeLabel2=此版本独立安装，可与原版并存。它通过本机命名管道统计应用和访问地址的上传、下载用量。%n%n保留正在使用的 Clash Verge。若已打开便携测试版，请先从托盘退出 Traffic Preview，再启动安装后的版本。%n%n本机历史记录将继续保留。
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
WizardSelectDir=选择安装位置
SelectDirDesc=选择测试版专用文件夹
SelectDirLabel3=默认在 D 盘现有 Clash Verge 目录内新建独立子文件夹。
SelectDirBrowseLabel=请使用默认位置或选择空文件夹，避免覆盖原版文件。
BrowseDialogTitle=选择文件夹
BrowseDialogLabel=选择目标文件夹，然后单击“确定”。
DiskSpaceMBLabel=至少需要 [mb] MB 可用空间。
DiskSpaceGBLabel=至少需要 [gb] GB 可用空间。
WizardSelectTasks=快捷方式
SelectTasksDesc=选择附加任务
SelectTasksLabel2=请选择需要的快捷方式。
WizardReady=准备安装
ReadyLabel1=即将安装 [name]。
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
FinishedLabel=已安装 [name]。可通过开始菜单或桌面快捷方式启动。
FinishedLabelNoIcons=已安装 [name]。
ClickFinish=单击“完成”退出安装程序。
ConfirmUninstall=确定卸载 %1 吗？本机流量记录和原版 Clash Verge 将保留。
WizardUninstalling=正在卸载
UninstallStatusLabel=正在卸载 %1，请稍候。
UninstalledAll=已卸载 %1。
CannotContinue=无法继续安装，请取消并检查安装位置。
SetupAborted=安装未完成，请解决问题后重试。

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "快捷方式"

[Files]
Source: "{#Payload}\{#Client}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Payload}\verge-mihomo.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Payload}\verge-mihomo-alpha.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Payload}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Payload}\resources\*"; DestDir: "{app}\resources"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{group}\{#Product}"; Filename: "{app}\{#Client}"; WorkingDir: "{app}"
Name: "{userdesktop}\{#Product}"; Filename: "{app}\{#Client}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#Client}"; Description: "启动 Clash Verge 流量统计测试版"; WorkingDir: "{app}"; Flags: nowait postinstall skipifsilent

[Code]
function SafeDestination(const Folder: String): Boolean;
var
  Entry: TFindRec;
  Previous: String;
begin
  Result := False;
  if FileExists(AddBackslash(Folder) + 'clash-verge.exe') or
     FileExists(AddBackslash(Folder) + 'uninstall.exe') then Exit;
  if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\ClashVergeTrafficPreview_is1',
      'InstallLocation', Previous) and
     (CompareText(RemoveBackslashUnlessRoot(Previous), RemoveBackslashUnlessRoot(Folder)) = 0) and
     FileExists(AddBackslash(Folder) + '{#Client}') then begin
    Result := True;
    Exit;
  end;
  if FindFirst(AddBackslash(Folder) + '*', Entry) then begin
    try
      repeat
        if (Entry.Name <> '.') and (Entry.Name <> '..') then Exit;
      until not FindNext(Entry);
    finally
      FindClose(Entry);
    end;
  end;
  Result := True;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if not SafeDestination(ExpandConstant('{app}')) then
    Result := '此目录已有其他文件。请选择空文件夹或使用默认的 Traffic Preview 子目录，原版文件将保留。';
end;