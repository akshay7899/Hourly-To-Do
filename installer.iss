#define MyAppName "Hourly To-Do"
#define MyAppVersion "0.2.1"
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
SetupIconFile=assets\app_icon.ico
UninstallDisplayIcon={app}\hourly-todo.exe
Compression=lzma
SolidCompression=yes
WizardStyle=modern
ArchitecturesInstallIn64BitMode=x64
PrivilegesRequired=admin

[Files]
Source: "target\x86_64-pc-windows-msvc\release\hourly-todo.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "assets\app_icon.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Hourly To-Do"; Filename: "{app}\hourly-todo.exe"
Name: "{autodesktop}\Hourly To-Do"; Filename: "{app}\hourly-todo.exe"; IconFilename: "{app}\app_icon.ico"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional icons:"; Flags: unchecked

[Run]
Filename: "{app}\hourly-todo.exe"; Description: "Launch Hourly To-Do"; Flags: nowait postinstall skipifsilent
