@echo off
rem Called by cargo-packager and NSIS for each Windows file to sign.
setlocal
if "%LW_SIGN_THUMBPRINT%"=="" (
  echo LW_SIGN_THUMBPRINT not set: %~nx1 left unsigned.
  exit /b 0
)
rem When cmd runs a quoted bare name found on PATH, %~dp0 is the current folder, so search PATH.
for %%F in (lw-sign.cmd) do set "LW_HERE=%%~dp$PATH:F"
rem Inherited from PowerShell 7 this breaks Windows PowerShell's Cert: drive and signing cmdlets.
set "PSModulePath="
powershell -NoProfile -ExecutionPolicy RemoteSigned -File "%LW_HERE%sign.ps1" -Path "%~1"
if errorlevel 1 exit /b 1
if defined LW_SIGN_LOG >>"%LW_SIGN_LOG%" echo %~1
exit /b 0
