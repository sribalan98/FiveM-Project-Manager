# One-command build & launch script for FiveM Project Manager
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnullvm"

cargo build

$dll = Get-ChildItem "target\debug\build" -Filter "WebView2Loader.dll" -Recurse -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -match "x64" } |
    Select-Object -First 1
if ($dll -and -not (Test-Path "target\debug\WebView2Loader.dll")) {
    Copy-Item $dll.FullName "target\debug\WebView2Loader.dll" -Force
}

Start-Process -FilePath "target\debug\fivem-project-manager.exe" -WorkingDirectory $PSScriptRoot
