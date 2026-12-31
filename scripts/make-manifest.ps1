#!/usr/bin/env pwsh
# scripts/make-manifest.ps1 - Generate the AppWatch self-update manifest (latest.json).
#
# Reads the bare executable (appwatch-ui.exe) and the setup.exe installer from
# the release artifacts directory, computes their SHA-256 digests, and writes
# latest.json (rune-update schema: 1) describing both targets:
#
#   windows-x86_64   -> bare .exe  (in-app RawBinary payload, --apply-update)
#   windows-x64-setup -> setup.exe (external-install fallback)
#
# The manifest is published as a GitHub Release asset named latest.json so the
# GitHubReleasesFeed (`releases/latest/download/latest.json`, zero rate limit)
# can serve it to all installed copies.
#
# Output: <OutputDir>/latest.json
#
# PowerShell 5.1 note: this file is pure ASCII (CP1251-safe). No em/en dashes,
# no curly quotes, no non-ASCII anywhere.

param(
    [string]$Configuration = "Release",
    [string]$Version = "",
    [string]$OutputDir = "dist",
    [string]$ReleaseNotes = "",
    [int]$Sequence = 0
)

$ErrorActionPreference = "Stop"
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Definition
$RootDir = Resolve-Path (Join-Path $ScriptDir "..")
$DistDir = Resolve-Path $OutputDir

# Resolve version from Cargo.toml if not provided (mirrors package.ps1).
if ([string]::IsNullOrEmpty($Version)) {
    $cargoContent = Get-Content -Raw (Join-Path (Join-Path $RootDir "rust" "appwatch-ui") "Cargo.toml")
    $match = [regex]::Match($cargoContent, '^version = "([^"]+)"', 'Multiline')
    if ($match.Success) {
        $Version = $match.Groups[1].Value
    }
}

# Sequence: explicit arg > GITHUB_RUN_NUMBER (CI) > 0 fallback.
if ($Sequence -le 0) {
    $envSeq = [int]::Parse($env:GITHUB_RUN_NUMBER)
    if ($envSeq -gt 0) { $Sequence = $envSeq }
}

$exeName   = "appwatch-ui.exe"
$setupName = "appwatch-ui-windows-x86_64-setup.exe"
$exePath   = Join-Path $DistDir $exeName
$setupPath = Join-Path $DistDir $setupName

if (-not (Test-Path $exePath)) {
    throw "Bare executable not found: $exePath (build the release first)"
}
if (-not (Test-Path $setupPath)) {
    throw "Setup installer not found: $setupPath (build the release first)"
}

function Get-Sha256Hex($path) {
    (Get-FileHash -Path $path -Algorithm SHA256).Hash.ToLower()
}

function Get-Size($path) {
    (Get-Item $path).Length
}

$exeSha = Get-Sha256Hex $exePath
$setupSha = Get-Sha256Hex $setupPath
$exeSize = Get-Size $exePath
$setupSize = Get-Size $setupPath

$baseUrl = "https://github.com/skllfi2/AppWatch-Rust/releases/download/v$Version"

$manifest = @{
    schema = 1
    app = "appwatch"
    artifact = "appwatch-ui"
    channel = "stable"
    sequence = $Sequence
    release = @{
        version = $Version
        notes = $ReleaseNotes
        targets = @{
            "windows-x86_64" = @{
                url = "$baseUrl/$exeName"
                size = $exeSize
                sha256 = $exeSha
            }
            "windows-x64-setup" = @{
                url = "$baseUrl/$setupName"
                size = $setupSize
                sha256 = $setupSha
            }
        }
    }
}

$json = $manifest | ConvertTo-Json -Depth 5
# Force ASCII output: ConvertTo-Json can emit non-ASCII as-is; escape everything
# above U+007F to keep the manifest 7-bit clean (PS 5.1 / CP1251 safe).
$ascii = [System.Text.RegularExpressions.Regex]::Replace($json, '[^\x00-\x7F]', {
    param($m)
    $c = [char]$m.Groups[0].Value
    '\u{0:X4}' -f [int]$c
})

$outPath = Join-Path $DistDir "latest.json"
[System.IO.File]::WriteAllText($outPath, $ascii, (New-Object System.Text.UTF8Encoding $false))

Write-Host "Wrote $outPath (sequence=$Sequence, version=$Version)" -ForegroundColor Green
Write-Host "  $exeName   : $exeSize bytes, sha256=$exeSha"
Write-Host "  $setupName : $setupSize bytes, sha256=$setupSha"
