@echo off
REM AndVPN — double-click helper (Windows). Unblocks installer + launches setup.
REM Interim path without Azure Trusted Signing. See docs/CODE_SIGNING.md.
setlocal
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0Allow-AndVPN-Install.ps1" %*
set EXITCODE=%ERRORLEVEL%
endlocal & exit /b %EXITCODE%
