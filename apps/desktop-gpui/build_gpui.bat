@echo off
call "D:\IDE\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvars64.bat" >nul 2>&1
set PATH=C:\Strawberry\perl\bin;C:\Strawberry\c\bin;%PATH%
set OPENSSL_NO_VENDOR=1
set OPENSSL_DIR=D:\DevTools\project\orbit\target\debug\build\openssl-sys-4ba1b71a795b76a1\out\openssl-build\install
set TEMP=D:\DevTools\project\orbit\apps\desktop-gpui\target\tmp
set TMP=D:\DevTools\project\orbit\apps\desktop-gpui\target\tmp
set RUST_MIN_STACK=268435456
cd /d D:\DevTools\project\orbit\apps\desktop-gpui
cargo %* 2>&1
