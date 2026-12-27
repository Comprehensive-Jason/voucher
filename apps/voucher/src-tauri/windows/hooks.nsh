; Voucher's installer hooks (Tauri NSIS). The installer runs as an
; administrator, so it can register the guard service and start Voucher in
; the tray for everyone who signs in.

!macro NSIS_HOOK_PREINSTALL
  ; An update installs over a running guard, whose program is locked while it
  ; runs. Stop it first and wait until its process has exited: 0.1.0's guard
  ; doesn't report that it's stopping, so `net stop` can return too early.
  ; The browser policy it wrote stays in force meanwhile, and the step below
  ; starts it again. On a first install there's nothing to stop.
  ; PowerShell by its full path: a bare name would first find any
  ; powershell.exe beside the installer, such as one planted in Downloads.
  nsExec::ExecToLog '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -Command "Stop-Service VoucherGuard -ErrorAction SilentlyContinue; Get-Process voucher-guard -ErrorAction SilentlyContinue | Wait-Process -Timeout 30 -ErrorAction SilentlyContinue"'
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; The guard: a service running as SYSTEM, started at boot, restarted if it
  ; dies. After an update this re-points the existing service and starts it.
  ; It ends with 0 only once the guard is running. Otherwise say so by the
  ; installer's exit code, and in a box when someone is there to close it:
  ; /SD answers it in a silent install (/S), but not in a passive one (/P).
  nsExec::ExecToLog '"$INSTDIR\voucher-guard.exe" install'
  Exch $0
  ${If} $0 != 0
    SetErrorLevel 3
    ${If} $PassiveMode <> 1
      MessageBox MB_OK|MB_ICONEXCLAMATION "Voucher is installed, but its guard didn't start, so programs and sites on this PC may not follow your Rules.$\n$\nRestart the PC, then run this installer again." /SD IDOK
    ${EndIf}
  ${EndIf}
  Pop $0
  ; Voucher in the tray at every sign-in.
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Run" "Voucher" '"$INSTDIR\Voucher.exe" --tray'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Stops the guard and clears the browser policy it wrote. While the guard
  ; is gone the Ledger sees no check-ins, so its absence shows as a Gap.
  ;
  ; A real uninstall also removes everything Voucher kept: the guard's data
  ; folder, every user's Voucher folder, and the installer's own registry key.
  ; Windows (Settings, or running uninstall.exe) runs a copy of the
  ; uninstaller from a temporary folder. The installer runs this one in place
  ; instead, when someone reinstalling by hand picks "Uninstall before
  ; installing"; then Voucher's data stays for the install that follows.
  ${If} $UpdateMode <> 1
  ${AndIf} $EXEPATH != "$INSTDIR\uninstall.exe"
    nsExec::ExecToLog '"$INSTDIR\voucher-guard.exe" uninstall --purge'
    DeleteRegKey HKLM "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty HKLM "${MANUKEY}"
    DeleteRegValue HKCU "${MANUPRODUCTKEY}" "Installer Language"
    DeleteRegKey /ifempty HKCU "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty HKCU "${MANUKEY}"
  ${Else}
    nsExec::ExecToLog '"$INSTDIR\voucher-guard.exe" uninstall'
  ${EndIf}
  DeleteRegValue HKLM "Software\Microsoft\Windows\CurrentVersion\Run" "Voucher"
!macroend
