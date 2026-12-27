<#
.SYNOPSIS
  Builds Aether Studio (Windows 11 x64) — per-user NSIS .exe installer and optional portable folder.
.NOTES
  Does NOT auto-download AI model weights or modify GPU/driver/MUX/BIOS/power settings.
  Only run on Windows 11 x64 with Rust (stable-x86_64-pc-windows-msvc), Node.js, MSVC Build Tools, and WebView2.
#>
param(
  [switch]$Portable,
  [switch]$SkipTests
)

$ErrorActionPreference = "Stop"

Write-Host "==> Verifying toolchain..." -ForegroundColor Cyan
node -v
npm -v
cargo --version
rustc --version

if (-not $SkipTests) {
  Write-Host "==> Running frontend typecheck, build, and tests..." -ForegroundColor Cyan
  npm run build
  if ($LASTEXITCODE -ne 0) { throw "Frontend build failed." }

  npm run test:frontend
  if ($LASTEXITCODE -ne 0) { throw "Frontend unit tests failed." }

  Write-Host "==> Running Rust unit tests..." -ForegroundColor Cyan
  cargo test --manifest-path src-tauri/Cargo.toml
  if ($LASTEXITCODE -ne 0) { throw "Rust tests failed." }
}

Write-Host "==> Building Tauri 2 Windows installer (NSIS currentUser)..." -ForegroundColor Cyan
npm run tauri:build
if ($LASTEXITCODE -ne 0) { throw "Tauri build failed." }

$releaseExe = "src-tauri\target\release\aether-studio.exe"
$nsisDir = "src-tauri\target\release\bundle\nsis"

if (Test-Path $nsisDir) {
  Write-Host "==> NSIS installer(s) generated:" -ForegroundColor Green
  Get-ChildItem $nsisDir -Filter "*.exe" | ForEach-Object { Write-Host "    $($_.FullName)" }
}

if ($Portable -and (Test-Path $releaseExe)) {
  $portableDir = "dist-portable\AetherStudio-portable-win-x64"
  New-Item -ItemType Directory -Force -Path $portableDir | Out-Null
  Copy-Item $releaseExe -Destination (Join-Path $portableDir "AetherStudio.exe") -Force
  @(
    "Aether Studio Portable (Windows 11 x64)",
    "Requires Microsoft Edge WebView2 Runtime (preinstalled on Windows 11).",
    "Requires local WebUI Forge or Forge Neo on 127.0.0.1 for image generation.",
    "Data is stored per-user in %LOCALAPPDATA%\local.aetherstudio.desktop unless configured otherwise."
  ) | Set-Content (Join-Path $portableDir "README.txt")
  Write-Host "==> Portable build staged at: $portableDir" -ForegroundColor Green
}
