@echo off
setlocal

set "PROJECT_ROOT=%~dp0..\.."
pushd "%~dp0..\.." || exit /b 1
cargo build --release --target x86_64-unknown-linux-gnu
set "BUILD_EXIT_CODE=%ERRORLEVEL%"
popd

if not "%BUILD_EXIT_CODE%"=="0" exit /b %BUILD_EXIT_CODE%
echo Build Linux termine : target\x86_64-unknown-linux-gnu\release\daemonide
