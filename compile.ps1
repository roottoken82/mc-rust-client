# Rosty Client bootstrap build script (Windows)
#
# Bootstraps Rust via the official rustup installer when missing, detects MSVC
# or falls back to the GNU toolchain, verifies JDK 21, builds the Rust launcher
# and the Java mods (Fabric/Forge/NeoForge), and collects artifacts into dist\.
#
# Compatible with Windows PowerShell 5.1 and PowerShell 7+.

param(
    [switch]$Debug,
    [switch]$Test,
    [switch]$Clean,
    [switch]$Help
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest
$ProgressPreference = "SilentlyContinue"

$ExitOk = 0
$ExitBuildFail = 1
$ExitUnsupported = 2
$ExitMissingPrereq = 3
$ExitNetwork = 4

$DebugMode = [bool]$Debug
$RunTests = [bool]$Test
$CleanMode = [bool]$Clean

function Write-Step {
    param([string]$Message)
    Write-Host ""
    Write-Host ("==> " + $Message) -ForegroundColor Cyan
}

function Fail {
    param([int]$Code, [string]$Message)
    Write-Host ("ERROR: " + $Message) -ForegroundColor Red
    exit $Code
}

function Write-Usage {
    $lines = @(
        "Usage: .\compile.ps1 [-Debug] [-Test] [-Help]",
        "",
        "Build Rosty Client (Rust launcher + Fabric/Forge/NeoForge Java mods) into dist\.",
        "",
        "Options:",
        "  -Debug   Build the launcher without optimizations (cargo build) and build",
        "           the Gradle mod jars without running checks (Gradle has no separate",
        "           debug variant; these are the same distribution jars).",
        "  -Test    Run 'cargo test --workspace' and '.\gradlew.bat :common:test' before",
        "           building; any test failure aborts with exit code 1.",
        "  -Clean   Remove launcher\target\ first (clears stale artifacts from a",
        "           Linux build sharing this directory; fixes mixed '/' and '\' path errors).",
        "  -Help    Show this help and exit.",
        "",
        "Default: release Rust build, release mod jars, no tests.",
        "",
        "Exit codes:",
        "  0  success",
        "  1  build or test failure",
        "  2  unsupported OS/architecture or missing required tool with no auto-fix",
        "  3  missing prerequisite (JDK 21, linker, native libs) with instructions",
        "  4  network failure"
    )
    foreach ($line in $lines) {
        Write-Host $line
    }
}

function Get-CommandPath {
    param([string]$Name)
    $cmd = Get-Command -Name $Name -ErrorAction SilentlyContinue
    if ($null -eq $cmd) {
        return $null
    }
    if ($cmd.Source) {
        return $cmd.Source
    }
    return $null
}

function Invoke-CaptureProcess {
    param(
        [string]$FilePath,
        [string]$Arguments
    )
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $FilePath
    $psi.Arguments = $Arguments
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.CreateNoWindow = $true

    $proc = New-Object System.Diagnostics.Process
    $proc.StartInfo = $psi
    [void]$proc.Start()
    $errTask = $proc.StandardError.ReadToEndAsync()
    $outText = $proc.StandardOutput.ReadToEnd()
    $errText = $errTask.Result
    $proc.WaitForExit()
    $exitCode = $proc.ExitCode
    $proc.Dispose()

    return @{
        ExitCode = $exitCode
        Output = ($outText + "`n" + $errText)
    }
}

function Test-RustToolchain {
    $cargo = Get-CommandPath "cargo.exe"
    if (-not $cargo) { $cargo = Get-CommandPath "cargo" }
    $rustc = Get-CommandPath "rustc.exe"
    if (-not $rustc) { $rustc = Get-CommandPath "rustc" }
    if (-not $cargo -or -not $rustc) {
        return $false
    }
    try {
        $null = & $cargo --version
        if ($LASTEXITCODE -ne 0) { return $false }
        $null = & $rustc --version
        if ($LASTEXITCODE -ne 0) { return $false }
    } catch {
        return $false
    }
    return $true
}

function Install-Rust {
    Write-Step "Rust/Cargo not found; installing via official rustup"
    $url = "https://win.rustup.rs/x86_64"
    $uri = [System.Uri]$url
    if ($uri.Scheme -ne "https" -or $uri.Host -ne "win.rustup.rs") {
        Fail $ExitNetwork ("Refusing to download rustup from non-official URL: " + $url)
    }

    $tmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("rosty-rustup-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null
    $installer = Join-Path $tmpDir "rustup-init.exe"

    [System.Net.ServicePointManager]::SecurityProtocol = [System.Net.SecurityProtocolType]::Tls12
    try {
        Invoke-WebRequest -Uri $url -OutFile $installer -UseBasicParsing
    } catch {
        Remove-Item -LiteralPath $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
        Fail $ExitNetwork ("Failed to download the official rustup installer from " + $url + " (network error): " + $_.Exception.Message)
    }

    if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) {
        Remove-Item -LiteralPath $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
        Fail $ExitNetwork "Downloaded rustup installer file is missing."
    }

    $installerInfo = Get-Item -LiteralPath $installer
    if ($installerInfo.Length -lt 1048576) {
        Remove-Item -LiteralPath $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
        Fail $ExitNetwork ("Downloaded rustup installer is suspiciously small (" + $installerInfo.Length + " bytes); refusing to run it.")
    }

    $hasPeHeader = $false
    $stream = [System.IO.File]::OpenRead($installer)
    try {
        $header = New-Object byte[] 2
        $bytesRead = $stream.Read($header, 0, 2)
        if ($bytesRead -eq 2 -and $header[0] -eq 0x4D -and $header[1] -eq 0x5A) {
            $hasPeHeader = $true
        }
    } finally {
        $stream.Dispose()
    }
    if (-not $hasPeHeader) {
        Remove-Item -LiteralPath $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
        Fail $ExitNetwork "Downloaded file is not a Windows executable (missing MZ header); refusing to run it."
    }

    Write-Host ("Verified rustup installer from official HTTPS host win.rustup.rs (" + $installerInfo.Length + " bytes, PE header; no pinned checksum - HTTPS + size/header sanity check).")

    & $installer -y --profile minimal --default-toolchain stable
    $installExit = $LASTEXITCODE
    Remove-Item -LiteralPath $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
    if ($installExit -ne 0) {
        Fail $ExitBuildFail ("rustup installation failed with exit code " + $installExit + ".")
    }

    $env:Path = $CargoBin + ";" + $env:Path
    if (-not (Test-RustToolchain)) {
        Fail $ExitBuildFail ("Rust installation completed but cargo/rustc are not usable. Ensure " + $CargoBin + " is on PATH.")
    }

    $cargoVer = (& cargo --version | Out-String).Trim()
    $rustcVer = (& rustc --version | Out-String).Trim()
    Write-Host ("Installed Rust: " + $cargoVer + ", " + $rustcVer)
}

function Find-Jdk21 {
    $result = @{
        Success = $false
        Java = $null
        Javac = $null
        Home = $null
        Version = "not found"
    }

    $candidates = @()
    $javaHomeEnv = [Environment]::GetEnvironmentVariable("JAVA_HOME")
    if ($javaHomeEnv) {
        $candidates += @{
            Java = (Join-Path $javaHomeEnv "bin\java.exe")
            Javac = (Join-Path $javaHomeEnv "bin\javac.exe")
            Home = $javaHomeEnv
        }
    }

    $javaCmd = Get-CommandPath "java.exe"
    if (-not $javaCmd) { $javaCmd = Get-CommandPath "java" }
    $javacCmd = Get-CommandPath "javac.exe"
    if (-not $javacCmd) { $javacCmd = Get-CommandPath "javac" }
    if ($javaCmd -and $javacCmd) {
        $javaHomeGuess = Split-Path -Parent (Split-Path -Parent $javaCmd)
        $candidates += @{
            Java = $javaCmd
            Javac = $javacCmd
            Home = $javaHomeGuess
        }
    }

    foreach ($candidate in $candidates) {
        if (-not (Test-Path -LiteralPath $candidate.Java -PathType Leaf)) { continue }
        if (-not (Test-Path -LiteralPath $candidate.Javac -PathType Leaf)) { continue }
        $javaResult = Invoke-CaptureProcess -FilePath $candidate.Java -Arguments "-version"
        $javacResult = Invoke-CaptureProcess -FilePath $candidate.Javac -Arguments "-version"

        $firstLine = ($javaResult.Output -split "`r?`n" | Where-Object { $_.Trim().Length -gt 0 } | Select-Object -First 1)
        if ($firstLine) {
            $result.Version = [string]$firstLine
        }

        $javaOk = ($javaResult.Output -match 'version "21(?:\.|")') -or ($javaResult.Output -match '(?m)^(?:openjdk|java)\s+21(?:\.|\s|$)')
        $javacOk = $javacResult.Output -match '(?m)^javac\s+21(?:\.|\s|$)'
        if ($javaOk -and $javacOk) {
            $result.Success = $true
            $result.Java = $candidate.Java
            $result.Javac = $candidate.Javac
            $result.Home = $candidate.Home
            return $result
        }
    }
    return $result
}

function Find-VsInstallPath {
    $pf86 = [Environment]::GetEnvironmentVariable("ProgramFiles(x86)")
    if (-not $pf86) { return $null }
    $vswhere = Join-Path $pf86 "Microsoft Visual Studio\Installer\vswhere.exe"
    if (-not (Test-Path -LiteralPath $vswhere -PathType Leaf)) { return $null }
    $out = @()
    try {
        $out = @(& $vswhere -latest -products "*" -requires "Microsoft.VisualStudio.Component.VC.Tools.x86.x64" -property installationPath)
    } catch {
        return $null
    }
    if ($LASTEXITCODE -ne 0) { return $null }
    foreach ($line in $out) {
        if ($line) {
            $trimmed = ([string]$line).Trim()
            if ($trimmed.Length -gt 0) { return $trimmed }
        }
    }
    return $null
}

function Find-ClExe {
    $clOnPath = Get-CommandPath "cl.exe"
    if ($clOnPath) { return $clOnPath }

    $pf86 = [Environment]::GetEnvironmentVariable("ProgramFiles(x86)")
    $pf = [Environment]::GetEnvironmentVariable("ProgramFiles")
    $roots = @()

    $vsInstall = Find-VsInstallPath
    if ($vsInstall) {
        $roots += (Join-Path $vsInstall "VC\Tools\MSVC")
    }

    foreach ($base in @($pf86, $pf)) {
        if (-not $base) { continue }
        $vsRoot = Join-Path $base "Microsoft Visual Studio"
        foreach ($year in @("2022", "2019", "2017")) {
            foreach ($edition in @("BuildTools", "Community", "Professional", "Enterprise")) {
                $roots += (Join-Path $vsRoot ($year + "\" + $edition + "\VC\Tools\MSVC"))
            }
        }
    }

    foreach ($vcRoot in $roots) {
        if (-not (Test-Path -LiteralPath $vcRoot -PathType Container)) { continue }
        $versions = @(Get-ChildItem -LiteralPath $vcRoot -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending)
        foreach ($version in $versions) {
            foreach ($relative in @("bin\Hostx64\x64\cl.exe", "bin\Hostx86\x64\cl.exe", "bin\Hostarm64\arm64\cl.exe")) {
                $candidate = Join-Path $version.FullName $relative
                if (Test-Path -LiteralPath $candidate -PathType Leaf) {
                    return $candidate
                }
            }
        }
    }
    return $null
}

function Test-WindowsSdk {
    $pf86 = [Environment]::GetEnvironmentVariable("ProgramFiles(x86)")
    $pf = [Environment]::GetEnvironmentVariable("ProgramFiles")
    foreach ($base in @($pf86, $pf)) {
        if (-not $base) { continue }
        $kits = Join-Path $base "Windows Kits"
        if (-not (Test-Path -LiteralPath $kits -PathType Container)) { continue }
        $include10 = Join-Path (Join-Path $kits "10") "Include"
        if (-not (Test-Path -LiteralPath $include10 -PathType Container)) { continue }
        $versions = @(Get-ChildItem -LiteralPath $include10 -Directory -ErrorAction SilentlyContinue)
        if ($versions.Count -gt 0) { return $true }
    }
    return $false
}

function Test-MsvcAvailable {
    $cl = Find-ClExe
    $sdk = Test-WindowsSdk
    $available = $false
    if ($cl -and $sdk) { $available = $true }
    return @{
        Available = $available
        Cl = $cl
        Sdk = $sdk
    }
}

function Find-GnuGcc {
    foreach ($name in @("gcc.exe", "x86_64-w64-mingw32-gcc.exe", "cc.exe")) {
        $candidate = Get-CommandPath $name
        if ($candidate) {
            try {
                $null = & $candidate --version
                if ($LASTEXITCODE -eq 0) { return $candidate }
            } catch {
                continue
            }
        }
    }

    $dirs = @(
        "C:\msys64\mingw64\bin",
        "C:\msys64\ucrt64\bin",
        "C:\msys64\clang64\bin",
        "C:\mingw64\bin"
    )
    $pf = [Environment]::GetEnvironmentVariable("ProgramFiles")
    if ($pf) {
        $dirs += (Join-Path $pf "mingw64\bin")
    }

    foreach ($dir in $dirs) {
        if (-not (Test-Path -LiteralPath $dir -PathType Container)) { continue }
        foreach ($name in @("gcc.exe", "x86_64-w64-mingw32-gcc.exe")) {
            $candidate = Join-Path $dir $name
            if (-not (Test-Path -LiteralPath $candidate -PathType Leaf)) { continue }
            try {
                $null = & $candidate --version
                if ($LASTEXITCODE -eq 0) {
                    $env:Path = $dir + ";" + $env:Path
                    return $candidate
                }
            } catch {
                continue
            }
        }
    }
    return $null
}

$ScriptPath = $MyInvocation.MyCommand.Path
$RepoRoot = [System.IO.Path]::GetFullPath((Split-Path -Parent $ScriptPath))
$LauncherDir = Join-Path $RepoRoot "launcher"
$ModDir = Join-Path $RepoRoot "minecraft-mod"
$DistDir = Join-Path $RepoRoot "dist"

Write-Host "=== Rosty Client bootstrap build (Windows) ==="

if ($Help) {
    Write-Usage
    exit $ExitOk
}

# --- OS / architecture check -------------------------------------------------
if ([System.Environment]::OSVersion.Platform -ne [System.PlatformID]::Win32NT) {
    Fail $ExitUnsupported "Unsupported OS. compile.ps1 targets Windows; use compile.sh on Linux."
}

$procArch = [Environment]::GetEnvironmentVariable("PROCESSOR_ARCHITECTURE")
$procArchWow = [Environment]::GetEnvironmentVariable("PROCESSOR_ARCHITEW6432")
if ($procArchWow) { $procArch = $procArchWow }
if (-not $procArch) {
    Fail $ExitUnsupported "Could not determine CPU architecture (PROCESSOR_ARCHITECTURE is unset)."
}

$Arch = ""
switch ($procArch.ToUpperInvariant()) {
    "AMD64" { $Arch = "x86_64" }
    "ARM64" { $Arch = "arm64" }
    default {
        Fail $ExitUnsupported ("Unsupported CPU architecture '" + $procArch + "'. Supported: x86_64 (AMD64), arm64.")
    }
}
Write-Host ("Host: Windows " + $Arch + " (" + $procArch + ")")

if (-not (Test-Path -LiteralPath (Join-Path $LauncherDir "Cargo.toml") -PathType Leaf)) {
    Fail $ExitUnsupported "launcher\Cargo.toml not found; run compile.ps1 from the Rosty Client repository root."
}
if (-not (Test-Path -LiteralPath (Join-Path $ModDir "gradlew.bat") -PathType Leaf)) {
    Fail $ExitUnsupported "minecraft-mod\gradlew.bat not found; run compile.ps1 from the Rosty Client repository root."
}

$userProfile = [Environment]::GetEnvironmentVariable("USERPROFILE")
if (-not $userProfile) {
    Fail $ExitUnsupported "USERPROFILE is not set; cannot locate the default Rust cargo directory."
}
$CargoBin = Join-Path $userProfile ".cargo\bin"

# --- Rust toolchain ----------------------------------------------------------
if (-not (Test-RustToolchain) -and (Test-Path -LiteralPath (Join-Path $CargoBin "cargo.exe") -PathType Leaf)) {
    $env:Path = $CargoBin + ";" + $env:Path
}

if (Test-RustToolchain) {
    $cargoVer = (& cargo --version | Out-String).Trim()
    $rustcVer = (& rustc --version | Out-String).Trim()
    Write-Host ("Rust: reusing existing toolchain (" + $cargoVer + ", " + $rustcVer + ")")
} else {
    Install-Rust
}

# --- Linker / Windows toolchain ---------------------------------------------
$rustcHost = ""
try {
    $rustcInfo = (& rustc -vV | Out-String)
    if ($rustcInfo -match '(?m)^host:\s*(\S+)') {
        $rustcHost = $Matches[1]
    }
} catch {
    $rustcHost = ""
}

$msvc = Test-MsvcAvailable
$CargoTargetArgs = @()
$TargetSubdir = ""

# Windows builds use a dedicated target dir so they never collide with a Linux
# build sharing this same directory (e.g. WSL /mnt/c). This avoids the mixed
# '/'+'\' fingerprint paths and the temp-dir "os error 2" failures.
$WinTargetDir = Join-Path $LauncherDir "target-win"
$env:CARGO_TARGET_DIR = $WinTargetDir

if ($msvc.Available -and ($rustcHost -notlike "*windows-gnu")) {
    Write-Host ("Toolchain: MSVC (cl.exe: " + $msvc.Cl + "; Windows SDK: found)")
} else {
    if ($rustcHost -like "*windows-gnu") {
        Write-Host "Using existing GNU Rust host toolchain."
    } else {
        Write-Host "MSVC toolchain not fully detected (cl.exe / Windows SDK); falling back to GNU."
        if ($Arch -ne "x86_64") {
            Fail $ExitUnsupported "MSVC/Windows SDK not found and GNU fallback is only supported on x86_64 Windows. Install Visual Studio Build Tools from https://visualstudio.microsoft.com/visual-cpp-build-tools/ with the 'Desktop development with C++' workload."
        }
        $rustupCmd = Get-CommandPath "rustup.exe"
        if (-not $rustupCmd) { $rustupCmd = Get-CommandPath "rustup" }
        if (-not $rustupCmd) {
            Fail $ExitUnsupported "MSVC/Windows SDK not found and rustup is unavailable to add the GNU target. Install Visual Studio Build Tools from https://visualstudio.microsoft.com/visual-cpp-build-tools/ with the 'Desktop development with C++' workload."
        }
        & $rustupCmd target add x86_64-pc-windows-gnu
        if ($LASTEXITCODE -ne 0) {
            Fail $ExitNetwork "Failed to add Rust target x86_64-pc-windows-gnu via rustup (network/toolchain failure)."
        }
        $CargoTargetArgs = @("--target", "x86_64-pc-windows-gnu")
        $TargetSubdir = "x86_64-pc-windows-gnu"
    }

    $gcc = Find-GnuGcc
    if (-not $gcc) {
        Write-Host "ERROR: No working linker or GNU toolchain is available." -ForegroundColor Red
        Write-Host "MSVC (cl.exe) and/or the Windows SDK were not detected, and no GNU gcc.exe (MinGW-w64) was found."
        Write-Host "Install one of the following:"
        Write-Host "  1. Visual Studio Build Tools: https://visualstudio.microsoft.com/visual-cpp-build-tools/"
        Write-Host "     Select the 'Desktop development with C++' workload (includes MSVC and the Windows SDK)."
        Write-Host "  2. MinGW-w64 (gcc.exe) on PATH to use the GNU fallback toolchain."
        exit $ExitUnsupported
    }
    Write-Host ("Toolchain: GNU (" + $gcc + ")")
}

# --- JDK 21 check ------------------------------------------------------------
$jdk = Find-Jdk21
if (-not $jdk.Success) {
    Write-Host "ERROR: JDK 21 is required to build the Java mods." -ForegroundColor Red
    Write-Host ("Detected: " + $jdk.Version)
    Write-Host "Install JDK 21 and ensure java/javac 21 are on PATH (or set JAVA_HOME to the JDK 21):"
    Write-Host "  winget install --id EclipseAdoptium.Temurin.21.JDK"
    Write-Host "  Or download from https://adoptium.net/temurin/releases/?version=21"
    exit $ExitMissingPrereq
}
$env:JAVA_HOME = $jdk.Home
$env:Path = (Join-Path $jdk.Home "bin") + ";" + $env:Path
Write-Host ("JDK: using " + $jdk.Home + " (" + $jdk.Version + ")")

# --- Clean (stale cross-OS artifacts) ----------------------------------------
if ($CleanMode) {
    Write-Step "Cleaning launcher target dirs"
    foreach ($dir in @($WinTargetDir, (Join-Path $LauncherDir "target"))) {
        if (Test-Path -LiteralPath $dir -PathType Container) {
            Remove-Item -LiteralPath $dir -Recurse -Force
        }
    }
}

# --- Tests (before build) ----------------------------------------------------
if ($RunTests) {
    Write-Step "Running tests (cargo test --workspace + Gradle :common:test)"
    Push-Location $LauncherDir
    try {
        $cargoTestArgs = @("test", "--workspace") + $CargoTargetArgs
        & cargo @cargoTestArgs
        if ($LASTEXITCODE -ne 0) {
            Fail $ExitBuildFail "Rust tests failed (cargo test --workspace)."
        }
    } finally {
        Pop-Location
    }

    Push-Location $ModDir
    try {
        $gradlew = Join-Path $ModDir "gradlew.bat"
        & $gradlew ":common:test" "--console=plain"
        if ($LASTEXITCODE -ne 0) {
            Fail $ExitBuildFail "Java tests failed (Gradle :common:test)."
        }
    } finally {
        Pop-Location
    }
}

# --- Rust launcher -----------------------------------------------------------
if ($DebugMode) {
    $ProfileDir = "debug"
    $BuildProfileArgs = @()
} else {
    $ProfileDir = "release"
    $BuildProfileArgs = @("--release")
}

Write-Step "Building Rust launcher ($ProfileDir)"
Push-Location $LauncherDir
try {
    $cargoBuildArgs = @("build") + $BuildProfileArgs + $CargoTargetArgs
    & cargo @cargoBuildArgs
    if ($LASTEXITCODE -ne 0) {
        Fail $ExitBuildFail "Rust launcher build failed."
    }
} finally {
    Pop-Location
}

$TargetBase = $WinTargetDir
if ($TargetSubdir) {
    $TargetBase = Join-Path $TargetBase $TargetSubdir
}
$LauncherBuilt = Join-Path (Join-Path $TargetBase $ProfileDir) "rosty.exe"
if (-not (Test-Path -LiteralPath $LauncherBuilt -PathType Leaf)) {
    Fail $ExitBuildFail ("Expected launcher binary not found at " + $LauncherBuilt)
}

# --- Java mods ---------------------------------------------------------------
Write-Step "Building Java mods (fabric, forge, neoforge)"
Push-Location $ModDir
try {
    $gradlew = Join-Path $ModDir "gradlew.bat"
    if ($DebugMode) {
        Write-Host "Debug mode: Gradle has no separate debug variant; building the mod jars with assemble."
        $gradleArgs = @(":fabric:assemble", ":forge:assemble", ":neoforge:assemble", "--console=plain")
    } else {
        $gradleArgs = @(":fabric:build", ":forge:build", ":neoforge:build", "--console=plain")
    }
    & $gradlew @gradleArgs
    if ($LASTEXITCODE -ne 0) {
        Fail $ExitBuildFail "Gradle mod build failed."
    }
} finally {
    Pop-Location
}

# --- Collect artifacts -------------------------------------------------------
Write-Step "Collecting artifacts into $DistDir"
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
Get-ChildItem -LiteralPath $DistDir -Filter "rosty-*.jar" -File -ErrorAction SilentlyContinue | Remove-Item -Force
foreach ($stale in @("rosty", "rosty.exe")) {
    $stalePath = Join-Path $DistDir $stale
    if (Test-Path -LiteralPath $stalePath -PathType Leaf) {
        Remove-Item -LiteralPath $stalePath -Force
    }
}

$LauncherDest = Join-Path $DistDir "rosty.exe"
Copy-Item -LiteralPath $LauncherBuilt -Destination $LauncherDest -Force
Write-Host ("  launcher -> " + $LauncherDest)

foreach ($loader in @("fabric", "forge", "neoforge")) {
    $loaderDir = Join-Path $ModDir $loader
    $libsDir = Join-Path (Join-Path $loaderDir "build") "libs"
    if (-not (Test-Path -LiteralPath $libsDir -PathType Container)) {
        Fail $ExitBuildFail ("Mod libs directory missing for " + $loader + ": " + $libsDir)
    }
    $jars = @(Get-ChildItem -LiteralPath $libsDir -Filter "*.jar" -File -ErrorAction SilentlyContinue)
    if ($jars.Count -eq 0) {
        Fail $ExitBuildFail ("No mod jars found for " + $loader + " in " + $libsDir)
    }
    foreach ($jar in $jars) {
        $dest = Join-Path $DistDir $jar.Name
        Copy-Item -LiteralPath $jar.FullName -Destination $dest -Force
        Write-Host ("  mod -> " + $dest)
    }
}

Write-Step "Build complete"
$absoluteLauncher = (Resolve-Path -LiteralPath $LauncherDest).Path
Write-Host ("Launcher binary: " + $absoluteLauncher)
Write-Host ("Artifacts directory: " + $DistDir)
exit $ExitOk
