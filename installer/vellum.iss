#ifndef MyAppVersion
  #define MyAppVersion "0.2.1"
#endif

[Setup]
AppId={{7E4A9D2C-4F6B-4C81-9E12-8B3F5A1C2D90}
AppName=Vellum
AppVersion={#MyAppVersion}
AppVerName=Vellum {#MyAppVersion}
AppPublisher=Vellum
AppPublisherURL=https://github.com/sirdmitrii/vellum
AppSupportURL=https://github.com/sirdmitrii/vellum/issues
AppUpdatesURL=https://github.com/sirdmitrii/vellum/releases
DefaultDirName={autopf}\Vellum
DefaultGroupName=Vellum
AllowNoIcons=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\assets\vellum.ico
UninstallDisplayIcon={app}\vellum.exe
OutputDir=..\target\installer
OutputBaseFilename=Vellum-Setup-x64
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "contextmenu"; Description: "Добавить «Открыть в Vellum» в контекстное меню файлов"; GroupDescription: "Интеграция с Windows"

[Files]
Source: "..\target\release\vellum.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Vellum"; Filename: "{app}\vellum.exe"
Name: "{autodesktop}\Vellum"; Filename: "{app}\vellum.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Classes\*\shell\Vellum"; ValueType: string; ValueName: ""; ValueData: "Открыть в Vellum"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\*\shell\Vellum"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\vellum.exe"",0"; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\*\shell\Vellum\command"; ValueType: string; ValueName: ""; ValueData: """{app}\vellum.exe"" ""%1"""; Tasks: contextmenu

[Run]
Filename: "{app}\vellum.exe"; Description: "{cm:LaunchProgram,Vellum}"; Flags: nowait postinstall
