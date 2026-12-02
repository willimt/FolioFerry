[CmdletBinding()]
param([switch]$Offline)

$ErrorActionPreference = 'Stop'
& (Join-Path $PSScriptRoot 'build-portable.ps1') -Offline:$Offline
& (Join-Path $PSScriptRoot 'build-installer.ps1')
