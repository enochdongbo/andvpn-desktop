; AndVPN NSIS hooks — interim unsigned install path.
; Clears Mark-of-the-Web on installed binaries after copy (no Azure required).
; Remove / no-op once Azure Trusted Signing is always used in CI.

; Version 0.1.39 and earlier made AndVPN the default app, with its icon, for .conf,
; .ovpn, .json and .txt. Give each one back: restore what the installer saved,
; or clear our value so Windows uses its own default again.
!macro ANDVPN_GIVE_BACK EXT
  ReadRegStr $R0 SHCTX "Software\Classes\.${EXT}" ""
  ${If} $R0 == "AndVPN Configuration"
    ReadRegStr $R1 SHCTX "Software\Classes\.${EXT}" "AndVPN Configuration_backup"
    ${If} $R1 == ""
    ${OrIf} $R1 == "AndVPN Configuration"
      DeleteRegValue SHCTX "Software\Classes\.${EXT}" ""
    ${Else}
      WriteRegStr SHCTX "Software\Classes\.${EXT}" "" "$R1"
    ${EndIf}
  ${EndIf}
  DeleteRegValue SHCTX "Software\Classes\.${EXT}" "AndVPN Configuration_backup"
!macroend

; List AndVPN under "Open with" for a format that belongs to another app.
!macro ANDVPN_OFFER EXT
  WriteRegStr SHCTX "Software\Classes\.${EXT}\OpenWithProgids" "AndVPN.Import" ""
!macroend

!macro NSIS_HOOK_POSTINSTALL
  Push $R0
  Push $R1
  !insertmacro ANDVPN_GIVE_BACK "conf"
  !insertmacro ANDVPN_GIVE_BACK "ovpn"
  !insertmacro ANDVPN_GIVE_BACK "json"
  !insertmacro ANDVPN_GIVE_BACK "txt"
  WriteRegStr SHCTX "Software\Classes\AndVPN.Import" "" "VPN profile"
  WriteRegStr SHCTX "Software\Classes\AndVPN.Import\shell\open\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
  !insertmacro ANDVPN_OFFER "ovpn"
  !insertmacro ANDVPN_OFFER "conf"
  !insertmacro UPDATEFILEASSOC
  Pop $R1
  Pop $R0
  nsExec::ExecToLog 'powershell -NoProfile -ExecutionPolicy Bypass -Command "Get-ChildItem -LiteralPath ''$INSTDIR'' -Recurse -Include *.exe,*.dll -ErrorAction SilentlyContinue | Unblock-File -ErrorAction SilentlyContinue"'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue SHCTX "Software\Classes\.ovpn\OpenWithProgids" "AndVPN.Import"
  DeleteRegValue SHCTX "Software\Classes\.conf\OpenWithProgids" "AndVPN.Import"
  DeleteRegKey SHCTX "Software\Classes\AndVPN.Import"
!macroend
