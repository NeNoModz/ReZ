# Apply only after the old archive replacement has been disabled.
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$root=$PSScriptRoot
$update=Join-Path $root 'Update22'
$installed=Join-Path $env:LOCALAPPDATA 'ReZ\Mark85-backup'
if(Get-Process -Name 'ReZ-Launcher','rez-engine','bogdy','game_scarlett_master' -ErrorAction SilentlyContinue){throw 'Close game and launcher first.'}
if(Test-Path -LiteralPath $installed){throw 'Run your existing 3_DISABLE.cmd first. Wait for it to finish.'}
function Hash-File($p){(Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash}
function Verify-File($p,$hash){if((Hash-File $p) -ne $hash){throw "Unexpected SHA-256 for $p"}}
$manifest=@(Get-Content -LiteralPath (Join-Path $update 'delta.json') -Raw|ConvertFrom-Json)
if($manifest.Count -ne 18){throw 'Expected 18 material changes'}
$payload=Join-Path $root 'payload.sha256'
$old=Join-Path $update 'payload-old.sha256'
$new=Join-Path $update 'payload-new.sha256'
Verify-File $payload (Hash-File $old)
foreach($line in Get-Content -LiteralPath $old){
    $h,$rel=$line -split '  ',2
    Verify-File (Join-Path $root $rel) $h
}
$backup=Join-Path $root ('Alpha2.1-backup-'+[guid]::NewGuid().ToString('N'))
$stage=Join-Path $backup 'staged'
New-Item -ItemType Directory -Path $stage -Force|Out-Null
$changed=@()
try{
    foreach($row in $manifest){
        $p=Join-Path $root $row.path
        $h=Join-Path $update $row.header
        $tail=Join-Path $update $row.tail
        Verify-File $p $row.old;Verify-File $h $row.headerSha;Verify-File $tail $row.tailSha
        $out=Join-Path $stage ([IO.Path]::GetFileName($p))
        $dest=[IO.File]::Open($out,[IO.FileMode]::CreateNew)
        try{
            $bytes=[IO.File]::ReadAllBytes($h)
            $dest.Write($bytes,0,$bytes.Length)
            $src=[IO.File]::OpenRead($p)
            try{$src.Position=[int64]$row.oldOffset;$src.CopyTo($dest)}finally{$src.Dispose()}
            $src=[IO.File]::OpenRead($tail)
            try{$src.CopyTo($dest)}finally{$src.Dispose()}
        }finally{$dest.Dispose()}
        Verify-File $out $row.new
        $changed+=@([pscustomobject]@{to=$p;from=$out;before=(Join-Path $backup ([IO.Path]::GetFileName($p)))})
    }
    $menu=Join-Path $root 'BogdyMenu.asi'
    $menuNew=Join-Path $update 'BogdyMenu.asi'
    $menuHash=((Get-Content -LiteralPath $new|Where-Object {$_ -match '  BogdyMenu\.asi$'}) -split '  ')[0]
    Verify-File $menuNew $menuHash
    $changed+=@([pscustomobject]@{to=$menu;from=$menuNew;before=(Join-Path $backup 'BogdyMenu.asi')})
    $changed+=@([pscustomobject]@{to=$payload;from=$new;before=(Join-Path $backup 'payload.sha256')})
    foreach($r in $changed){[IO.File]::Copy($r.to,$r.before,$false)}
    try{
        foreach($r in $changed){[IO.File]::Copy($r.from,$r.to,$true)}
        foreach($line in Get-Content -LiteralPath $payload){
            $h,$rel=$line -split '  ',2
            Verify-File (Join-Path $root $rel) $h
        }
    }catch{
        foreach($r in $changed){[IO.File]::Copy($r.before,$r.to,$true)}
        throw
    }
    Write-Host 'Update applied and verified. Original files backed up in:' $backup
    Write-Host 'Run 1_CHECK.cmd, then 2_ENABLE.cmd after a successful check.'
}finally{Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue}
