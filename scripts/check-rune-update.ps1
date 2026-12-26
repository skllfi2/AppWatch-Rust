#!/usr/bin/env pwsh
# Check for Rune and OpenCode desktop updates
# Used by automation aut_2a95dbf3b001ntKd225oc0Uuks

$runeSha = (Invoke-RestMethod -Uri 'https://api.github.com/repos/anomalyco/rune/commits/dev' | Select-Object -First 1 -ExpandProperty sha).Substring(0, 8)
$ocSha = (Invoke-RestMethod -Uri 'https://api.github.com/repos/anomalyco/opencode/commits/dev' | Select-Object -First 1 -ExpandProperty sha).Substring(0, 8)
$runePinned = 'fe9b5cfd'

Write-Host "Rune: latest=$runeSha pinned=$runePinned"
Write-Host "OpenCode desktop: latest=$ocSha"

if ($runeSha -ne $runePinned) {
    Write-Host "WARNING: Rune update available!" -ForegroundColor Yellow
    exit 1
} else {
    Write-Host "Rune is up to date." -ForegroundColor Green
    exit 0
}