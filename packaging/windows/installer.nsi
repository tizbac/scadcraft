; SCADCraft Windows installer (NSIS, per-user install)
Unicode true
!include "MUI2.nsh"

!ifndef VERSION
!define VERSION "0.0.0"
!endif
!ifndef SRCDIR
!define SRCDIR "."
!endif
!ifndef OUTFILE
!define OUTFILE "scadcraft-setup.exe"
!endif
!ifdef ICON
!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!endif

Name "SCADCraft ${VERSION}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\SCADCraft"
InstallDirRegKey HKCU "Software\SCADCraft" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUninstDetails show

!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Italian"
!insertmacro MUI_LANGUAGE "English"

Section "SCADCraft" SEC_APP
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File "${SRCDIR}\scadcraft-desktop.exe"
  File "${SRCDIR}\scadcraft.exe"
  File "${SRCDIR}\README.md"
  File "${SRCDIR}\LICENSE-MIT"
  File "${SRCDIR}\LICENSE-APACHE"
  File "${SRCDIR}\NOTICE.md"
  SetOutPath "$INSTDIR\examples"
  File /r "${SRCDIR}\examples\*.scad"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "Software\SCADCraft" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\SCADCraft" "DisplayName" "SCADCraft ${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\SCADCraft" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\SCADCraft" "Publisher" "Tiziano Bacocco"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\SCADCraft" "DisplayIcon" "$INSTDIR\scadcraft-desktop.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\SCADCraft" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\SCADCraft" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\SCADCraft" "NoRepair" 1

  CreateDirectory "$SMPROGRAMS\SCADCraft"
  CreateShortcut "$SMPROGRAMS\SCADCraft\SCADCraft.lnk" "$INSTDIR\scadcraft-desktop.exe"
  CreateShortcut "$SMPROGRAMS\SCADCraft\Disinstalla SCADCraft.lnk" "$INSTDIR\uninstall.exe"
  CreateShortcut "$DESKTOP\SCADCraft.lnk" "$INSTDIR\scadcraft-desktop.exe"

  WriteRegStr HKCU "Software\Classes\.scad" "" "SCADCraft.Project"
  WriteRegStr HKCU "Software\Classes\SCADCraft.Project" "" "Modello OpenSCAD"
  WriteRegStr HKCU "Software\Classes\SCADCraft.Project\DefaultIcon" "" "$INSTDIR\scadcraft-desktop.exe,0"
  WriteRegStr HKCU "Software\Classes\SCADCraft.Project\shell\open\command" "" '"$INSTDIR\scadcraft-desktop.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\Applications\scadcraft-desktop.exe\SupportedTypes" ".scad" ""
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$DESKTOP\SCADCraft.lnk"
  Delete "$SMPROGRAMS\SCADCraft\SCADCraft.lnk"
  Delete "$SMPROGRAMS\SCADCraft\Disinstalla SCADCraft.lnk"
  RMDir "$SMPROGRAMS\SCADCraft"
  RMDir /r "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\SCADCraft"
  DeleteRegKey HKCU "Software\SCADCraft"
  DeleteRegKey HKCU "Software\Classes\SCADCraft.Project"
  DeleteRegKey HKCU "Software\Classes\Applications\scadcraft-desktop.exe"
  ReadRegStr $0 HKCU "Software\Classes\.scad" ""
  StrCmp $0 "SCADCraft.Project" 0 +2
    DeleteRegKey HKCU "Software\Classes\.scad"
SectionEnd
