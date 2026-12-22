$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'ENV_AMD.ps1')
$before = @{}
Get-ChildItem env:REZ_* | ForEach-Object { $before[$_.Name] = $_.Value }
$root = Join-Path ([IO.Path]::GetTempPath()) ('rez-env-' + [guid]::NewGuid())
try {
    New-Item -ItemType Directory -Force $root | Out-Null
    $env:REZ_LAUNCHER_SWITCHES = 'FRAME_GENERATOR=fsr;GPU_VENDOR=AMD'
    $env:REZ_F10_START = 'frame_cap=60'
    $env:REZ_NO_AUTO_DEPS = '1'
    $env:REZ_OWNED_ADDONS = '1'
    $env:REZ_RT_INSTANCE_LOOKUP = 'hash'
    $env:REZ_CARD_FUSED = '1'
    Set-BogdyEngineEnvironment -Root $root -Cache (Join-Path $root 'cache') -Data (Join-Path $root 'data') | Out-Null
    if ($env:REZ_FRAME_GENERATOR -ne 'fsr') { throw 'Launcher frame-generation choice was lost' }
    if ($env:REZ_F10_START -notmatch '(^|;)frame_cap=60(;|$)') { throw 'F10 start options were lost' }
    if ($env:REZ_NO_AUTO_DEPS -ne '1') { throw 'Dependency provisioning policy was lost' }
    if ($env:REZ_OWNED_ADDONS -ne '1') { throw 'Explicit owned-content declaration was lost' }
    if ($env:REZ_RT_INSTANCE_LOOKUP -ne 'hash') { throw 'RT instance lookup experiment was lost' }
    if ($env:REZ_CARD_FUSED -ne '1') { throw 'Fused card synchronization experiment was lost' }
    $env:REZ_OWNED_ADDONS = '0'
    $env:REZ_CARD_FUSED = '0'
    Set-BogdyEngineEnvironment -Root $root -Cache (Join-Path $root 'cache') -Data (Join-Path $root 'data') | Out-Null
    if ($env:REZ_OWNED_ADDONS -ne '0') { throw 'Owned-content Off was lost' }
    if ($env:REZ_CARD_FUSED -ne '0') { throw 'Fused card synchronization Off was lost' }
    $env:REZ_LAUNCHER_SWITCHES = 'GPU_VENDOR=AMD;CARD_BUDGET_MB=14417;VRAM_TARGET_PCT=88;KEPT_MIPS_MB=2048'
    Set-BogdyEngineEnvironment -Root $root -Cache (Join-Path $root 'cache') -Data (Join-Path $root 'data') | Out-Null
    if ($env:REZ_VRAM_TARGET_PCT -ne '88') { throw 'In-game card target percentage was lost' }
    if ($env:REZ_CARD_BUDGET_MB -ne '14417') { throw 'Manual card memory target was lost' }
    if ($env:REZ_KEPT_MIPS_MB -ne '2048') { throw 'Manual kept texture levels were lost' }
    Write-Output 'ReZ launcher inputs survive startup environment setup'
} finally {
    Get-ChildItem env:REZ_* | ForEach-Object { Remove-Item "env:$($_.Name)" }
    foreach ($key in $before.Keys) { Set-Item "env:$key" $before[$key] }
    if (Test-Path $root) { Remove-Item $root -Recurse -Force }
}
