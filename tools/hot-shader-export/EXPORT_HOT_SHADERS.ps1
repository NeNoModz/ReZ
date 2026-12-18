[CmdletBinding()]
param([string]$CacheDirectory)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
if(Get-Process rez-engine,game_scarlett_master -ErrorAction SilentlyContinue){throw 'Close the game before exporting its shader cache.'}
if(!$CacheDirectory){
    $private=Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'ReZ'
    $CacheDirectory=Join-Path $private 'rez-cache'
    $note=Join-Path $private 'launcher-cache-dir.txt'
    if(Test-Path -LiteralPath $note -PathType Leaf){
        $chosen=(Get-Content -LiteralPath $note -Raw).Trim()
        if($chosen){$CacheDirectory=$chosen}
    }
}
$journal=Join-Path $CacheDirectory 'pipelines/created-shaders.bin'
if(!(Test-Path -LiteralPath $journal -PathType Leaf)){
    throw "Shader cache not found at $journal. Run this script with -CacheDirectory followed by your renderer's rez-cache folder."
}
$name='REZ-Hot-Shaders-'+[guid]::NewGuid().ToString('N')
$out=Join-Path $PSScriptRoot $name
$zip=$out+'.zip'
& (Join-Path $PSScriptRoot 'rez-hot-shader-export.exe') --source $journal --out $out
if($LASTEXITCODE -ne 0){throw 'Shader export failed. See the message above.'}
Compress-Archive -LiteralPath $out -DestinationPath $zip
Write-Host "Ready to attach here: $zip" -ForegroundColor Green
Write-Host 'Only the selected shader containers and their manifest are included. No upload is performed automatically.'
