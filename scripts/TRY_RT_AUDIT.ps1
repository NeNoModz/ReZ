[CmdletBinding()]
param([Parameter(Mandatory)][string]$Root,[ValidateSet('original','baseline','candidate','scalar','vector')][string]$Mode='baseline')
$ErrorActionPreference='Stop'
$Root=(Resolve-Path -LiteralPath $Root).Path
if(Get-Process rez-engine -ErrorAction SilentlyContinue){throw 'Close the game before changing shader trials.'}
$base=Join-Path $Root 'shader-replace-amd'
if(!(Test-Path -LiteralPath $base -PathType Container)){throw 'Select a REZ package folder containing shader-replace-amd.'}
$overlay=Join-Path $PSScriptRoot $Mode
if(!(Test-Path -LiteralPath $overlay -PathType Container)){throw 'Keep this script beside the original, baseline and candidate folders from the audit artifact.'}
$trial=Join-Path $Root ('perf-trials/rt-'+$Mode+'-'+[guid]::NewGuid().ToString('N'))
if($trial.Length -gt 260 -or $trial -match '[^\x20-\x7e]'){throw 'REZ filters shader override paths to printable ASCII and 260 characters. Use a short ASCII package path for this trial.'}
New-Item -ItemType Directory -Force (Split-Path -Parent $trial) | Out-Null
Copy-Item -LiteralPath $base -Destination $trial -Recurse
foreach($file in Get-ChildItem -LiteralPath $overlay -Filter *.dxil -Recurse){
    $rel=$file.FullName.Substring($overlay.Length).TrimStart('\','/')
    $dest=Join-Path $trial $rel
    New-Item -ItemType Directory -Force (Split-Path -Parent $dest) | Out-Null
    Copy-Item -LiteralPath $file.FullName -Destination $dest -Force
}
$previous=$env:REZ_SHADER_REPLACE
try{
    $env:REZ_SHADER_REPLACE=$trial
    Write-Output "Shader trial: $Mode ($trial). Installed shaders and engine remain unchanged."
    & (Join-Path $Root 'PLAY.cmd')
}finally{$env:REZ_SHADER_REPLACE=$previous}
