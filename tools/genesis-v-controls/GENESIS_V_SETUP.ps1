# Windows PowerShell 5.1. Add missing Genesis V test keys.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (Get-Process -Name 'ReZ-Launcher','rez-engine','game_scarlett_master' -ErrorAction SilentlyContinue) {
    throw 'Fully exit the launcher and game before switching tests.'
}
foreach ($name in 'rez-engine.exe','V_BASELINE.cmd','V_HOT.cmd','scripts\PLAY_AMD.ps1','scripts\ENV_AMD.ps1','scripts\engine-switches.txt','..\..\ReZ-Launcher.exe') {
    if (!(Test-Path -LiteralPath (Join-Path $PSScriptRoot $name) -PathType Leaf)) {
        throw "Missing $name. Extract inside the copied version folder beside rez-engine.exe."
    }
}
$list = Join-Path $PSScriptRoot 'scripts\engine-switches.txt'
$keys = 'REZ_GENESIS_V','REZ_CARD_TIMES'
if (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'V_COPYTRACE.cmd') -PathType Leaf) {
    $keys += 'REZ_GENESIS_V_SHADER_SAVE'
}
$before = [IO.File]::ReadAllText($list)
if ($before -notmatch '(?m)^REZ_[A-Z0-9_]+\r?$') { throw 'Invalid engine-switches.txt. No switches added.' }
$missing = @($keys | Where-Object { $_ -notin ($before -split '\r?\n') })
if ($missing.Count) {
    # Keep the installed list byte-for-byte, including any custom entries and BOM.
    $reader = [IO.StreamReader]::new($list, $true)
    try { [void]$reader.Peek(); $encoding = $reader.CurrentEncoding } finally { $reader.Dispose() }
    $nl = [Environment]::NewLine
    $prefix = if ($before.EndsWith("`n")) { '' } else { $nl }
    [IO.File]::AppendAllText($list, $prefix + ($missing -join $nl) + $nl, $encoding)
}
$installed = @(Get-Content -LiteralPath $list)
foreach ($key in $keys) {
    if ($key -notin $installed) { throw "Could not enable $key. Check write access to the test folder." }
}
Write-Host 'Genesis V switches ready. No engine, shaders or saved settings were replaced.'
