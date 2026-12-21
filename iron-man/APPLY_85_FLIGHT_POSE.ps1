# Alpha 2.2 -> Alpha 2.3. Only source folder files, never the live archives.
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$root=$PSScriptRoot
$update=Join-Path $root 'Update23'
$installed=Join-Path $env:LOCALAPPDATA 'ReZ\Mark85-backup'
if(Get-Process -Name 'ReZ-Launcher','rez-engine','bogdy','game_scarlett_master' -ErrorAction SilentlyContinue){throw 'Close game and launcher first.'}
if(Test-Path -LiteralPath $installed){throw 'Run your existing 3_DISABLE.cmd first. Wait for it to finish.'}
function Hash-File($p){(Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash}
function Verify-File($p,$h){if((Hash-File $p) -ne $h){throw "Unexpected SHA-256 for $p"}}
function Read-Hashes($p){
    $m=@{}
    foreach($line in Get-Content -LiteralPath $p){
        $h,$rel=$line -split '  ',2
        if($h -notmatch '^[0-9a-f]{64}$' -or !$rel -or $rel -match '(^[/\\]|:|\.\.)' -or $m.ContainsKey($rel)){throw 'Invalid payload manifest'}
        $m.Add($rel,$h)
    }
    return $m
}
$payload=Join-Path $root 'payload.sha256'
$old=Join-Path $update 'payload-old.sha256'
$new=Join-Path $update 'payload-new.sha256'
Verify-File $payload (Hash-File $old)
$before=Read-Hashes $old
$after=Read-Hashes $new
if($before.Count -ne $after.Count){throw 'Payload changed membership'}
foreach($rel in $before.Keys){
    if(!$after.ContainsKey($rel)){throw 'Payload file removed'}
    Verify-File (Join-Path $root $rel) $before[$rel]
}
$manifest=Get-Content -LiteralPath (Join-Path $update 'tint.json') -Raw|ConvertFrom-Json
if($manifest.Count -ne 12){throw 'Expected 12 tint changes'}
$backup=Join-Path $root ('Alpha2.2-backup-'+[guid]::NewGuid().ToString('N'))
$stage=Join-Path $backup 'staged'
New-Item -ItemType Directory -Path $stage -Force|Out-Null
$changed=@()
$seen=@{}
$bytes=New-Object byte[] 65536
for($i=0;$i -lt $bytes.Length;$i++){$bytes[$i]=255}
try{
    foreach($row in $manifest){
        $rel='Suit/packs.rpf/packs/base/models/metapeds_s.rpf/'+$row.name
        if($row.name -notmatch '^[a-z0-9_+]+\.zdd$' -or !$before.ContainsKey($rel) -or $seen.ContainsKey($rel)){throw 'Unexpected tint target'}
        if($row.old -ne $before[$rel] -or $row.new -ne $after[$rel]){throw 'Tint manifest mismatch'}
        $seen.Add($rel,$true)
        $p=Join-Path $root $rel
        $out=Join-Path $stage $row.name
        [IO.File]::Copy($p,$out,$false)
        $f=[IO.File]::Open($out,[IO.FileMode]::Open,[IO.FileAccess]::Write)
        try{
            [int64]$end=0
            foreach($range in $row.ranges){
                [int64]$offset=$range.offset
                [int64]$remaining=$range.length
                if($offset -lt $end -or $remaining -le 0 -or $offset -gt $f.Length -or $remaining -gt ($f.Length-$offset)){throw 'Invalid tint range'}
                $end=$offset+$remaining
                $f.Position=$offset
                while($remaining -gt 0){
                    $count=[int][Math]::Min([int64]$bytes.Length,$remaining)
                    $f.Write($bytes,0,$count)
                    $remaining-=$count
                }
            }
        }finally{$f.Dispose()}
        Verify-File $out $row.new
        $changed+=@([pscustomobject]@{to=$p;from=$out;before=(Join-Path $backup $row.name)})
    }
    $menu=Join-Path $root 'BogdyMenu.asi'
    $menuNew=Join-Path $update 'BogdyMenu.asi'
    Verify-File $menuNew $after['BogdyMenu.asi']
    $seen.Add('BogdyMenu.asi',$true)
    foreach($rel in $before.Keys){if($before[$rel] -ne $after[$rel] -and !$seen.ContainsKey($rel)){throw 'Unexpected extra change'}}
    $changed+=@([pscustomobject]@{to=$menu;from=$menuNew;before=(Join-Path $backup 'BogdyMenu.asi')})
    $changed+=@([pscustomobject]@{to=$payload;from=$new;before=(Join-Path $backup 'payload.sha256')})
    foreach($r in $changed){[IO.File]::Copy($r.to,$r.before,$false)}
    try{
        foreach($r in $changed){[IO.File]::Copy($r.from,$r.to,$true)}
        foreach($rel in $after.Keys){Verify-File (Join-Path $root $rel) $after[$rel]}
    }catch{
        foreach($r in $changed){[IO.File]::Copy($r.before,$r.to,$true)}
        throw
    }
    Write-Host 'Alpha 2.3 applied and verified. Original files backed up in:' $backup
    Write-Host 'Run 1_CHECK.cmd, then 2_ENABLE.cmd after a successful check.'
}finally{Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue}
