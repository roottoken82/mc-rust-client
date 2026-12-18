# Build Rosty Client for Windows (native)
#
# Compiles the Rust launcher (rosty.exe) and all Java mods, then collects
# every artifact into a single dist\ folder for portable distribution.
#
# Requirements:
#   - Rust (https://rustup.rs)          -> cargo
#   - JDK 21 (https://adoptium.net)     -> java (Gradle needs it)
#
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$RepoRoot = Split-Path -Parent $PSScriptRoot

function Step([string]$msg) {
    Write-Host ""
    Write-Host "==> $msg" -ForegroundColor Cyan
}

# --- Prereq checks -----------------------------------------------------------
Step "Checking prerequisites"

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Error "cargo not found. Install Rust from https://rustup.rs and restart your shell."
}
$cargoVer = & cargo --version
Write-Host "cargo: $cargoVer"

if (-not (Get-Command java -ErrorAction SilentlyContinue)) {
    Write-Error "java not found. Install a JDK 21 from https://adoptium.net"
}
$javaVer = & java -version 2>&1 | Select-Object -First 1
Write-Host "$javaVer"

# --- Rust launcher -----------------------------------------------------------
Step "Building Rust launcher (release)"
Push-Location (Join-Path $RepoRoot "launcher")
try {
    & cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
}
finally {
    Pop-Location
}
$Exe = Join-Path $RepoRoot "launcher\target\release\rosty.exe"
if (-not (Test-Path $Exe)) { throw "rosty.exe not found at $Exe" }
Write-Host "rosty.exe -> $Exe"

# --- Java mods ---------------------------------------------------------------
Step "Building Java mods (fabric / forge / neoforge)"
Push-Location (Join-Path $RepoRoot "minecraft-mod")
try {
    & .\gradlew.bat :fabric:build :forge:build :neoforge:build --console=plain
    if ($LASTEXITCODE -ne 0) { throw "gradlew build failed" }
}
finally {
    Pop-Location
}

# --- Collect artifacts -------------------------------------------------------
Step "Collecting artifacts"
$Dist = Join-Path $RepoRoot "dist"
New-Item -ItemType Directory -Force -Path $Dist | Out-Null
Remove-Item -Path (Join-Path $Dist "*") -Force -ErrorAction SilentlyContinue

Copy-Item $Exe (Join-Path $Dist "rosty.exe")

$Loaders = @("fabric", "forge", "neoforge")
foreach ($loader in $Loaders) {
    $libs = Join-Path $RepoRoot "minecraft-mod\$loader\build\libs"
    if (Test-Path $libs) {
        Get-ChildItem -Path $libs -Filter "*.jar" | ForEach-Object {
            Copy-Item $_.FullName (Join-Path $Dist $_.Name)
            Write-Host ("  {0}" -f $_.Name)
        }
    }
}

Step "Done"
Write-Host "Artifacts in: $Dist"
Get-ChildItem $Dist | ForEach-Object { Write-Host ("  {0}" -f $_.Name) }
