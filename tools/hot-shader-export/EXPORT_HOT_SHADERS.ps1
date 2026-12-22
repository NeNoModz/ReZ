[CmdletBinding()]
param([string]$CacheDirectory)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
if(Get-Process rez-engine,game_scarlett_master -ErrorAction SilentlyContinue){throw 'Close the game before exporting its shader cache.'}
$relative='pipelines/created-shaders.bin'
if(!$CacheDirectory){
    $private=Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'ReZ'
    $note=Join-Path $private 'launcher-cache-dir.txt'
    $choices=@(
        if(Test-Path -LiteralPath $note -PathType Leaf){
            $chosen=([string](Get-Content -LiteralPath $note -Raw)).Trim()
            if($chosen -and (Split-Path $chosen -Leaf) -eq 'rez-cache'){ $chosen }
        }
        Join-Path $private 'rez-cache'
        Join-Path (Split-Path $PSScriptRoot -Parent) 'rez-cache'
    )
    foreach($folder in $choices){
        if(Test-Path -LiteralPath (Join-Path $folder $relative) -PathType Leaf){
            $CacheDirectory=$folder
            break
        }
    }
}
if(!$CacheDirectory){
    throw 'Cache not found. Drag the rez-cache folder onto EXPORT_HOT_SHADERS.cmd.'
}
$journal=Join-Path $CacheDirectory $relative
if(!(Test-Path -LiteralPath $journal -PathType Leaf)){
    throw "Missing $journal. Drag the rez-cache folder onto EXPORT_HOT_SHADERS.cmd."
}
Write-Host "Reading $journal"
$name='REZ-Hot-Shaders-'+[guid]::NewGuid().ToString('N')
$out=Join-Path $PSScriptRoot $name
$zip=$out+'.zip'
& (Join-Path $PSScriptRoot 'rez-hot-shader-export.exe') --source $journal --out $out
if($LASTEXITCODE -ne 0){throw 'Shader export failed. See the message above.'}
Compress-Archive -LiteralPath $out -DestinationPath $zip
Write-Host "Ready to attach here: $zip" -ForegroundColor Green
Write-Host 'Only the selected shader containers and their manifest are included. No upload is performed automatically.'
