[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Root,
    [ValidateSet('reference','probes')][string]$Mode='reference'
)
$ErrorActionPreference='Stop'
$Root=(Resolve-Path -LiteralPath $Root).Path
if(Get-Process rez-engine -ErrorAction SilentlyContinue){throw 'Close the game before changing shader trials.'}
$base=Join-Path $Root 'shader-replace-amd'
if(!(Test-Path -LiteralPath $base -PathType Container)){throw 'Select a REZ package folder containing shader-replace-amd.'}
if(!(Test-Path -LiteralPath (Join-Path $Root 'PLAY.cmd') -PathType Leaf)){throw 'The REZ package must contain PLAY.cmd.'}
$overlay=Join-Path $PSScriptRoot $Mode
if(!(Test-Path -LiteralPath $overlay -PathType Container)){throw 'Keep this script beside the reference and probes folders from the trial artifact.'}
$files=@(Get-ChildItem -LiteralPath $overlay -Filter *.dxil -Recurse)
if(!$files.Count){throw 'The selected shader overlay has no compiled DXIL files.'}
$trial=Join-Path $Root ('perf-trials/probe-bins-'+$Mode+'-'+[guid]::NewGuid().ToString('N'))
if($trial.Length -gt 260 -or $trial -match '[^\x20-\x7e]'){throw 'REZ accepts shader override paths only as printable ASCII up to 260 characters. Use a short ASCII package path.'}
New-Item -ItemType Directory -Force (Split-Path -Parent $trial) | Out-Null
Copy-Item -LiteralPath $base -Destination $trial -Recurse
foreach($file in $files){
    $relative=$file.FullName.Substring($overlay.Length).TrimStart('\','/')
    $destination=Join-Path $trial $relative
    New-Item -ItemType Directory -Force (Split-Path -Parent $destination) | Out-Null
    Copy-Item -LiteralPath $file.FullName -Destination $destination -Force
}
$previous=$env:REZ_SHADER_REPLACE
try{
    $env:REZ_SHADER_REPLACE=$trial
    Write-Output "Probe histogram trial: $Mode ($trial)"
    & (Join-Path $Root 'PLAY.cmd')
}finally{$env:REZ_SHADER_REPLACE=$previous}
