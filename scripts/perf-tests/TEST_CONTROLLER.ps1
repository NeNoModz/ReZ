$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$root=Join-Path ([IO.Path]::GetTempPath()) ('rez-test (A)&B-'+[guid]::NewGuid().ToString('N'))
$keys=@('REZ_SHADER_REPLACE','REZ_RT_INSTANCE_LOOKUP','REZ_CARD_FUSED','REZ_GPU_TIMING')
$saved=@{}
foreach($key in $keys){$saved[$key]=[Environment]::GetEnvironmentVariable($key,'Process')}
try{
    New-Item -ItemType Directory -Force "$root/perf-tests","$root/scripts","$root/shader-replace-amd" | Out-Null
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'START_TEST.ps1') -Destination "$root/perf-tests/START_TEST.ps1"
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'BOOTSTRAP.ps1') -Destination "$root/perf-tests/BOOTSTRAP.ps1"
    [IO.File]::WriteAllText("$root/rez-engine.exe",'fixture-engine')
    [IO.File]::WriteAllText("$root/shader-replace-amd/base.dxil",'core')
    foreach($mode in 'triangle','vector','probes','all'){
        New-Item -ItemType Directory -Force "$root/perf-tests/overlays/$mode" | Out-Null
        [IO.File]::WriteAllText("$root/perf-tests/overlays/$mode/base.dxil",$mode)
    }
    [IO.File]::WriteAllText("$root/scripts/ENV_AMD.ps1",'# fixture')
    [IO.File]::WriteAllText("$root/scripts/engine-switches.txt","REZ_EXISTING_TEST_SWITCH`r`n")
    [IO.File]::WriteAllText("$root/PLAY.cmd",'@pwsh.exe -NoProfile -File "%~dp0capture.ps1"'+"`r`n")
    $capture=@'
$ErrorActionPreference='Stop'
@{ packed=$env:REZ_RT_INSTANCE_LOOKUP; fused=$env:REZ_CARD_FUSED; timing=$env:REZ_GPU_TIMING; shader=[IO.File]::ReadAllText((Join-Path $env:REZ_SHADER_REPLACE 'base.dxil')) } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $PSScriptRoot 'captured.json')
'@
    [IO.File]::WriteAllText("$root/capture.ps1",$capture)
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
        foreach($key in $keys){if([Environment]::GetEnvironmentVariable($key,'Process') -ne 'before'){throw "Environment not restored: $key"}}
    }
    $switches=Get-Content -LiteralPath "$root/scripts/engine-switches.txt"
    foreach($key in 'REZ_EXISTING_TEST_SWITCH','REZ_RT_INSTANCE_LOOKUP','REZ_CARD_FUSED'){
        if($key -notin $switches){throw "Switch lost: $key"}
    }
    [IO.File]::WriteAllText("$root/rez-engine.exe",'tampered')
    $rejected=$false
    try{& "$root/perf-tests/START_TEST.ps1" -ValidateOnly}catch{$rejected=$_.Exception.Message -like '*checksum mismatch*'}
    if(!$rejected){throw 'Mismatched engine was accepted'}
    Write-Output 'COMBINED_CONTROLLER_OK 7 modes, child flags, overlays, environment restoration, path punctuation, preserved switches, checksum rejection and Windows PowerShell bootstrap with pwsh absent from PATH'
}finally{
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$saved[$key],'Process')}
    if(Test-Path -LiteralPath $root){Remove-Item -LiteralPath $root -Recurse -Force}
}
