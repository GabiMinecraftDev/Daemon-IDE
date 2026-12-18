@echo off
setlocal

set "PROJECT_ROOT=%~dp0..\.."
pushd "%~dp0..\.." || exit /b 1
cargo build --release --target x86_64-pc-windows-gnu
set "BUILD_EXIT_CODE=%ERRORLEVEL%"
popd

if not "%BUILD_EXIT_CODE%"=="0" exit /b %BUILD_EXIT_CODE%
echo Build Windows termine : target\x86_64-pc-windows-gnu\release\daemonide.exe
