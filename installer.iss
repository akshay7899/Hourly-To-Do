#define MyAppName "Hourly To-Do"
#define MyAppVersion "0.1.0"
#define MyAppPublisher "AK Extensions"
[Setup]
AppId={{A8A4E7BD-73CF-4B8C-98D0-5B9F1BCE3B20}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\Hourly To-Do
DefaultGroupName=Hourly To-Do
OutputDir=output
OutputBaseFilename=HourlyTodo-Setup
Compression=lzma
SolidCompression=yes
WizardStyle=modern
ArchitecturesInstallIn64BitMode=x64
[Files]
Source: "target\x86_64-pc-windows-msvc\release\hourly-todo.exe"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{group}\Hourly To-Do"; Filename: "{app}\hourly-todo.exe"
Name: "{autodesktop}\Hourly To-Do"; Filename: "{app}\hourly-todo.exe"; Tasks: desktopicon
[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional icons:"
[Run]
Filename: "{app}\hourly-todo.exe"; Description: "Launch Hourly To-Do"; Flags: nowait postinstall skipifsilent
