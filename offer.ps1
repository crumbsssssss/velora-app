# Offers a finished version to the Velora on this computer: it shows a note with an Update button.
param([Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'
$from = Join-Path $PSScriptRoot "dist\$Version"
$to = Join-Path $env:USERPROFILE '.velora-canvas\next'
New-Item -ItemType Directory -Force $to | Out-Null
Copy-Item "$from\Velora-Canvas-Setup.exe" $to -Force
$words = ((Get-Content "$from\release-notes.md" -Encoding UTF8) | Where-Object { $_ -like '- *' }) -join "`n"
$about = @{ version = $Version; words = $words; sum = (Get-FileHash "$to\Velora-Canvas-Setup.exe").Hash.ToLower() } | ConvertTo-Json
[IO.File]::WriteAllText((Join-Path $to 'next.json'), $about)
