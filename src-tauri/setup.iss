; CodeVault Windows Installer
; Inno Setup script for CodeVault 0.1.0
; Run: ISCC setup.iss (requires Inno Setup 6 installed)

[Setup]
AppName=CodeVault
AppVersion=0.1.0
AppPublisher=Satria Divo Praditya
AppPublisherURL=https://github.com/satria-div
AppSupportURL=https://github.com/satria-div/codevault/issues
AppUpdatesURL=https://github.com/satria-div/codevault/releases
DefaultDirName={autopf}\CodeVault
DefaultGroupName=CodeVault
DisableProgramGroupPage=yes
LicenseFile=
InfoBeforeFile=
OutputDir=..\dist-installer
OutputBaseFilename=CodeVault-0.1.0-Setup
SetupIconFile=icons\icon.ico
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\codevault.exe
UninstallDisplayName=CodeVault
VersionInfoVersion=0.1.0.0
VersionInfoCompany=Satria Divo Praditya
VersionInfoDescription=CodeVault Installer
VersionInfoProductName=CodeVault
VersionInfoProductVersion=0.1.0

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Files]
Source: "C:\Users\ACER\AppData\Local\Temp\cargo-codevault-target\release\codevault.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "icons\icon.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\CodeVault"; Filename: "{app}\codevault.exe"; IconFilename: "{app}\icon.ico"
Name: "{group}\Uninstall CodeVault"; Filename: "{uninstallexe}"
Name: "{autodesktop}\CodeVault"; Filename: "{app}\codevault.exe"; Tasks: desktopicon; IconFilename: "{app}\icon.ico"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Run]
Filename: "{app}\codevault.exe"; Description: "{cm:LaunchProgram,CodeVault}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}\data"
Type: filesandordirs; Name: "{app}\logs"
