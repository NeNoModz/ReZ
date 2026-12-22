param([ValidateSet('Apply','Restore')][string]$Mode='Apply')
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
# Same live and launcher-store locations as the existing Mark85 installer. No edits to original
# suit assets, archive replacement, version manifests, launcher executable or original pack.
$root=$PSScriptRoot
$active=Join-Path $env:LOCALAPPDATA 'ReZ\Mark85-backup'
$backup=Join-Path $env:LOCALAPPDATA 'ReZ\Mark85-player-flight-beta4-backup'
$store=Join-Path $env:LOCALAPPDATA 'ReZ\mods\menu-bogdy\BogdyMenu.asi'
$src=Join-Path $root 'BogdyMenu.asi'
function Hash([string]$p){(Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLowerInvariant()}
function Require-File([string]$p){if(!(Test-Path -LiteralPath $p -PathType Leaf)){throw "Missing $p"}}
function Replace-Verified([string]$from,[string]$to,[string]$expected){
    if((Hash $from) -ne $expected){throw "Unexpected source hash: $from"}
    $tmp=$to+'.rez85-player-flight-'+[guid]::NewGuid().ToString('N')+'.tmp'
    $swap=$tmp+'.bak'
    $verified=$false
    try{
        [IO.File]::Copy($from,$tmp,$false)
        if((Hash $tmp) -ne $expected){throw 'Temporary copy verification failed'}
        [IO.File]::Replace($tmp,$to,$swap)
        if((Hash $to) -ne $expected){throw "Destination verification failed: $to"}
        $verified=$true
    }finally{
        if(Test-Path -LiteralPath $tmp){Remove-Item -LiteralPath $tmp -Force}
        if($verified -and (Test-Path -LiteralPath $swap)){Remove-Item -LiteralPath $swap -Force}
        elseif(Test-Path -LiteralPath $swap){Write-Warning "Replacement backup retained: $swap"}
    }
}
if(Get-Process -Name 'ReZ-Launcher','rez-engine','bogdy','game_scarlett_master' -ErrorAction SilentlyContinue){
    throw 'Close REZ Launcher and the game completely first.'
}
Require-File (Join-Path $active 'state.json')
Require-File (Join-Path $active 'installed')
$settings=Get-Content -LiteralPath (Join-Path $active 'state.json') -Raw|ConvertFrom-Json
if([string]::IsNullOrWhiteSpace($settings.mods)){throw 'Mark85 installer did not record a mods folder'}
$mods=[IO.Path]::GetFullPath([string]$settings.mods)
$live=Join-Path $mods 'BogdyMenu.asi'
if([IO.Path]::GetFullPath($live) -ieq [IO.Path]::GetFullPath($store)){throw 'Identical live and store paths; refusing ambiguous update'}
Require-File (Join-Path $mods 'ViceHook.dll')
Require-File $live
Require-File $store
Write-Host "Active version: $mods"
Write-Host "Launcher menu:  $store"
if($Mode -eq 'Apply'){
    if(Test-Path -LiteralPath (Join-Path $env:LOCALAPPDATA 'ReZ\Mark85-carrier-probe-backup')){
        throw 'Restore the prior carrier probe with RESTORE_CARRIER_PROBE.cmd first.'
    }
    if(Test-Path -LiteralPath $backup){throw 'Existing Beta 4 backup. Run this ZIP RESTORE_PLAYER_FLIGHT.cmd first.'}
    Require-File $src
    $line=(Get-Content -LiteralPath (Join-Path $root 'SHA256SUMS.txt') -Raw).Trim()
    if($line -notmatch '^([a-fA-F0-9]{64})  BogdyMenu\.asi$'){throw 'Invalid build checksum file'}
    $next=$Matches[1].ToLowerInvariant()
    if((Hash $src) -ne $next){throw 'New menu checksum mismatch'}
    $previous=Hash $live
    if((Hash $store) -ne $previous){throw 'Active and launcher-store menus differ. Resolve that mismatch before testing.'}
    if($previous -eq $next){throw 'Player flight menu already present but no backup found. Refusing to overwrite.'}
    # Accept the exact previously delivered build, with its own verified rollback
    # record. Beta 3 users may skip Beta 3.1; Beta 4 includes the input hotfix.
    switch($previous){
        'd934f24056e511e198e285b9319e1135a431d599590abf8a448f323b0800da7f' {$prior='beta3'; $priorLabel='Beta 3'}
        '6f5454df7d815b933ef50be42147769f2bb5469980c890dbc85a11a052658e90' {$prior='beta31'; $priorLabel='Beta 3.1'}
        default {throw 'Expected verified Beta 3 or Beta 3.1. No files changed.'}
    }
    $alpha=Join-Path $env:LOCALAPPDATA ('ReZ\Mark85-player-flight-'+$prior+'-backup')
    Require-File (Join-Path $alpha 'state.json')
    $alphaState=Get-Content -LiteralPath (Join-Path $alpha 'state.json') -Raw|ConvertFrom-Json
    if($alphaState.live -ine $live -or $alphaState.store -ine $store -or $alphaState.new -ne $previous){
        throw 'The active player-flight installation does not match its backup record.'
    }
    foreach($f in @('live.asi','store.asi')){
        Require-File (Join-Path $alpha $f)
        if((Hash (Join-Path $alpha $f)) -ne $alphaState.old){throw 'Prior rollback backup is invalid'}
    }
    if((Read-Host 'Experimental player flight Beta 4. Type APPLY to update both menu copies') -cne 'APPLY'){return}
    New-Item -ItemType Directory -Path $backup|Out-Null
    [IO.File]::Copy($live,(Join-Path $backup 'live.asi'))
    [IO.File]::Copy($store,(Join-Path $backup 'store.asi'))
    if((Hash (Join-Path $backup 'live.asi')) -ne $previous -or (Hash (Join-Path $backup 'store.asi')) -ne $previous){
        throw 'Backup verification failed. No menu changes made.'
    }
    @{live=$live;store=$store;old=$previous;new=$next;prior=$priorLabel}|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $backup 'state.json') -Encoding UTF8
    try{
        Replace-Verified $src $live $next
        Replace-Verified $src $store $next
    }catch{
        # Roll back only expected original/new bytes; never clobber an unrelated concurrent update.
        foreach($entry in @(@($live,'live.asi'),@($store,'store.asi'))){
            $seen=Hash $entry[0]
            if($seen -eq $next){Replace-Verified (Join-Path $backup $entry[1]) $entry[0] $previous}
            elseif($seen -ne $previous){Write-Warning "Unexpected bytes in $($entry[0]); backup retained."}
        }
        throw
    }
    Write-Host 'Applied. Launch normally without clicking Install/update. F2 > Iron Man | Mark 85 > Equip Mark 85 > Take off / Land.'
    Write-Host "Restore Beta 4 first (returns to $priorLabel), then restore the installed earlier updates in reverse order BEFORE disabling Mark85 or updating the menu."
}else{
    Require-File (Join-Path $backup 'state.json')
    $saved=Get-Content -LiteralPath (Join-Path $backup 'state.json') -Raw|ConvertFrom-Json
    if($saved.live -ine $live -or $saved.store -ine $store){throw 'Active installation changed. Backups left intact.'}
    foreach($entry in @(@($live,'live.asi'),@($store,'store.asi'))){
        if((Hash (Join-Path $backup $entry[1])) -ne $saved.old){throw 'Backup checksum mismatch'}
        if((Hash $entry[0]) -notin @($saved.new,$saved.old)){throw "Unexpected update to $($entry[0]); refusing to overwrite"}
    }
    if((Read-Host 'Type RESTORE to put back both previous menu copies') -cne 'RESTORE'){return}
    foreach($entry in @(@($live,'live.asi'),@($store,'store.asi'))){
        if((Hash $entry[0]) -ne $saved.old){Replace-Verified (Join-Path $backup $entry[1]) $entry[0] $saved.old}
    }
    Move-Item -LiteralPath $backup -Destination ($backup+'-restored-'+[guid]::NewGuid().ToString('N'))
    Write-Host "$($saved.prior) menu restored and verified. Restore the installed earlier updates in reverse order before disabling Mark85."
}



