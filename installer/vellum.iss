#ifndef MyAppVersion
  #define MyAppVersion "0.2.4"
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
ChangesAssociations=yes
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
; Context menu ("Open in Vellum")
Root: HKCU; Subkey: "Software\Classes\*\shell\Vellum"; ValueType: string; ValueName: ""; ValueData: "Открыть в Vellum"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\*\shell\Vellum"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\vellum.exe"",0"; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\*\shell\Vellum\command"; ValueType: string; ValueName: ""; ValueData: """{app}\vellum.exe"" ""%1"""; Tasks: contextmenu

; ProgID for Windows Default Apps & "Open with"
Root: HKCU; Subkey: "Software\Classes\Vellum.TextFile"; ValueType: string; ValueName: ""; ValueData: "Текстовый документ (Vellum)"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Vellum.TextFile\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\vellum.exe"",0"
Root: HKCU; Subkey: "Software\Classes\Vellum.TextFile\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\vellum.exe"" ""%1"""

; Applications\vellum.exe
Root: HKCU; Subkey: "Software\Classes\Applications\vellum.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Vellum"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\vellum.exe\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\vellum.exe"",0"
Root: HKCU; Subkey: "Software\Classes\Applications\vellum.exe\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\vellum.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Applications\vellum.exe\SupportedTypes"; ValueType: string; ValueName: ".txt"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\vellum.exe\SupportedTypes"; ValueType: string; ValueName: ".log"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\vellum.exe\SupportedTypes"; ValueType: string; ValueName: ".md"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\vellum.exe\SupportedTypes"; ValueType: string; ValueName: ".json"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\vellum.exe\SupportedTypes"; ValueType: string; ValueName: ".toml"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\vellum.exe\SupportedTypes"; ValueType: string; ValueName: ".yaml"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\vellum.exe\SupportedTypes"; ValueType: string; ValueName: ".yml"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\vellum.exe\SupportedTypes"; ValueType: string; ValueName: ".ini"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\vellum.exe\SupportedTypes"; ValueType: string; ValueName: ".cfg"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\vellum.exe\SupportedTypes"; ValueType: string; ValueName: ".xml"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\vellum.exe\SupportedTypes"; ValueType: string; ValueName: ".rs"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\vellum.exe\SupportedTypes"; ValueType: string; ValueName: ".py"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\vellum.exe\SupportedTypes"; ValueType: string; ValueName: ".js"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\vellum.exe\SupportedTypes"; ValueType: string; ValueName: ".ts"; ValueData: ""

; RegisteredApplications & Capabilities (Windows Settings -> Default apps -> Vellum)
Root: HKCU; Subkey: "Software\Vellum\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Vellum"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Vellum\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Быстрый и лёгкий блокнот для Windows"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".txt"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".log"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".md"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".markdown"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".json"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".toml"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".yaml"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".yml"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".ini"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".cfg"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".conf"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".xml"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".csv"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".rs"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".py"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".js"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".ts"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".tsx"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".html"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".css"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".sql"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".sh"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".ps1"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".c"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".cpp"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".h"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\Vellum\Capabilities\FileAssociations"; ValueType: string; ValueName: ".go"; ValueData: "Vellum.TextFile"
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Vellum"; ValueData: "Software\Vellum\Capabilities"; Flags: uninsdeletevalue

; OpenWithProgids for core text types
Root: HKCU; Subkey: "Software\Classes\.txt\OpenWithProgids"; ValueType: string; ValueName: "Vellum.TextFile"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\.log\OpenWithProgids"; ValueType: string; ValueName: "Vellum.TextFile"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\.md\OpenWithProgids"; ValueType: string; ValueName: "Vellum.TextFile"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\.json\OpenWithProgids"; ValueType: string; ValueName: "Vellum.TextFile"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\.toml\OpenWithProgids"; ValueType: string; ValueName: "Vellum.TextFile"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\.ini\OpenWithProgids"; ValueType: string; ValueName: "Vellum.TextFile"; ValueData: ""; Flags: uninsdeletevalue

[Run]
Filename: "{app}\vellum.exe"; Description: "{cm:LaunchProgram,Vellum}"; Flags: nowait postinstall
