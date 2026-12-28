Unicode true
Name "OBSBot4Windows"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\OBSBot4Windows"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!include "MUI2.nsh"
!include "LogicLib.nsh"

!define MUI_ICON "icon.ico"
!define MUI_UNICON "icon.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\obsbot4windows-gui.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch OBSBot4Windows"

Var AutostartCheckbox
Var AutostartState

!insertmacro MUI_PAGE_WELCOME
Page custom AutostartPageCreate AutostartPageLeave
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  StrCpy $AutostartState 1
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "OBSBot4Windows"
  ${If} $0 == ""
    ${If} ${Silent}
      StrCpy $AutostartState 0
    ${EndIf}
  ${EndIf}
FunctionEnd

Function AutostartPageCreate
  !insertmacro MUI_HEADER_TEXT "Startup" "Choose how OBSBot4Windows starts."
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}
  ${NSD_CreateCheckbox} 0 8u 100% 12u "Start OBSBot4Windows with Windows (minimized to the tray)"
  Pop $AutostartCheckbox
  ${NSD_Check} $AutostartCheckbox
  ${If} $AutostartState == 0
    ${NSD_Uncheck} $AutostartCheckbox
  ${EndIf}
  nsDialogs::Show
FunctionEnd

Function AutostartPageLeave
  ${NSD_GetState} $AutostartCheckbox $AutostartState
FunctionEnd

Section "OBSBot4Windows" SecMain
  nsExec::ExecToLog 'taskkill /F /IM obsbot4windows-gui.exe /T'
  Pop $0
  nsExec::ExecToLog 'taskkill /F /IM obsbot4windows-gui-native.exe /T'
  Pop $0
  nsExec::ExecToLog 'taskkill /F /IM obsbot4windowsd.exe /T'
  Pop $0

  SetOutPath "$INSTDIR"
  File "${SOURCE_DIR}\obsbot4windows-gui.exe"
  File "${SOURCE_DIR}\obsbot4windows.exe"
  File "${SOURCE_DIR}\obsbot4windowsd.exe"
  File "${SOURCE_DIR}\README.md"
  File "${SOURCE_DIR}\LICENSE"
  File "${SOURCE_DIR}\CHANGELOG.md"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\OBSBot4Windows"
  CreateShortcut "$SMPROGRAMS\OBSBot4Windows\OBSBot4Windows.lnk" "$INSTDIR\obsbot4windows-gui.exe"
  CreateShortcut "$SMPROGRAMS\OBSBot4Windows\OBSBot4Windows CLI.lnk" "$INSTDIR\obsbot4windows.exe"
  CreateShortcut "$SMPROGRAMS\OBSBot4Windows\Uninstall OBSBot4Windows.lnk" "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OBSBot4Windows" "DisplayName" "OBSBot4Windows"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OBSBot4Windows" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OBSBot4Windows" "Publisher" "OBSBot4Windows"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OBSBot4Windows" "DisplayIcon" "$INSTDIR\obsbot4windows-gui.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OBSBot4Windows" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OBSBot4Windows" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OBSBot4Windows" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OBSBot4Windows" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OBSBot4Windows" "NoRepair" 1
  WriteRegStr HKCU "Software\OBSBot4Windows" "InstallDir" "$INSTDIR"

  ${If} $AutostartState == 1
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "OBSBot4Windows" '"$INSTDIR\obsbot4windows-gui.exe" --minimized'
  ${Else}
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "OBSBot4Windows"
  ${EndIf}

  System::Call 'shell32.dll::SHChangeNotify(i 0x08000000, i 0, i 0, i 0)'
SectionEnd

Function un.onInit
  ReadRegStr $0 HKCU "Software\OBSBot4Windows" "InstallDir"
FunctionEnd

Section "Uninstall"
  nsExec::ExecToLog 'taskkill /F /IM obsbot4windows-gui.exe /T'
  Pop $0
  nsExec::ExecToLog 'taskkill /F /IM obsbot4windows-gui-native.exe /T'
  Pop $0
  nsExec::ExecToLog 'taskkill /F /IM obsbot4windowsd.exe /T'
  Pop $0

  Delete "$SMPROGRAMS\OBSBot4Windows\OBSBot4Windows.lnk"
  Delete "$SMPROGRAMS\OBSBot4Windows\OBSBot4Windows CLI.lnk"
  Delete "$SMPROGRAMS\OBSBot4Windows\Uninstall OBSBot4Windows.lnk"
  RMDir "$SMPROGRAMS\OBSBot4Windows"
  RMDir /r "$INSTDIR"

  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OBSBot4Windows"
  DeleteRegKey HKCU "Software\OBSBot4Windows"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "OBSBot4Windows"
  System::Call 'shell32.dll::SHChangeNotify(i 0x08000000, i 0, i 0, i 0)'
SectionEnd
