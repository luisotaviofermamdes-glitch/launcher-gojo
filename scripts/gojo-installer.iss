; Gojo Launcher Windows installer (Inno Setup 6)
#define AppName "Gojo Launcher"
#define AppVersion "0.2.0"
#define AppPublisher "Gojo"
#define AppExeName "Launcher-Gojo.exe"

[Setup]
AppId={{B4A9D1C2-6F73-4E91-9A2B-7C8D0E5F1A33}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
DefaultDirName={autopf}\Gojo Launcher
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
OutputDir=..
OutputBaseFilename=Gojo-Setup-Windows-x64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesInstallIn64BitMode=x64
PrivilegesRequired=admin
UninstallDisplayIcon={app}\{#AppExeName}
SetupLogging=yes
SetupIconFile=..\dist\gojo.ico

[Languages]
Name: "portuguese"; MessagesFile: "compiler:Languages\Portuguese.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Criar atalho no Ambiente de Trabalho"; GroupDescription: "Atalhos:"; Flags: unchecked

[Files]
Source: "..\dist\Launcher-Gojo.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\gojo.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\vc_redist.x64.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall

[Icons]
Name: "{group}\Gojo Launcher"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\gojo.ico"
Name: "{autodesktop}\Gojo Launcher"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\gojo.ico"; Tasks: desktopicon

[Run]
Filename: "{tmp}\vc_redist.x64.exe"; Parameters: "/install /quiet /norestart"; StatusMsg: "A instalar componentes necessários do Windows..."; Flags: waituntilterminated
Filename: "{app}\{#AppExeName}"; Description: "Abrir Gojo Launcher"; Flags: postinstall nowait skipifsilent

[UninstallDelete]
; As definições do utilizador em %APPDATA%\GojoLauncher são preservadas.
