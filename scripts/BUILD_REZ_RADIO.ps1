[CmdletBinding()]
param([string]$OutDirectory = (Join-Path $PSScriptRoot '../build/rez-radio'))
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$root=Split-Path -Parent $PSScriptRoot
$OutDirectory=[IO.Path]::GetFullPath($OutDirectory)
$source=Join-Path $OutDirectory 'source'
if(Test-Path $source){throw 'Radio source already exists; choose a fresh output directory'}
$revision='61b8dfe527c50dec7d256112fc898099414d9a6d'
$headers=@{Accept='application/vnd.github+json';'X-GitHub-Api-Version'='2022-11-28'}
$raw=@{Accept='application/vnd.github.raw+json';'X-GitHub-Api-Version'='2022-11-28'}
if($env:SOURCE_TOKEN){$headers.Authorization="Bearer $env:SOURCE_TOKEN";$raw.Authorization="Bearer $env:SOURCE_TOKEN"}
$tree=Invoke-RestMethod -Uri "https://api.github.com/repos/c4k3ss/GTA-VI-Spotify-Radio/git/trees/${revision}?recursive=1" -Headers $headers
if($tree.truncated){throw 'Incomplete radio source tree'}
New-Item -ItemType Directory -Force $source | Out-Null
foreach($entry in $tree.tree | Where-Object {$_.type -eq 'blob'}){
    $path=[string]$entry.path
    if(!$path.StartsWith('asi/') -and $path -notin @('assets/icon.png','LICENSE','README.md')){continue}
    $destination=[IO.Path]::GetFullPath((Join-Path $source $path))
    if(!$destination.StartsWith($source+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)){throw 'Unsafe upstream radio path'}
    New-Item -ItemType Directory -Force (Split-Path -Parent $destination) | Out-Null
    Invoke-WebRequest -Uri "https://api.github.com/repos/c4k3ss/GTA-VI-Spotify-Radio/contents/${path}?ref=$revision" -Headers $raw -OutFile $destination
    $bytes=[IO.File]::ReadAllBytes($destination)
    $head=[Text.Encoding]::ASCII.GetBytes("blob $($bytes.Length)`0")
    $sha=([BitConverter]::ToString([Security.Cryptography.SHA1]::Create().ComputeHash([byte[]]($head+$bytes)))).Replace('-','').ToLowerInvariant()
    if($sha -ne $entry.sha){throw "Upstream Git blob mismatch: $path"}
}
git -C $source init
if($LASTEXITCODE){throw 'Radio source initialization failed'}
git -C $source apply --check (Join-Path $root 'radio/rez-radio.patch')
if($LASTEXITCODE){throw 'Radio patch mismatch'}
git -C $source apply (Join-Path $root 'radio/rez-radio.patch')
if($LASTEXITCODE){throw 'Radio patch failed'}
Push-Location (Join-Path $source 'asi')
try{
    cargo +1.100.1 test --release --locked --features rez-managed
    if($LASTEXITCODE){throw 'Radio tests failed'}
    cargo +1.100.1 build --release --locked --features rez-managed
    if($LASTEXITCODE){throw 'Radio build failed'}
}finally{Pop-Location}
$stage=Join-Path $OutDirectory 'stage'
New-Item -ItemType Directory -Force (Join-Path $stage 'mods'),(Join-Path $stage 'licenses') | Out-Null
Copy-Item (Join-Path $source 'asi/target/release/vi_radio.dll') (Join-Path $stage 'mods/vi_radio.asi')
Copy-Item (Join-Path $root 'radio/vi_radio.toml') (Join-Path $stage 'mods/vi_radio.toml')
Copy-Item (Join-Path $root 'radio/READ_ME_SPOTIFY.txt') $stage
Copy-Item (Join-Path $source 'LICENSE') (Join-Path $stage 'licenses/Spotify-Radio-MIT.txt')
Copy-Item (Join-Path $source 'README.md') (Join-Path $stage 'licenses/Spotify-Radio-Upstream.md')
Write-Output "RADIO_STAGE=$stage"
