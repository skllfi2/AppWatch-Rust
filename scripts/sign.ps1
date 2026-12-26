#!/usr/bin/env pwsh
# scripts/sign.ps1 — Authenticode code signing for AppWatch rune bundle.
# Wave 5: T-039 — code signing script.
#
# Signs AppWatch MSIX and ZIP packages with an Authenticode certificate.
# Requires a valid code signing certificate (pfx or certificate store).

param(
    [string]$InputPath,           # Directory or specific file to sign
    [string]$CertificateThumbprint,
    [string]$CertificatePath,     # .pfx file path (alternative to thumbprint)
    [string]$CertificatePassword, # Password for .pfx
    [string]$TimestampServer = "http://timestamp.digicert.com",
    [string]$Description = "AppWatch - Application Update Manager",
    [string]$DescriptionUrl = "https://github.com/yourorg/appwatch",
    [switch]$VerifyOnly,
    [switch]$UseRuneBundleSign   # Use `rune bundle --sign` instead of signtool directly
)

$ErrorActionPreference = "Stop"
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$RootDir = Resolve-Path (Join-Path $ScriptDir "..")
$DistDir = Join-Path $RootDir "dist"

# Determine input files
if (-not $InputPath) {
    $InputPath = $DistDir
}

if (-not (Test-Path $InputPath)) {
    throw "Input path not found: $InputPath"
}

# Collect files to sign
$filesToSign = @()
if (Test-Path $InputPath -PathType Container) {
    $filesToSign = Get-ChildItem -Path $InputPath -Include @("*.msix", ".zip", ".exe", ".dll") -Recurse
} else {
    $filesToSign = @(Get-Item $InputPath)
}

if ($filesToSign.Count -eq 0) {
    throw "No signable files found in: $InputPath"
}

Write-Host "=== AppWatch Authenticode Signing ===" -ForegroundColor Cyan
Write-Host "Files to sign: $($filesToSign.Count)"
$filesToSign | ForEach-Object { Write-Host "  $($_.Name)" -ForegroundColor Gray }

# 1. Sign each file
if (-not $VerifyOnly) {
    Write-Host "`n[1/2] Signing with Authenticode..." -ForegroundColor Yellow

    $signTool = Get-Command "signtool.exe" -ErrorAction SilentlyContinue
    if (-not $signTool) {
        throw "signtool.exe not found. Install Windows SDK or Visual Studio."
    }

    foreach ($file in $filesToSign) {
        Write-Host "`nSigning: $($file.Name)" -ForegroundColor Yellow

        $signArgs = @(
            "sign",
            "/f", $CertificatePath,
            "/p", $CertificatePassword,
            "/t", $TimestampServer,
            "/d", $Description,
            "/du", $DescriptionUrl,
            $file.FullName
        )

        if ($CertificateThumbprint) {
            $signArgs = @(
                "sign",
                "/sha1", $CertificateThumbprint,
                "/t", $TimestampServer,
                "/d", $Description,
                "/du", $DescriptionUrl,
                $file.FullName
            )
        }

        Write-Host "Running: signtool $($signArgs -join ' ')" -ForegroundColor Gray
        & $signTool @signArgs
        if ($LASTEXITCODE -ne 0) { throw "Signing failed for $($file.Name)!" }
        Write-Host "  Signed successfully." -ForegroundColor Green
    }
}

# 2. Verify all signatures
Write-Host "`n[2/2] Verifying signatures..." -ForegroundColor Yellow
$allVerified = $true
foreach ($file in $filesToSign) {
    Write-Host "Verifying: $($file.Name)" -ForegroundColor Gray
    & signtool.exe verify /pa /v $file.FullName 2>$null
    if ($LASTEXITCODE -ne 0) {
        Write-Host "  FAILED: $($file.Name)" -ForegroundColor Red
        $allVerified = $false
    } else {
        Write-Host "  OK" -ForegroundColor Green
    }
}

if (-not $allVerified) {
    throw "Signature verification failed for one or more files!"
}

Write-Host "`n=== All signatures verified successfully ===" -ForegroundColor Green