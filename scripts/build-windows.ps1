# Builds the CtrlRoom installer on Windows.
# Run from the CtrlRoom folder:  powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1
$ErrorActionPreference = "Stop"

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw "Rust is missing. Install it from https://rustup.rs" }
if (-not (Get-Command npm -ErrorAction SilentlyContinue)) { throw "Node.js is missing. Install it from https://nodejs.org" }

Write-Host "Running engine tests..."
cargo test -p ctrlroom-core
if ($LASTEXITCODE -ne 0) { throw "Tests failed. Not building." }

Write-Host "Installing interface packages..."
npm ci

Write-Host "Building CtrlRoom..."
npx tauri build
if ($LASTEXITCODE -ne 0) { throw "Build failed." }

$installer = Get-ChildItem target\release\bundle\nsis\*.exe | Select-Object -First 1
Write-Host ""
Write-Host "Done. Installer: $($installer.FullName)"
Write-Host "Portable app:   $(Resolve-Path target\release\ctrlroom.exe)"
