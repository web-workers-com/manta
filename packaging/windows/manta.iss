; Manta's Windows installer (Inno Setup 6). Built by scripts/windows-installer.ps1:
;
;   ISCC /DAppVersion=0.5.0 /DAppVersionNumeric=0.5.0.0 /DSourceDir=<repo> /DOutputDir=<repo>\dist manta.iss
;     -> dist\Manta-<version>-x64-setup.exe
;
; Manta is installed for the current user (%LOCALAPPDATA%\Programs\Manta), so neither
; installing nor updating asks for an administrator. An update is this same installer:
; the app starts it with
;
;   /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS /RELAUNCH=1
;
; and quits; Setup replaces the files and, because of /RELAUNCH=1, starts Manta again
; (see crates/updater/src/windows.rs).

#ifndef AppVersion
  #error Pass /DAppVersion=<version> (scripts/windows-installer.ps1 does)
#endif
#ifndef AppVersionNumeric
  #define AppVersionNumeric AppVersion + ".0"
#endif
#ifndef SourceDir
  #define SourceDir "..\.."
#endif
; Where the built manta.exe lies (the script names another folder for its quick build).
#ifndef BinDir
  #define BinDir SourceDir + "\target\release"
#endif
#ifndef OutputDir
  #define OutputDir SourceDir + "\dist"
#endif

[Setup]
; Never change the AppId: it is how an update finds the installed copy.
AppId={{8E6B0B5C-4D0E-4C6A-9E57-6F1E7C2B3A41}
AppName=Manta
AppVersion={#AppVersion}
AppVerName=Manta {#AppVersion}
AppPublisher=manta-filemanager.com
AppPublisherURL=https://manta-filemanager.com/
AppSupportURL=https://github.com/web-workers-com/manta/issues
AppUpdatesURL=https://manta-filemanager.com/
VersionInfoVersion={#AppVersionNumeric}
VersionInfoDescription=Manta Setup
DefaultDirName={autopf}\Manta
DefaultGroupName=Manta
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir={#OutputDir}
OutputBaseFilename=Manta-{#AppVersion}-x64-setup
SetupIconFile=manta.ico
UninstallDisplayIcon={app}\manta.ico
UninstallDisplayName=Manta
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#BinDir}\manta.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "manta.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "{#SourceDir}\docs\third-party-licenses.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Manta"; Filename: "{app}\manta.exe"; IconFilename: "{app}\manta.ico"
Name: "{autodesktop}\Manta"; Filename: "{app}\manta.exe"; IconFilename: "{app}\manta.ico"; Tasks: desktopicon

[Run]
; After a normal installation: the usual "Launch Manta" box on the last page.
Filename: "{app}\manta.exe"; Description: "{cm:LaunchProgram,Manta}"; Flags: nowait postinstall skipifsilent
; After an update the app started itself (silent, /RELAUNCH=1): start it again.
Filename: "{app}\manta.exe"; Flags: nowait; Check: RelaunchWanted

[Code]
function RelaunchWanted: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:RELAUNCH|0}') = '1');
end;
