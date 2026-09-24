!macro NSIS_HOOK_PREINSTALL
  DetailPrint "$(cliplyPreparingInstallDir)"

  !if "${INSTALLMODE}" == "perMachine"
    SetShellVarContext all
  !endif

  ExecWait '"$SYSDIR\taskkill.exe" /F /T /IM "${MAINBINARYNAME}.exe"'
  Sleep 800

  nsis_tauri_utils::KillProcess "${MAINBINARYNAME}.exe"
  Pop $R0
  Sleep 1200

  nsis_tauri_utils::FindProcess "${MAINBINARYNAME}.exe"
  Pop $R0
  ${If} $R0 = 0
    MessageBox MB_ICONSTOP "$(cliplyAppStillRunning)"
    Abort
  ${EndIf}

  RMDir /r "$INSTDIR\cliply.exe.WebView2"
  Delete /REBOOTOK "$INSTDIR\${MAINBINARYNAME}.exe"
  Delete /REBOOTOK "$INSTDIR\*.rbf"

  ClearErrors
  CreateDirectory "$INSTDIR"
  FileOpen $R1 "$INSTDIR\.cliply_write_test" w
  ${If} ${Errors}
    MessageBox MB_ICONSTOP "$(cliplyInstallDirNotWritable)"
    Abort
  ${EndIf}
  FileClose $R1
  Delete "$INSTDIR\.cliply_write_test"
!macroend
