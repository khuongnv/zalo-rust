; Inno Setup 6 installer script for Zalo Rust (Windows x64 user-level install — zero UAC required)
; Installed into %LOCALAPPDATA%\Programs\Zalo Rust so the built-in Rust auto-updater can swap binaries
; seamlessly without Administrator elevation prompts.

#ifndef MyAppVersion
  #define MyAppVersion "1.0.0"
#endif

[Setup]
AppId={{8E94C33A-6D82-4B79-9F45-3B19D4E8A710}
AppName=Zalo Rust
AppVersion={#MyAppVersion}
AppVerName=Zalo Rust {#MyAppVersion}
AppPublisher=Zalo Rust Contributors
AppPublisherURL=https://github.com/todo-laterx/zalux-r
AppSupportURL=https://github.com/todo-laterx/zalux-r/issues
AppUpdatesURL=https://github.com/todo-laterx/zalux-r/releases
DefaultDirName={autopf}\Zalo Rust
DefaultGroupName=Zalo Rust
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\dist
OutputBaseFilename=ZaloRust-Setup-x64
SetupIconFile=..\..\assets\zalo-rust.ico
UninstallDisplayIcon={app}\zalo-rust.exe
UninstallDisplayName=Zalo Rust
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\..\target\release\zalo-rust.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\assets\zalo-rust.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\assets\zalo-rust.png"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\zalo-rust-windows-x64\bin\ffmpeg.exe"; DestDir: "{app}\bin"; Flags: ignoreversion
Source: "..\..\dist\zalo-rust-windows-x64\bin\ffprobe.exe"; DestDir: "{app}\bin"; Flags: ignoreversion
Source: "..\..\dist\zalo-rust-windows-x64\bin\FFMPEG-LICENSE.txt"; DestDir: "{app}\bin"; Flags: ignoreversion skipifsourcedoesntexist

[Icons]
Name: "{autoprograms}\Zalo Rust"; Filename: "{app}\zalo-rust.exe"; IconFilename: "{app}\zalo-rust.ico"; AppUserModelID: "me.zalorust.desktop"
Name: "{autodesktop}\Zalo Rust"; Filename: "{app}\zalo-rust.exe"; IconFilename: "{app}\zalo-rust.ico"; AppUserModelID: "me.zalorust.desktop"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\me.zalorust.desktop"; ValueType: string; ValueName: "DisplayName"; ValueData: "Zalo Rust"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\me.zalorust.desktop"; ValueType: string; ValueName: "IconUri"; ValueData: "{app}\zalo-rust.png"; Flags: uninsdeletekey

[Run]
Filename: "{app}\zalo-rust.exe"; Description: "{cm:LaunchProgram,Zalo Rust}"; Flags: nowait postinstall skipifsilent runasoriginaluser
