Unicode true
ManifestDPIAware true

!ifndef APP_VERSION
  !define APP_VERSION "0.1.0"
!endif
!define APP_NAME "Rustgex"
!define APP_PUBLISHER "Rustgex contributors"
!define APP_URL "https://github.com/qux-bbb/rustgex"
!define APP_ROOT "${__FILEDIR__}\.."
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Rustgex"

Name "${APP_NAME}"
Caption "${APP_NAME} ${APP_VERSION} Setup"
OutFile "${APP_ROOT}\dist\Rustgex-v${APP_VERSION}-windows-x64-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Rustgex"
InstallDirRegKey HKCU "Software\Rustgex" "InstallDir"
RequestExecutionLevel user
ShowInstDetails show
ShowUninstDetails show
BrandingText "${APP_NAME} ${APP_VERSION}"
SetCompressor /SOLID lzma

VIProductVersion "${APP_VERSION}.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "ProductVersion" "${APP_VERSION}"
VIAddVersionKey "FileDescription" "${APP_NAME} Setup"
VIAddVersionKey "FileVersion" "${APP_VERSION}.0"
VIAddVersionKey "CompanyName" "${APP_PUBLISHER}"
VIAddVersionKey "LegalCopyright" "Copyright (C) 2026 rustgex contributors"
VIAddVersionKey "OriginalFilename" "Rustgex-v${APP_VERSION}-windows-x64-setup.exe"

!include "MUI2.nsh"

!define MUI_ICON "${APP_ROOT}\assets\icon.ico"
!define MUI_UNICON "${APP_ROOT}\assets\icon.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\rustgex.exe"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${APP_ROOT}\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"

Section "Rustgex" SEC_MAIN
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "${APP_ROOT}\target\release\rustgex.exe"
  File "${APP_ROOT}\LICENSE"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\Rustgex"
  CreateShortcut "$SMPROGRAMS\Rustgex\Rustgex.lnk" "$INSTDIR\rustgex.exe" "" "$INSTDIR\rustgex.exe" 0
  CreateShortcut "$DESKTOP\Rustgex.lnk" "$INSTDIR\rustgex.exe" "" "$INSTDIR\rustgex.exe" 0
  WriteRegStr HKCU "Software\Rustgex" "InstallDir" "$INSTDIR"

  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\rustgex.exe,0"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "URLInfoAbout" "${APP_URL}"
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1

  ; Associate .rustgex documents with Rustgex.
  WriteRegStr HKCU "Software\Classes\.rustgex" "" "Rustgex.Document"
  WriteRegStr HKCU "Software\Classes\Rustgex.Document" "" "Rustgex regex document"
  WriteRegStr HKCU "Software\Classes\Rustgex.Document" "FriendlyTypeName" "Rustgex regex document"
  WriteRegStr HKCU "Software\Classes\Rustgex.Document\DefaultIcon" "" "$INSTDIR\rustgex.exe,0"
  WriteRegStr HKCU "Software\Classes\Rustgex.Document\shell\open\command" "" '"$INSTDIR\rustgex.exe" --open "%1"'

  ; Register the rustgex:// share-link protocol.
  WriteRegStr HKCU "Software\Classes\rustgex" "" "URL:Rustgex share link"
  WriteRegStr HKCU "Software\Classes\rustgex" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\rustgex\DefaultIcon" "" "$INSTDIR\rustgex.exe,0"
  WriteRegStr HKCU "Software\Classes\rustgex\shell\open\command" "" '"$INSTDIR\rustgex.exe" --open "%1"'

  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\Rustgex\Rustgex.lnk"
  RMDir "$SMPROGRAMS\Rustgex"
  Delete "$DESKTOP\Rustgex.lnk"
  Delete "$INSTDIR\rustgex.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "Software\Rustgex"
  DeleteRegKey HKCU "Software\Classes\.rustgex"
  DeleteRegKey HKCU "Software\Classes\Rustgex.Document"
  DeleteRegKey HKCU "Software\Classes\rustgex"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
