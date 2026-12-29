!include "MUI2.nsh"

!ifndef APP_VERSION
  !define APP_VERSION "1.0.0"
!endif

Name "AIzbik ${APP_VERSION}"
OutFile "AIzbik-Setup-${APP_VERSION}-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\AIzbik"
InstallDirRegKey HKCU "Software\AIzbik" "InstallDir"
RequestExecutionLevel user
Unicode True
SetCompressor /SOLID lzma

!define MUI_ABORTWARNING
!define MUI_ICON "..\..\assets\icon.ico"
!define MUI_UNICON "..\..\assets\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\aizbik.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Запустить AIzbik"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "English"

Section "AIzbik" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"

  ; Close running instance silently if updating
  nsExec::ExecToStack 'taskkill /F /IM aizbik.exe'
  Pop $0
  Pop $1

  File "..\..\target\release\aizbik.exe"
  File "..\..\assets\icon.ico"

  ; Shortcuts
  CreateDirectory "$SMPROGRAMS\AIzbik"
  CreateShortCut "$SMPROGRAMS\AIzbik\AIzbik.lnk" "$INSTDIR\aizbik.exe" "" "$INSTDIR\icon.ico"
  CreateShortCut "$SMPROGRAMS\AIzbik\Удалить AIzbik.lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\icon.ico"
  CreateShortCut "$DESKTOP\AIzbik.lnk" "$INSTDIR\aizbik.exe" "" "$INSTDIR\icon.ico"

  ; Uninstaller & Add/Remove Programs registry entries (per-user, no admin needed)
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\AIzbik" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AIzbik" "DisplayName" "AIzbik"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AIzbik" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AIzbik" "Publisher" "Korsany"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AIzbik" "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AIzbik" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AIzbik" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AIzbik" "NoRepair" 1

  ; In silent mode (/S, used by auto-updater), relaunch automatically
  IfSilent 0 +2
    Exec '"$INSTDIR\aizbik.exe"'
SectionEnd

Section "Uninstall"
  nsExec::ExecToStack 'taskkill /F /IM aizbik.exe'
  Pop $0
  Pop $1

  Delete "$INSTDIR\aizbik.exe"
  Delete "$INSTDIR\aizbik.exe.old"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\AIzbik\AIzbik.lnk"
  Delete "$SMPROGRAMS\AIzbik\Удалить AIzbik.lnk"
  RMDir "$SMPROGRAMS\AIzbik"
  Delete "$DESKTOP\AIzbik.lnk"

  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AIzbik"
  DeleteRegKey HKCU "Software\AIzbik"
SectionEnd
