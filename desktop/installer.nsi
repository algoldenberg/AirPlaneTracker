; Установщик для Windows: в профиль пользователя, без прав администратора.
; makensis -DVERSION=1.0.0 -DEXE=путь\FlorentinPlanes.exe -DOUT=путь\FlorentinPlanes-Setup.exe installer.nsi
; Тихое обновление: FlorentinPlanes-Setup.exe /S
Unicode true
!include MUI2.nsh
!include WinMessages.nsh
!include FileFunc.nsh

!define NAME "Florentin Planes"
!define UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"

Name "${NAME}"
OutFile "${OUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
SetCompressor /SOLID lzma
BrandingText "${NAME} ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey ProductName "${NAME}"
VIAddVersionKey FileDescription "${NAME} Setup"
VIAddVersionKey CompanyName "Alex Goldenberg"
VIAddVersionKey LegalCopyright "(c) 2026 Alex Goldenberg, MIT License"
VIAddVersionKey FileVersion "${VERSION}"

!define MUI_ICON "assets/app.ico"
!define MUI_UNICON "assets/app.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "assets/setup.bmp"
!define MUI_FINISHPAGE_TITLE "${NAME} is installed"
!define MUI_FINISHPAGE_TEXT "The board slides out from the edge of your screen when a plane flies over.$\r$\n$\r$\nLook for the icon near the clock: it has the size, style and startup settings."
!define MUI_FINISHPAGE_RUN "$INSTDIR\FlorentinPlanes.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Start ${NAME}"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; Просим работающую программу закрыться и ждём, пока освободит файл
!macro CloseApp un
Function ${un}CloseApp
  StrCpy $1 0
  loop:
    FindWindow $0 "FlorentinPlanes"
    IntCmp $0 0 done
    SendMessage $0 ${WM_CLOSE} 0 0 /TIMEOUT=2000
    Sleep 300
    IntOp $1 $1 + 1
    IntCmp $1 20 done loop done
  done:
  Sleep 300
FunctionEnd
!macroend
!insertmacro CloseApp ""
!insertmacro CloseApp "un."

Var WasRunning

Section
  FindWindow $WasRunning "FlorentinPlanes"
  Call CloseApp
  SetOutPath "$INSTDIR"
  File "/oname=FlorentinPlanes.exe" "${EXE}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\FlorentinPlanes.exe"
  WriteRegStr HKCU "${UNINST}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINST}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST}" "DisplayIcon" "$INSTDIR\FlorentinPlanes.exe"
  WriteRegStr HKCU "${UNINST}" "Publisher" "Alex Goldenberg"
  WriteRegStr HKCU "${UNINST}" "URLInfoAbout" "https://roshpinaoverhead.online"
  WriteRegStr HKCU "${UNINST}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINST}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINST}" "EstimatedSize" $0
  ; При тихом обновлении поднимаем программу обратно
  IfSilent 0 end
    IntCmp $WasRunning 0 end
    Exec '"$INSTDIR\FlorentinPlanes.exe"'
  end:
SectionEnd

Section Uninstall
  Call un.CloseApp
  Delete "$INSTDIR\FlorentinPlanes.exe"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  Delete "$LOCALAPPDATA\${NAME}\logos\*.png"
  RMDir "$LOCALAPPDATA\${NAME}\logos"
  RMDir "$LOCALAPPDATA\${NAME}"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${NAME}"
  DeleteRegKey HKCU "Software\${NAME}"
  DeleteRegKey HKCU "${UNINST}"
SectionEnd
