param([Parameter(Mandatory)][string]$SettingsExe)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$root=Join-Path ([IO.Path]::GetTempPath()) ('rez-test (A)&B-'+[guid]::NewGuid().ToString('N'))
$keys=@('REZ_SHADER_REPLACE','REZ_RT_INSTANCE_LOOKUP','REZ_CARD_FUSED','REZ_GPU_TIMING','REZ_FRAME_GENERATION','REZ_XESS_FG','REZ_F10_START','REZ_LAUNCHER_SWITCHES','REZ_COMMAND_PACK','REZ_CPU_RESOURCE_SET')
$saved=@{}
foreach($key in $keys){$saved[$key]=[Environment]::GetEnvironmentVariable($key,'Process')}
try{
    New-Item -ItemType Directory -Force "$root/perf-tests","$root/scripts","$root/shader-replace-amd" | Out-Null
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'START_TEST.ps1') -Destination "$root/perf-tests/START_TEST.ps1"
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'BOOTSTRAP.ps1') -Destination "$root/perf-tests/BOOTSTRAP.ps1"
    Copy-Item -LiteralPath $SettingsExe -Destination "$root/perf-tests/rez-test-settings.exe"
    [IO.File]::WriteAllText("$root/rez-engine.exe",'fixture-engine')
    [IO.File]::WriteAllText("$root/shader-replace-amd/base.dxil",'core')
    foreach($mode in 'triangle','vector','probes','all'){
        New-Item -ItemType Directory -Force "$root/perf-tests/overlays/$mode" | Out-Null
        [IO.File]::WriteAllText("$root/perf-tests/overlays/$mode/base.dxil",$mode)
    }
    Copy-Item -LiteralPath (Join-Path (Split-Path -Parent $PSScriptRoot) 'ENV_AMD.ps1') -Destination "$root/scripts/ENV_AMD.ps1"
    [IO.File]::WriteAllText("$root/scripts/engine-switches.txt","REZ_EXISTING_TEST_SWITCH`r`n")
    [IO.File]::WriteAllText("$root/PLAY.cmd",'@pwsh.exe -NoProfile -File "%~dp0capture.ps1"'+"`r`n")
    $capture=@'
