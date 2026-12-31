[Setup]
AppId=AgentMux.Desktop
AppName=Agent Mux
AppVersion={#AppVersion}
VersionInfoVersion={#AppVersion}.0
AppPublisher=Agent Mux
DefaultDirName={localappdata}\Programs\Agent Mux
DisableDirPage=no
UsePreviousAppDir=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
DisableProgramGroupPage=yes
DisableWelcomePage=no
WizardStyle=modern
ChangesAssociations=yes
UninstallDisplayIcon={app}\agent-mux.exe
SetupIconFile=..\assets\icon.ico
OutputDir=..\dist
OutputBaseFilename=Agent-Mux-{#AppVersion}-windows-x64-setup
Compression=lzma2/max
SolidCompression=yes

[Languages]
Name: "zhcn"; MessagesFile: "{#Tools}\ChineseSimplified.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
zhcn.OpenHere=用 Agent Mux 打开
en.OpenHere=Open with Agent Mux
zhcn.WebViewError=安装 Microsoft Edge WebView2 运行时失败。请检查网络或手动安装 WebView2 后重试。
en.WebViewError=Could not install Microsoft Edge WebView2 Runtime. Check your connection or install WebView2 manually and try again.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Tools}\MicrosoftEdgeWebview2Setup.exe"; Flags: dontcopy
Source: "..\target\release\agent-mux.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Agent Mux"; Filename: "{app}\agent-mux.exe"; Parameters: "--launcher"; WorkingDir: "{userdocs}"
Name: "{userdesktop}\Agent Mux"; Filename: "{app}\agent-mux.exe"; Parameters: "--launcher"; WorkingDir: "{userdocs}"; Tasks: desktopicon

[Registry]
; Ending each path in \. keeps a drive root's backslash from escaping the closing quote.
Root: HKCU; Subkey: "Software\Classes\Directory\shell\AgentMux"; ValueType: string; ValueName: ""; ValueData: "{cm:OpenHere}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\shell\AgentMux"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\agent-mux.exe"",0"
Root: HKCU; Subkey: "Software\Classes\Directory\shell\AgentMux\command"; ValueType: string; ValueName: ""; ValueData: """{app}\agent-mux.exe"" --project ""%1\."""
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\AgentMux"; ValueType: string; ValueName: ""; ValueData: "{cm:OpenHere}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\AgentMux"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\agent-mux.exe"",0"
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\AgentMux\command"; ValueType: string; ValueName: ""; ValueData: """{app}\agent-mux.exe"" --project ""%V\."""

[Run]
Filename: "{app}\agent-mux.exe"; Parameters: "--launcher"; WorkingDir: "{userdocs}"; Description: "{cm:LaunchProgram,Agent Mux}"; Flags: nowait postinstall skipifsilent

[Code]
function WebViewInstalled(Root: Integer): Boolean;
var
  Version: String;
begin
  Result := RegQueryStringValue(Root, 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', Version)
    and (Version <> '') and (Version <> '0.0.0.0');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
begin
  Result := '';
  if WebViewInstalled(HKLM32) or WebViewInstalled(HKCU) then Exit;
  ExtractTemporaryFile('MicrosoftEdgeWebview2Setup.exe');
  if not Exec(ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe'), '/silent /install', '', SW_HIDE, ewWaitUntilTerminated, ResultCode)
    or not (WebViewInstalled(HKLM32) or WebViewInstalled(HKCU)) then
    Result := CustomMessage('WebViewError');
end;
