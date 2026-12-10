; Moodle Desktop (Unofficial) — Inno Setup 6 Installer Script
; Supports:
;   - Install for All Users (Program Files) OR Current User (%LOCALAPPDATA%\Programs)
;   - Custom install directory selection
;   - Proper Moodle icon on installer, shortcuts, and Windows Installed Apps
;   - Start Menu AppUserModelID for native Windows 10/11 Toast Notifications
;   - Optional Desktop shortcut & "Start with Windows (minimized to tray)"

#ifndef AppVersion
  #define AppVersion "1.0.0"
#endif

#ifndef BinaryPath
  #define BinaryPath "..\..\target\x86_64-pc-windows-msvc\release\moodle-desktop.exe"
#endif

#define AppName "Moodle Desktop"
#define AppExeName "moodle-desktop.exe"
#define AppPublisher "Moodle Desktop Contributors (Unofficial)"
#define AppURL "https://github.com/vajzii/moodle-desktop"
#define AppIdGUID "{{A4C7F892-3E4B-4E1A-9D52-7F8B2C109E4A}"

[Setup]
AppId={#AppIdGUID}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}/issues
AppUpdatesURL={#AppURL}/releases
AppComments=Unofficial pure-Rust desktop client for Moodle (not affiliated with Moodle HQ)
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableDirPage=no
DisableProgramGroupPage=auto
AllowNoIcons=yes
LicenseFile=..\..\LICENSE
OutputDir=..\..\dist
OutputBaseFilename=moodle-desktop-windows-x64-setup
SetupIconFile=..\..\assets\moodle-icon.ico
UninstallDisplayIcon={app}\moodle-icon.ico
UninstallDisplayName={#AppName}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Let the user pick "Install for all users" vs "Install for me only"
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
CloseApplications=force
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "autostart"; Description: "Start {#AppName} automatically when Windows signs in (minimized to tray)"; GroupDescription: "Background notifications:"

[Files]
Source: "{#BinaryPath}"; DestDir: "{app}"; DestName: "{#AppExeName}"; Flags: ignoreversion
Source: "..\..\assets\moodle-icon.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\moodle-icon.ico"; AppUserModelID: "MoodleDesktop.App"
Name: "{group}\Uninstall {#AppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\moodle-icon.ico"; AppUserModelID: "MoodleDesktop.App"; Tasks: desktopicon

[Registry]
; HKA targets HKLM when installed for All Users, and HKCU when installed for Current User.
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "MoodleDesktop"; ValueData: """{app}\{#AppExeName}"" --minimized"; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(AppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
