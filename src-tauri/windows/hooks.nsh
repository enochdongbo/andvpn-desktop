; AndVPN NSIS hooks — interim unsigned install path.
; Clears Mark-of-the-Web on installed binaries after copy (no Azure required).
; Remove / no-op once Azure Trusted Signing is always used in CI.

!macro NSIS_HOOK_POSTINSTALL
  nsExec::ExecToLog 'powershell -NoProfile -ExecutionPolicy Bypass -Command "Get-ChildItem -LiteralPath ''$INSTDIR'' -Recurse -Include *.exe,*.dll -ErrorAction SilentlyContinue | Unblock-File -ErrorAction SilentlyContinue"'
!macroend
