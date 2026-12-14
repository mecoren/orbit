@echo off
rem Windows build entry: MSVC env + GPUI dependency build env.
rem See docs/18-gpui-full-plan.md 9.1 for the original pitfalls.
setlocal
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
for /f "usebackq delims=" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSDIR=%%i"
if defined VSDIR call "%VSDIR%\VC\Auxiliary\Build\vcvars64.bat" >nul 2>&1
if exist C:\Strawberry\perl\bin set "PATH=C:\Strawberry\perl\bin;C:\Strawberry\c\bin;%PATH%"
rem Reuse the OpenSSL build already produced for the dev profile; otherwise let
rem openssl-src build vendored (fresh machine).
set "OPENSSL_NO_VENDOR="
set "OPENSSL_DIR="
for /d %%d in ("%~dp0target\debug\build\openssl-sys-*") do (
  if exist "%%~d\out\openssl-build\install\lib\libssl.lib" (
    set "OPENSSL_NO_VENDOR=1"
    set "OPENSSL_DIR=%%~d\out\openssl-build\install"
  )
)
rem Newer cargo lays openssl-sys build dirs out as `openssl-sys\<hash>` (no dash).
rem Without scanning that level the debug OpenSSL build is not reused for release
rem and the build waits another ~20 minutes.
for /d %%d in ("%~dp0target\debug\build\openssl-sys\*") do (
  if exist "%%~d\out\openssl-build\install\lib\libssl.lib" (
    set "OPENSSL_NO_VENDOR=1"
    set "OPENSSL_DIR=%%~d\out\openssl-build\install"
  )
)
rem Project-local target dir: the machine-wide CARGO_TARGET_DIR (C:\wt) is shared
rem with other checkouts and serializes builds behind their directory lock.
set "CARGO_TARGET_DIR=%~dp0target"
set "TEMP=%~dp0target\tmp"
set "TMP=%~dp0target\tmp"
if not exist "%TEMP%" mkdir "%TEMP%"
set "RUST_MIN_STACK=268435456"
cd /d "%~dp0"
cargo %* 2>&1
