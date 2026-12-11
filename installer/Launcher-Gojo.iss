#define AppName "Launcher Gojo"
#define AppVersion "0.5.0"
#define AppPublisher "Launcher Gojo"
#define AppExeName "Launcher-Gojo.exe"

[Setup]
AppId={{8F9D0C21-39B1-4B4A-A9F3-6E1C5D8F04A1}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
DefaultDirName={autopf}\Launcher Gojo
DefaultGroupName={#AppName}
OutputDir=..\dist
OutputBaseFilename=Launcher-Gojo-Setup-x64
ArchitecturesInstallIn64BitMode=x64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=admin
UninstallDisplayIcon={app}\{#AppExeName}

[Files]
Source: "..\dist\Launcher-Gojo.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Launcher Gojo"; Filename: "{app}\{#AppExeName}"
Name: "{autodesktop}\Launcher Gojo"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Criar atalho no Ambiente de Trabalho"; GroupDescription: "Atalhos:"

[Run]
Filename: "{app}\{#AppExeName}"; Description: "Abrir Launcher Gojo"; Flags: postinstall nowait skipifsilent
