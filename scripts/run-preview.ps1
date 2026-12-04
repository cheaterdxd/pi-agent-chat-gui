param([switch]$Rebuild)
$ErrorActionPreference = 'Stop'
& "$PSScriptRoot\run.ps1" -Rebuild:$Rebuild -Demo
