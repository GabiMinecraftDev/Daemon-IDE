@echo off
setlocal

set "PROJECT_ROOT=%~dp0..\.."
pushd "%~dp0..\.." || exit /b 1
cargo build --release --target aarch64-apple-darwin
set "BUILD_EXIT_CODE=%ERRORLEVEL%"
popd

if not "%BUILD_EXIT_CODE%"=="0" exit /b %BUILD_EXIT_CODE%
echo Build macOS termine : target\aarch64-apple-darwin\release\daemonide
