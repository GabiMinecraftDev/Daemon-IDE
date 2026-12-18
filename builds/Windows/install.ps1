$ErrorActionPreference = 'Stop'

$projectRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$buildDir = Join-Path $projectRoot 'target\x86_64-pc-windows-gnu\release'
$executable = Join-Path $buildDir 'daemonide.exe'
$icon = Join-Path $projectRoot 'icons\icon.ico'
$programsDir = Join-Path $env:LOCALAPPDATA 'Programs\DaemonIDE'
$startMenuDir = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'

if (-not (Test-Path -LiteralPath $executable -PathType Leaf)) {
    throw "Build Windows introuvable : $executable. Lancez builds\Windows\build-win.bat avant l’installation."
}
if (-not (Test-Path -LiteralPath $icon -PathType Leaf)) {
    throw "Icône Windows introuvable : $icon."
}

New-Item -ItemType Directory -Force -Path $programsDir, $startMenuDir | Out-Null
Copy-Item -LiteralPath $executable -Destination (Join-Path $programsDir 'daemonide.exe') -Force
Copy-Item -LiteralPath $icon -Destination (Join-Path $programsDir 'icon.ico') -Force

$shortcutPath = Join-Path $startMenuDir 'Daemon IDE.lnk'
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($shortcutPath)
$shortcut.TargetPath = Join-Path $programsDir 'daemonide.exe'
$shortcut.WorkingDirectory = $programsDir
$shortcut.IconLocation = (Join-Path $programsDir 'icon.ico') + ',0'
$shortcut.Save()

Write-Output "Daemon IDE installé dans $programsDir"
Write-Output "Raccourci et icône ajoutés au menu Démarrer."
