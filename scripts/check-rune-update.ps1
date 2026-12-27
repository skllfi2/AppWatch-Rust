#!/usr/bin/env pwsh
# Check for Rune and OpenCode desktop updates
# Used by automation aut_2a95dbf3b001ntKd225oc0Uuks

$runeSha = (Invoke-RestMethod -Uri 'https://api.github.com/repos/anomalyco/rune/commits/dev' | Select-Object -First 1 -ExpandProperty sha).Substring(0, 8)
$ocSha = (Invoke-RestMethod -Uri 'https://api.github.com/repos/anomalyco/opencode/commits/dev' | Select-Object -First 1 -ExpandProperty sha).Substring(0, 8)

# Pin is read from Cargo.toml (single source of truth). The previously
# hardcoded fe9b5cfd had drifted from the actual build pin.
$cargo = Get-Content "$PSScriptRoot/../Cargo.toml" -Raw
$runePinned = if ($cargo -match 'rev\s*=\s*"([0-9a-f]{40})"') { $Matches[1].Substring(0, 8) } else { 'UNKNOWN' }

Write-Host "Rune: latest=$runeSha pinned=$runePinned"
Write-Host "OpenCode desktop: latest=$ocSha"

if ($runeSha -ne $runePinned) {
    Write-Host "WARNING: Rune update available!" -ForegroundColor Yellow
    exit 1
} else {
    Write-Host "Rune is up to date." -ForegroundColor Green
    exit 0
}