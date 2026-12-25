Unicode true
!include "MUI2.nsh"

!ifndef VERSION
  !error "Pass /DVERSION=x.y.z to makensis"
!endif
!ifndef OUTFILE
  !define OUTFILE "..\target\release\YATS_${VERSION}_light_x64-setup.exe"
!endif
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\YATS Light"
!define OLD_UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\YATS Lite"
!define MUI_ICON "..\icons\icon.ico"
!define MUI_UNICON "..\icons\icon.ico"

Name "YATS Light"
OutFile "${OUTFILE}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\YATS Light"

!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Japanese"

Section "Install"
  SetShellVarContext current

  ; Remove the 1.4.5 registration even if the running executable is locked.
  System::Call 'advapi32::RegOpenKeyExW(p 0x80000001, w "${OLD_UNINSTALL_KEY}", i 0, i 0x20019, *p .r0) i.r1'
  StrCmp $1 0 0 migration_done
    System::Call 'advapi32::RegCloseKey(p r0)'
    Delete "$SMPROGRAMS\YATS Lite.lnk"
    Delete "$LOCALAPPDATA\Programs\YATS Lite\yats-lite.exe"
    Delete "$LOCALAPPDATA\Programs\YATS Lite\Uninstall.exe"
    RMDir "$LOCALAPPDATA\Programs\YATS Lite"
    DeleteRegKey HKCU "${OLD_UNINSTALL_KEY}"
    ClearErrors
  migration_done:

  SetOutPath "$INSTDIR"
  File "..\target\release\yats-lite.exe"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\YATS Light.lnk" "$INSTDIR\yats-lite.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "YATS Light"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "QLO (qlonix)"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\yats-lite.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$SMPROGRAMS\YATS Light.lnk"
  Delete "$INSTDIR\yats-lite.exe"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
