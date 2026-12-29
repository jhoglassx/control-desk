; Builds target\ControlDesk-Windows.exe: iscc /DVersion=2.0.0 packaging\windows\installer.iss
; Administrator rights are used once, for the firewall rule that lets the phone connect.
[Setup]
AppId={{6A0E4C0B-6E0B-4E0F-9C55-3A6B1C1D5C27}
AppName=Control Desk
AppVersion={#Version}
AppPublisher=Control Desk
DefaultDirName={autopf}\Control Desk
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableWelcomePage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
CloseApplications=no
SetupIconFile=..\..\assets\icon.ico
UninstallDisplayIcon={app}\icon.ico
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
SourceDir=..\..
OutputDir=target
OutputBaseFilename=ControlDesk-Windows

[Languages]
Name: "pt"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Files]
Source: "target\release\control-desk-agent.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "assets\icon.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Control Desk"; Filename: "{app}\control-desk-agent.exe"; IconFilename: "{app}\icon.ico"
Name: "{autodesktop}\Control Desk"; Filename: "{app}\control-desk-agent.exe"; IconFilename: "{app}\icon.ico"

[Run]
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""Control Desk"""; Flags: runhidden
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""Control Desk"" dir=in action=allow program=""{app}\control-desk-agent.exe"" remoteip=localsubnet enable=yes"; Flags: runhidden
; The agent itself runs as the user, never as administrator.
Filename: "{app}\control-desk-agent.exe"; Flags: nowait runasoriginaluser; Check: not WizardSilent
Filename: "{app}\control-desk-agent.exe"; Parameters: "run"; Flags: nowait runasoriginaluser; Check: WizardSilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/f /im control-desk-agent.exe"; Flags: runhidden; RunOnceId: "Stop"
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""Control Desk"""; Flags: runhidden; RunOnceId: "Firewall"

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "ControlDeskAgent"; ValueType: none; Flags: uninsdeletevalue dontcreatekey

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/f /im control-desk-agent.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Sleep(500);
  Result := '';
end;
