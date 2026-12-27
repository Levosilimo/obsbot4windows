!macro NSIS_HOOK_PREINSTALL
  nsExec::ExecToLog 'taskkill /F /IM obsbot4windows-gui.exe /T'
  Pop $0
  nsExec::ExecToLog 'taskkill /F /IM obsbot4windowsd.exe /T'
  Pop $0
!macroend

!macro NSIS_HOOK_POSTINSTALL
  System::Call 'shell32.dll::SHChangeNotify(i 0x08000000, i 0, i 0, i 0)'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::ExecToLog 'taskkill /F /IM obsbot4windows-gui.exe /T'
  Pop $0
  nsExec::ExecToLog 'taskkill /F /IM obsbot4windowsd.exe /T'
  Pop $0
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "OBSBot4Windows"
  DeleteRegValue HKLM "Software\Microsoft\Windows\CurrentVersion\Run" "OBSBot4Windows"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "OBSBot4Windows"
  DeleteRegValue HKLM "Software\Microsoft\Windows\CurrentVersion\Run" "OBSBot4Windows"
!macroend
