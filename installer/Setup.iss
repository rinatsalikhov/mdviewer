; MD Viewer — установщик (Inno Setup).
; Собирается на GitHub Actions (jonthysell/build-installer → ISCC).
; AppVersion должна совпадать с тэгом v*, по которому публикуется сборка.
;
; Установка per-user в %LOCALAPPDATA%\Programs\MD Viewer — без прав администратора.
; Папка остаётся записываемой, поэтому mdviewer.toml (состояние программы) пишется рядом с exe.

#define AppName "MD Viewer"
#define AppVersion "0.1.2"
#define AppExeName "mdviewer.exe"

; installer/ находится в корне репозитория — пути строим от неё
#define AppRoot SourcePath + "\..\"

[Setup]
AppId={{7F82B0D4-8C3E-4A5B-9E2F-B1C6D0A4E917}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=Rinat Salikhov
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir={#SourcePath}..\installer-out
OutputBaseFilename=MD-Viewer-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\{#AppExeName}

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#AppRoot}target\release\mdviewer.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExeName}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent
