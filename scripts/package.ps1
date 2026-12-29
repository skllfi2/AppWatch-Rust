#!/usr/bin/env pwsh
# scripts/package.ps1 - Package AppWatch as a rune bundle with MSIX installer.
# Wave 5: T-038 - packaging script for distribution using `rune bundle`.
#
# Creates a release-ready package of AppWatch using rune bundle.
# Supports the Windows self-extracting installer (win-setup), portable ZIP
# and MSIX. Packages are built unsigned (sign with scripts/sign.ps1 + a PFX
# when a certificate is available).
# Output: dist/appwatch-ui-windows-x86_64-setup.exe,
#         dist/appwatch-ui-windows-x86_64.zip,
#         dist/appwatch-ui-windows-x86_64.msix

param(
    [string]$Configuration = "Release",
    [string]$Version = "",
    [string]$OutputDir = "dist",
    [string]$BundleFormat = "msix,win-zip,win-setup",
    [switch]$SkipSign,
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$RootDir = Resolve-Path (Join-Path $ScriptDir "..")
$RustDir = Join-Path $RootDir "rust"
$DistDir = Join-Path $RootDir $OutputDir
$BundleName = "appwatch-$Version"

# Resolve version from Cargo.toml if not provided.
if ([string]::IsNullOrEmpty($Version)) {
    # NOTE: nested Join-Path — the 3-argument form is PowerShell 7+ only.
    $cargoContent = Get-Content -Raw (Join-Path (Join-Path $RustDir "appwatch-ui") "Cargo.toml")
    $match = [regex]::Match($cargoContent, '^version = "([^"]+)"', 'Multiline')
    if ($match.Success) {
        $Version = $match.Groups[1].Value
    }
    $BundleName = "appwatch-$Version"
}

Write-Host "=== AppWatch Packaging Script (rune bundle) ===" -ForegroundColor Cyan
Write-Host "Version: $Version"
Write-Host "Configuration: $Configuration"
Write-Host "Bundle format: $BundleFormat"
Write-Host "Output: $DistDir"

# 1. Check rune CLI availability
Write-Host "`n[1/5] Checking rune CLI..." -ForegroundColor Yellow
$runeCmd = Get-Command "rune" -ErrorAction SilentlyContinue
if (-not $runeCmd) {
    Write-Host "rune CLI not found. Installing from git..." -ForegroundColor Yellow
    & cargo install --git https://github.com/anomalyco/rune --branch dev rune-cli --force
    if ($LASTEXITCODE -ne 0) { throw "Failed to install rune-cli!" }
}
& rune --list | Select-String "bundle" | Out-Null
if ($LASTEXITCODE -ne 0) { throw "rune bundle command not available!" }

# 1b. Ensure makeappx (Windows SDK) is reachable - the MSIX format needs it.
#     It ships with the SDK but is typically NOT on PATH; auto-detect the
#     newest x64 build under Windows Kits and prepend it to PATH.
if (-not (Get-Command "makeappx" -ErrorAction SilentlyContinue)) {
    $kitsBin = "C:\Program Files (x86)\Windows Kits\10\bin"
    if (Test-Path $kitsBin) {
        $candidate = Get-ChildItem $kitsBin -Recurse -Filter makeappx.exe -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match "\\x64\\" } |
            Sort-Object FullName -Descending |
            Select-Object -First 1
        if ($candidate) {
            $env:Path = "$($candidate.DirectoryName);$env:Path"
            Write-Host "makeappx added to PATH: $($candidate.FullName)" -ForegroundColor Yellow
        }
    }
}
if (-not (Get-Command "makeappx" -ErrorAction SilentlyContinue)) {
    Write-Host "WARNING: makeappx not found - MSIX packaging will fail. Install the Windows SDK." -ForegroundColor Red
}

# 2. Build the release binary
if (-not $SkipBuild) {
    Write-Host "`n[2/5] Building release binary..." -ForegroundColor Yellow
    # NOTE: the workspace manifest is the ROOT Cargo.toml (members live under
    # rust/); rust/Cargo.toml does not exist - an earlier version of this
    # script pointed here and failed.
    & cargo build --release --manifest-path (Join-Path $RootDir "Cargo.toml") -p appwatch-ui
    if ($LASTEXITCODE -ne 0) { throw "Build failed!" }
}

# 3. Create output directory
Write-Host "`n[3/5] Creating output directory..." -ForegroundColor Yellow
New-Item -ItemType Directory -Path $DistDir -Force | Out-Null

# 4. Run rune bundle
Write-Host "`n[4/5] Running rune bundle..." -ForegroundColor Yellow
$bundleArgs = @(
    "bundle",
    "--manifest-path", (Join-Path $RootDir "Cargo.toml"),
    "--package", "appwatch-ui",
    "--bin", "appwatch-ui",
    "--out-dir", $DistDir,
    "--format", $BundleFormat,
    "--name", "AppWatch",
    "--id", "com.appwatch.desktop",
    "--version", $Version,
    # MSIX Identity Publisher must be a distinguished name (rune bundle
    # --publisher <dn>, e.g. "CN=Example Corp"); a bare name fails
    # makeappx manifest validation (error C00CE169).
    "--publisher", "CN=AppWatch",
    "--shortcut-basename", "AppWatch"
)

# Add icon if exists. NOTE: MSIX Logo assets must be PNG/JPG (makeappx
# pattern validation rejects .ico) — use assets/appwatch.png (300x300,
# the C# original's Square150x150Logo). The .ico is kept for future PE
# resource embedding.
$iconPath = Join-Path $RootDir "assets\appwatch.png"
if (Test-Path $iconPath) {
    $bundleArgs += @("--icon", $iconPath)
}

Write-Host "Running: rune $($bundleArgs -join ' ')" -ForegroundColor Gray
& rune @bundleArgs
if ($LASTEXITCODE -ne 0) { throw "rune bundle failed!" }

# 5. Sign if requested
if (-not $SkipSign) {
    Write-Host "`n[5/5] Code signing..." -ForegroundColor Yellow
    $pfxPath = Join-Path $RootDir "assets\code-sign.pfx"
    if (Test-Path $pfxPath) {
        $signEnv = @{
            WINDOWS_SIGN_TOOL = "signtool"
            WINDOWS_SIGN_PFX = $pfxPath
            WINDOWS_SIGN_PFX_PASS = $env:CODE_SIGN_PASSWORD
            WINDOWS_SIGN_TIMESTAMP_URL = "http://timestamp.digicert.com"
        }
        & rune bundle --manifest-path (Join-Path $RootDir "Cargo.toml") --package appwatch-ui --bin appwatch-ui --out-dir $DistDir --format $BundleFormat --sign @bundleArgs
        if ($LASTEXITCODE -ne 0) { throw "Signing failed!" }
    } else {
        Write-Host "No code-sign.pfx found - skipping signing." -ForegroundColor Yellow
    }
} else {
    Write-Host "`n[5/5] Skipping code signing (-SkipSign)." -ForegroundColor Yellow
}

# Bare executable asset for the dev-copy self-update path (rename-swap);
# releases pair it with the *setup*.exe installer asset (pattern: Zapret GUI).
$bareExe = Join-Path $RootDir "target\$Configuration\appwatch-ui.exe"
if (Test-Path $bareExe) {
    Copy-Item $bareExe (Join-Path $DistDir "appwatch-ui.exe") -Force
    Write-Host "Copied bare executable -> $DistDir\appwatch-ui.exe"
} else {
    Write-Host "WARNING: bare exe not found at $bareExe - run 'cargo build --release' first" -ForegroundColor Yellow
}

Write-Host "`n=== Package complete ===" -ForegroundColor Green
Get-ChildItem -Path $DistDir | Where-Object { $_.Extension -in @(".msix", ".zip", ".exe") } | ForEach-Object {
    Write-Host "  $($_.Name) - $([math]::Round($_.Length / 1MB, 2)) MB" -ForegroundColor Cyan
}