# ENV_AMD.ps1 REZ_DATA_DIR REZ_F10_START REZ-PICTURE-MODES
param([string]$Executable,[string]$GameDirectory,[string]$PerformanceProfile,[int]$TextureRoomPercent,[int]$TextureTargetReserveMB,[switch]$NoConsole,[string]$Console,[switch]$SkipPreparation,[string]$Experiment,[string]$CacheDirectory,[string]$TextureProfile)
$ErrorActionPreference='Stop'
@{ packed=$env:REZ_RT_INSTANCE_LOOKUP; fused=$env:REZ_CARD_FUSED; timing=$env:REZ_GPU_TIMING; shader=[IO.File]::ReadAllText((Join-Path $env:REZ_SHADER_REPLACE 'base.dxil'));fg=$env:REZ_FRAME_GENERATION;xess=$env:REZ_XESS_FG;f10=$env:REZ_F10_START;switches=$env:REZ_LAUNCHER_SWITCHES;owned=$env:REZ_OWNED_ADDONS;game=$GameDirectory;exe=$Executable;kept=$env:REZ_KEPT_MIPS_MB;commandPack=$env:REZ_COMMAND_PACK;resourceSet=$env:REZ_CPU_RESOURCE_SET } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path (Split-Path -Parent $PSScriptRoot) 'captured.json')
'@
    [IO.File]::WriteAllText("$root/scripts/PLAY_AMD.ps1",$capture)
    New-Item -ItemType Directory -Force "$root/game" | Out-Null
    [IO.File]::WriteAllText("$root/game/game_scarlett_master.exe",'fixture')
    @{game_dir="$root/game";gpu_vendor='AMD';frame_generator='xess';hdr_off=$true;rt_chosen=$true;ray_tracing=$false;owned_addons=$true;own_picture='series-x';vram_manual=$true;texture_room=88;kept_mips_mb=512;stream_budget_mb=6000;inflate_cache_mb=512;experimental=@{REZ_COMMAND_PACK=$true;UNTRUSTED=$true};f10=@{resolution='2560x1440';upscaler='xess';upscaler_mode='balanced';motion_blur='off'}} | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath "$root/profile.json"
    [IO.File]::WriteAllText("$root/perf-tests/launcher-config-path.txt","$root/profile.json")
    $profileHash=(Get-FileHash -LiteralPath "$root/profile.json").Hash
    $files=@(Get-ChildItem -LiteralPath "$root/perf-tests","$root/shader-replace-amd" -File -Recurse | ForEach-Object {
        @{path=$_.FullName.Substring($root.Length+1).Replace('\','/');sha256=(Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()}
    })+@(@{path='rez-engine.exe';sha256=(Get-FileHash -LiteralPath "$root/rez-engine.exe" -Algorithm SHA256).Hash.ToLowerInvariant()})
    @{engineCommit='fixture';engineSha256=$files[-1].sha256;files=$files} | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath "$root/perf-tests/manifest.json"
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,'before','Process')}
    & "$root/perf-tests/START_TEST.ps1" -ValidateOnly
    foreach($mode in 'core','packed','fused','triangle','vector','probes','all'){
        if($mode -eq 'all'){
            $pathBefore=$env:PATH
            try{
                $env:PATH="$env:SystemRoot\System32;$env:SystemRoot"
                & "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "$root/perf-tests/BOOTSTRAP.ps1" -Mode $mode
                if($LASTEXITCODE){throw 'Windows PowerShell bootstrap failed without pwsh on PATH'}
            }finally{$env:PATH=$pathBefore}
        }else{& "$root/perf-tests/START_TEST.ps1" -Mode $mode}
        $got=Get-Content -LiteralPath "$root/captured.json" -Raw | ConvertFrom-Json
        $packed=if($mode -in 'packed','all'){'hash'}else{'off'}
        $fused=if($mode -in 'fused','all'){'1'}else{'0'}
        $shader=if($mode -in 'core','packed','fused'){'core'}else{$mode}
        if($got.packed -ne $packed -or $got.fused -ne $fused -or $got.shader -ne $shader -or $got.timing){throw "Wrong launch mode $mode"}
        if($got.fg -ne '2x' -or $got.xess -ne '2' -or $got.f10 -notmatch 'upscaler_mode=balanced' -or $got.switches -notmatch 'RESOLUTION=2560x1440' -or $got.switches -notmatch 'HDR=0' -or $got.owned -ne '1' -or $got.kept -ne '512'){throw "Launcher settings lost in ${mode}: $($got | ConvertTo-Json -Compress)"}
        if($got.switches -notmatch 'VRAM_TARGET_PCT=88' -or $got.switches -match 'CARD_BUDGET_MB=' -or $got.switches -notmatch 'RT=off' -or $got.commandPack -ne '1' -or $got.resourceSet -ne '0'){throw "CPU-Complete launcher settings lost in $mode"}
        if($got.game -ne "$root/game" -or $got.exe -ne (Join-Path $root 'rez-engine.exe')){throw 'The test targeted a different game or engine folder'}
        foreach($key in $keys){if([Environment]::GetEnvironmentVariable($key,'Process') -ne 'before'){throw "Environment not restored: $key"}}
    }
    if((Get-FileHash -LiteralPath "$root/profile.json").Hash -ne $profileHash){throw 'The saved launcher profile was modified'}
    $switches=Get-Content -LiteralPath "$root/scripts/engine-switches.txt"
    foreach($key in 'REZ_EXISTING_TEST_SWITCH','REZ_RT_INSTANCE_LOOKUP','REZ_CARD_FUSED'){
        if($key -notin $switches){throw "Switch lost: $key"}
    }
    [IO.File]::WriteAllText("$root/rez-engine.exe",'tampered')
    $rejected=$false
    try{& "$root/perf-tests/START_TEST.ps1" -ValidateOnly}catch{$rejected=$_.Exception.Message -like '*checksum mismatch*'}
    if(!$rejected){throw 'Mismatched engine was accepted'}
    Write-Output 'COMBINED_CONTROLLER_OK 7 modes; GUI settings preserved (XeSS/2x, balanced, resolution, HDR, RT, memory); exact test engine/game paths; profile bytes unchanged; environment restored; no-PATH bootstrap and checksums passed'
}finally{
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$saved[$key],'Process')}
    if(Test-Path -LiteralPath $root){Remove-Item -LiteralPath $root -Recurse -Force}
}
