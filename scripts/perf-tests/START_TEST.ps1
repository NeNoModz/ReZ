[CmdletBinding()]
param([ValidateSet('core','packed','fused','triangle','vector','probes','all')][string]$Mode='core', [switch]$ValidateOnly)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$root=Split-Path -Parent $PSScriptRoot
$manifestPath=Join-Path $PSScriptRoot 'manifest.json'
$manifest=Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
$fingerprint=(Get-FileHash -LiteralPath $manifestPath -Algorithm SHA256).Hash.ToLowerInvariant().Substring(0,16)
foreach($item in $manifest.files){
    $file=Join-Path $root $item.path
    if(!(Test-Path -LiteralPath $file -PathType Leaf)){throw "Incomplete update: $($item.path) is missing."}
    if((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant() -ne $item.sha256){throw "Update checksum mismatch: $($item.path). Extract the complete update again."}
}
if($ValidateOnly){Write-Output "COMBINED_PACK_VALIDATED files=$($manifest.files.Count) engine=$($manifest.engineSha256)"; return}
if(Get-Process rez-engine,game_scarlett_master -ErrorAction SilentlyContinue){throw 'Close the game before starting another test.'}
foreach($name in 'scripts/PLAY_AMD.ps1','scripts/ENV_AMD.ps1','scripts/engine-switches.txt'){
    if(!(Test-Path -LiteralPath (Join-Path $root $name) -PathType Leaf)){throw 'Extract this update into a copy of your existing REZ package, beside PLAY.cmd.'}
}
# Preserve the installed launcher's accepted switches, adding only the new ones.
$list=Join-Path $root 'scripts/engine-switches.txt'
$names=@(Get-Content -LiteralPath $list)+@('REZ_RT_INSTANCE_LOOKUP','REZ_CARD_FUSED')
[IO.File]::WriteAllText($list,(($names | Where-Object { $_ } | Sort-Object -Unique) -join "`r`n")+"`r`n")
$shaderMode=if($Mode -in 'core','packed','fused'){'core'}else{$Mode}
$trial=Join-Path $PSScriptRoot "shader-trials/$fingerprint/$shaderMode"
if($trial.Length -gt 260 -or $trial -match '[^\x20-\x7e]'){throw 'Use a short ASCII folder for the REZ test copy, such as C:\REZ-Test.'}
New-Item -ItemType Directory -Force $trial | Out-Null
# Copy only the audited pack manifest, so leftover shaders from older packages cannot enter the trial.
foreach($item in $manifest.files | Where-Object { $_.path.StartsWith('shader-replace-amd/') }){
    $relative=$item.path.Substring('shader-replace-amd/'.Length)
    $destination=Join-Path $trial $relative
    New-Item -ItemType Directory -Force (Split-Path -Parent $destination) | Out-Null
    Copy-Item -LiteralPath (Join-Path $root $item.path) -Destination $destination -Force
}
if($shaderMode -ne 'core'){
    $overlay=Join-Path $PSScriptRoot "overlays/$shaderMode"
    $files=@(Get-ChildItem -LiteralPath $overlay -Filter *.dxil -Recurse)
    if(!$files.Count){throw "The $shaderMode shader overlay is missing."}
    foreach($file in $files){
        $relative=$file.FullName.Substring($overlay.Length).TrimStart('\','/')
        $destination=Join-Path $trial $relative
        New-Item -ItemType Directory -Force (Split-Path -Parent $destination) | Out-Null
        Copy-Item -LiteralPath $file.FullName -Destination $destination -Force
    }
}
$settingsHelper=Join-Path $PSScriptRoot 'rez-test-settings.exe'
$helperArgs=@('--root',$root)
$configNote=Join-Path $PSScriptRoot 'launcher-config-path.txt'
if(Test-Path -LiteralPath $configNote -PathType Leaf){
    $chosenConfig=(Get-Content -LiteralPath $configNote -Raw).Trim()
    if($chosenConfig){$helperArgs+=@('--config',$chosenConfig)}
}
$json=& $settingsHelper @helperArgs | Out-String
if($LASTEXITCODE -ne 0){throw 'The saved launcher settings could not be read. See the preceding message.'}
$plan=$json | ConvertFrom-Json
$keys=@('REZ_SHADER_REPLACE','REZ_RT_INSTANCE_LOOKUP','REZ_CARD_FUSED','REZ_GPU_TIMING')+@($plan.remove_environment)+@($plan.environment | ForEach-Object { $_[0] })
$keys=@($keys | Sort-Object -Unique)
$previous=@{}
foreach($key in $keys){$previous[$key]=[Environment]::GetEnvironmentVariable($key,'Process')}
try{
    foreach($key in $plan.remove_environment){[Environment]::SetEnvironmentVariable($key,$null,'Process')}
    foreach($pair in $plan.environment){[Environment]::SetEnvironmentVariable($pair[0],$pair[1],'Process')}
    $env:REZ_SHADER_REPLACE=$trial
    $env:REZ_RT_INSTANCE_LOOKUP=if($Mode -in 'packed','all'){'hash'}else{'off'}
    $env:REZ_CARD_FUSED=if($Mode -in 'fused','all'){'1'}else{'0'}
    # This diagnostic switch disables in-flight work; compare normal gameplay in every mode.
    Remove-Item env:REZ_GPU_TIMING -ErrorAction SilentlyContinue
    Write-Output "REZ test: $Mode | engine $($manifest.engineCommit) | packed=$env:REZ_RT_INSTANCE_LOOKUP | fused=$env:REZ_CARD_FUSED"
    Write-Output "$($plan.summary) | config=$($plan.config_path)"
    foreach($warning in $plan.warnings){Write-Warning $warning}
    $hostShell=[string]$plan.shell
    $playArgs=@($plan.arguments | ForEach-Object { [string]$_ })
    Push-Location $root
    try{& $hostShell @playArgs}finally{Pop-Location}
    if($LASTEXITCODE -ne 0){throw "The game or play script exited with code $LASTEXITCODE. See the preceding message."}
}finally{
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$previous[$key],'Process')}
}
