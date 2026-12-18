[CmdletBinding()]
param([ValidateSet('core','packed','fused','triangle','vector','probes','all')][string]$Mode='core', [switch]$ResolveOnly)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
# This file runs on the Windows PowerShell already included with Windows.
$candidates=@()
$found=Get-Command pwsh.exe -CommandType Application -ErrorAction SilentlyContinue
if($found){$candidates+=@($found | ForEach-Object { $_.Source })}
foreach($base in @($env:ProgramW6432,$env:ProgramFiles)){
    if($base){$candidates+=Join-Path $base 'PowerShell\7\pwsh.exe'}
}
if($env:LOCALAPPDATA){
    $candidates+=Join-Path $env:LOCALAPPDATA 'Microsoft\WindowsApps\pwsh.exe'
    $candidates+=Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Links\pwsh.exe'
    # The native launcher can provision PowerShell privately without
    # adding it to PATH or installing it system-wide.
    $portable=Join-Path $env:LOCALAPPDATA 'ReZ\launcher'
    foreach($dir in Get-ChildItem -LiteralPath $portable -Directory -Filter 'PowerShell-*-win-x64' -ErrorAction SilentlyContinue){
        $candidates+=Join-Path $dir.FullName 'pwsh.exe'
    }
}
$pwsh=$null
foreach($candidate in $candidates | Select-Object -Unique){
    if(!(Test-Path -LiteralPath $candidate -PathType Leaf)){continue}
    & $candidate -NoLogo -NoProfile -Command 'exit [int]($PSVersionTable.PSVersion.Major -lt 7)'
    if($LASTEXITCODE -eq 0){$pwsh=$candidate;break}
}
if(!$pwsh){
    Write-Host 'PowerShell 7 is required by the REZ test and play scripts.' -ForegroundColor Yellow
    Write-Host 'Install it from Command Prompt with:'
    Write-Host 'winget install --id Microsoft.PowerShell --source winget'
    Write-Host 'Then close the terminal completely and try this test button again.'
    Write-Host 'Manual installer: https://learn.microsoft.com/powershell/scripting/install/install-powershell-on-windows'
    exit 1
}
if($ResolveOnly){Write-Output "BOOTSTRAP_PWSH7_FOUND=$pwsh";exit 0}
$oldPath=$env:PATH
$code=1
try{
    # The existing PLAY.cmd also invokes pwsh by name. Pass the discovered
    # installation to children even when Explorer still has an old PATH.
    $env:PATH=(Split-Path -Parent $pwsh)+';'+$oldPath
    & $pwsh -NoLogo -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'START_TEST.ps1') -Mode $Mode
    $code=$LASTEXITCODE
}finally{$env:PATH=$oldPath}
exit $code
