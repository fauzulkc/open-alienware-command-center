; The installer's own steps (Tauri's NSIS template calls these; see installer.conf.json).
;
; Before files are replaced or removed, a running copy is asked to quit, so it puts the fans and the
; keyboard back first. Killing it, as the template does with whatever still runs, would leave them raised.

!macro COCKPIT_QUIT
  FindWindow $R8 "oss.aliencockpit.app-sic" "oss.aliencockpit.app-siw"
  ${If} $R8 <> 0
  ${AndIf} ${FileExists} "$INSTDIR\alien-cockpit.exe"
    DetailPrint "Asking Alien Cockpit OSS to quit..."
    nsExec::Exec '"$INSTDIR\alien-cockpit.exe" --quit'
    Pop $R9
    ; Up to 15 s for it to be gone.
    ${For} $R9 1 30
      FindWindow $R8 "oss.aliencockpit.app-sic" "oss.aliencockpit.app-siw"
      ${If} $R8 = 0
        ${ExitFor}
      ${EndIf}
      Sleep 500
    ${Next}
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro COCKPIT_QUIT
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro COCKPIT_QUIT
  ; The sign-in task goes with the program, but stays through an update. Settings and logs are never touched.
  ${If} $UpdateMode <> 1
    nsExec::Exec '"$SYSDIR\schtasks.exe" /Delete /TN "Alien Cockpit OSS" /F'
    Pop $R9
  ${EndIf}
!macroend
