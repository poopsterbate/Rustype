#Requires -Version 5.1
param([switch]$Loader,[switch]$Sign,[string]$Source='poopsterbate/Rustype')
& "$PSScriptRoot\Package.ps1" -Build -Loader:$Loader -Sign:$Sign -Source $Source
