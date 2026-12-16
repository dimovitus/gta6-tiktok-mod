param(
    [string]$VodkaReleaseDir = "C:\Users\Dimovitus\AppData\Local\AmericasLauncher\sources\vodka\target\release"
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path

$DllSrc = Join-Path $Root "target\release\vodka_tiktok.dll"
$LuauSrc = Join-Path $Root "luau\tiktok.luau"
$IconSrc = Join-Path $Root "assets\icon.png"

if (-not (Test-Path $DllSrc)) {
    throw "Missing $DllSrc. Run 'cargo build --release' first."
}
if (-not (Test-Path $VodkaReleaseDir)) {
    throw "VODKA release folder not found: $VodkaReleaseDir"
}

$ModsDir = Join-Path $VodkaReleaseDir "mods"
$ScriptsDir = Join-Path $VodkaReleaseDir "scripts"
$IconDir = Join-Path $ScriptsDir "tiktok"

New-Item -ItemType Directory -Force -Path $ModsDir, $ScriptsDir, $IconDir | Out-Null

Copy-Item -Force $DllSrc (Join-Path $ModsDir "vodka_tiktok.dll")
Copy-Item -Force $LuauSrc (Join-Path $ScriptsDir "tiktok.luau")
Copy-Item -Force $IconSrc (Join-Path $IconDir "icon.png")

Write-Host "Installed GTA 6 Tik-Tok mod to $VodkaReleaseDir" -ForegroundColor Green
Write-Host "  - mods\vodka_tiktok.dll"
Write-Host "  - scripts\tiktok.luau"
Write-Host "  - scripts\tiktok\icon.png"
