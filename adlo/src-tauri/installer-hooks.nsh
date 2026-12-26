; Adlo installer hooks: stop the sidecar before install/uninstall, wait until target files are
; writable, copy the libghostty-vt runtime DLL after install and remove it before uninstall.
;
; Why waits are required: in-app updates launch this NSIS installer while the old app is still
; exiting, and the sidecar spawns OpenConsole.exe plus shells whose file handles can outlive
; taskkill by a short window. NSIS File then shows "Error opening file for writing" and a passive
; installer stays on the "Installation Aborted" page until the user closes it. The pre-install
; hook kills the sidecar tree, then probes each installed file until it can be opened for write
; (up to 15 s) and exits cleanly with one error dialog if a file remains locked. The uninstall
; hook waits for the sidecar/DLL/resource handles before deleting them, while the main exe stays
; handled by the template's CheckIfAppIsRunning prompt.

!ifndef ADL_SIDECAR_IMAGE
  !define ADL_SIDECAR_IMAGE "adl-server.exe"
!endif

!macro ADL_WAIT_FILE_UNLOCKED FILE TIMEOUT_LABEL
  !define AdlWaitFileUnique ${__LINE__}
  StrCpy $R6 0
  adl_wait_file_${AdlWaitFileUnique}:
    ${IfNot} ${FileExists} "${FILE}"
      Goto adl_wait_file_done_${AdlWaitFileUnique}
    ${EndIf}
    ClearErrors
    FileOpen $R9 "${FILE}" a
    IfErrors adl_wait_file_locked_${AdlWaitFileUnique}
    FileClose $R9
    Goto adl_wait_file_done_${AdlWaitFileUnique}
  adl_wait_file_locked_${AdlWaitFileUnique}:
    IntOp $R6 $R6 + 1
    ${If} $R6 >= 75
      StrCpy $R7 "${FILE}"
      Goto ${TIMEOUT_LABEL}
    ${EndIf}
    Sleep 200
    Goto adl_wait_file_${AdlWaitFileUnique}
  adl_wait_file_done_${AdlWaitFileUnique}:
  !undef AdlWaitFileUnique
!macroend

!macro NSIS_HOOK_PREINSTALL
  DetailPrint "Stopping Adlo engine (${ADL_SIDECAR_IMAGE})..."
  nsExec::Exec '"$SYSDIR\taskkill.exe" /F /IM ${ADL_SIDECAR_IMAGE} /T'
  Pop $0
  !insertmacro ADL_WAIT_FILE_UNLOCKED "$INSTDIR\${MAINBINARYNAME}.exe" adl_preinstall_timeout
  !insertmacro ADL_WAIT_FILE_UNLOCKED "$INSTDIR\adl-server.exe" adl_preinstall_timeout
  !insertmacro ADL_WAIT_FILE_UNLOCKED "$INSTDIR\ghostty-vt.dll" adl_preinstall_timeout
  !insertmacro ADL_WAIT_FILE_UNLOCKED "$INSTDIR\uninstall.exe" adl_preinstall_timeout
  !insertmacro ADL_WAIT_FILE_UNLOCKED "$INSTDIR\resources\env-baseline.json" adl_preinstall_timeout
  !insertmacro ADL_WAIT_FILE_UNLOCKED "$INSTDIR\resources\conpty\x64\conpty.dll" adl_preinstall_timeout
  !insertmacro ADL_WAIT_FILE_UNLOCKED "$INSTDIR\resources\conpty\x64\OpenConsole.exe" adl_preinstall_timeout
  !insertmacro ADL_WAIT_FILE_UNLOCKED "$INSTDIR\resources\libghostty-vt\x64\ghostty-vt.dll" adl_preinstall_timeout
  !insertmacro ADL_WAIT_FILE_UNLOCKED "$INSTDIR\resources\libghostty-vt\x64\LICENSE" adl_preinstall_timeout
  Goto adl_preinstall_files_ready
  adl_preinstall_timeout:
    MessageBox MB_OK|MB_ICONSTOP "Adlo update could not replace a locked file:$\r$\n$R7$\r$\nClose the program using this file and run the update again."
    Quit
  adl_preinstall_files_ready:
!macroend

!macro NSIS_HOOK_POSTINSTALL
  DetailPrint "Installing libghostty-vt runtime DLL beside adl-server.exe..."
  CopyFiles /SILENT "$INSTDIR\resources\libghostty-vt\x64\ghostty-vt.dll" "$INSTDIR\ghostty-vt.dll"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  DetailPrint "Stopping Adlo engine (${ADL_SIDECAR_IMAGE})..."
  nsExec::Exec '"$SYSDIR\taskkill.exe" /F /IM ${ADL_SIDECAR_IMAGE} /T'
  Pop $0
  !insertmacro ADL_WAIT_FILE_UNLOCKED "$INSTDIR\adl-server.exe" adl_preuninstall_timeout
  !insertmacro ADL_WAIT_FILE_UNLOCKED "$INSTDIR\ghostty-vt.dll" adl_preuninstall_timeout
  !insertmacro ADL_WAIT_FILE_UNLOCKED "$INSTDIR\resources\env-baseline.json" adl_preuninstall_timeout
  !insertmacro ADL_WAIT_FILE_UNLOCKED "$INSTDIR\resources\conpty\x64\conpty.dll" adl_preuninstall_timeout
  !insertmacro ADL_WAIT_FILE_UNLOCKED "$INSTDIR\resources\conpty\x64\OpenConsole.exe" adl_preuninstall_timeout
  !insertmacro ADL_WAIT_FILE_UNLOCKED "$INSTDIR\resources\libghostty-vt\x64\ghostty-vt.dll" adl_preuninstall_timeout
  !insertmacro ADL_WAIT_FILE_UNLOCKED "$INSTDIR\resources\libghostty-vt\x64\LICENSE" adl_preuninstall_timeout
  Goto adl_preuninstall_files_ready
  adl_preuninstall_timeout:
    MessageBox MB_OK|MB_ICONSTOP "Adlo uninstall could not remove a locked file:$\r$\n$R7$\r$\nClose the program using this file and run the uninstall again."
    Quit
  adl_preuninstall_files_ready:
  Delete "$INSTDIR\ghostty-vt.dll"
!macroend
