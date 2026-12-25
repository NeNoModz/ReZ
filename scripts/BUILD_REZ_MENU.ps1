[CmdletBinding()]
param([string]$OutDirectory = (Join-Path $PSScriptRoot '..\build\rez-menu'), [string]$BaseMenuZip, [string]$GameInputPatch)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path -Parent $PSScriptRoot
# Source revision is immutable; the patch is reviewed alongside the engine.
$revision = 'c594346865102f2a3d2129fb1e003a022dfa3e76'
$OutDirectory = [IO.Path]::GetFullPath($OutDirectory)
New-Item -ItemType Directory -Force $OutDirectory | Out-Null
$source = Join-Path $OutDirectory 'source'
if (Test-Path $source) { throw "Build source already exists: $source. Choose a fresh -OutDirectory." }
if ($BaseMenuZip) {
    # The old verified archive supplies unchanged data and the pinned ViceHook.
    # Source files are read at the immutable upstream commit through the API.
    if ((Get-FileHash -LiteralPath $BaseMenuZip -Algorithm SHA256).Hash.ToLowerInvariant() -ne '502bc21cb6de8e0b7cc34bbdaaf1fdc134ba64cb96c35d45821c185dd153c486') { throw 'Base menu archive checksum mismatch' }
    $headers=@{Accept='application/vnd.github+json';'X-GitHub-Api-Version'='2022-11-28'}
    if($env:SOURCE_TOKEN){$headers.Authorization="Bearer $env:SOURCE_TOKEN"}
    $tree=Invoke-RestMethod -Uri "https://api.github.com/repos/ByBogdy/bogdy-menu/git/trees/${revision}?recursive=1" -Headers $headers
    if($tree.truncated){throw 'Incomplete upstream source tree'}
    $raw=@{Accept='application/vnd.github.raw+json';'X-GitHub-Api-Version'='2022-11-28'}
    if($env:SOURCE_TOKEN){$raw.Authorization="Bearer $env:SOURCE_TOKEN"}
    New-Item -ItemType Directory $source | Out-Null
    foreach($entry in $tree.tree | Where-Object {$_.type -eq 'blob'}){
        $path=[string]$entry.path
        $wanted=$path.StartsWith('src/') -or $path.StartsWith('sdk/') -or $path.StartsWith('include/') -or $path.StartsWith('release/') -or $path -in @('build.bat','release-bogdy.bat','CHANGELOG.md','LICENSE','NOTICE','NOTICE-SOURCES.txt')
        if(!$wanted -or $path.StartsWith('src/res/')){continue}
        $destination=[IO.Path]::GetFullPath((Join-Path $source $path))
        if(!$destination.StartsWith($source+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)){throw 'Unsafe upstream path'}
        New-Item -ItemType Directory -Force (Split-Path -Parent $destination) | Out-Null
        Invoke-WebRequest -Uri "https://api.github.com/repos/ByBogdy/bogdy-menu/contents/${path}?ref=$revision" -Headers $raw -OutFile $destination
    }
    git -C $source init
    if($LASTEXITCODE){throw 'Source initialization failed'}
    $base=Join-Path $OutDirectory 'verified-base'
    Expand-Archive -LiteralPath $BaseMenuZip -DestinationPath $base
    Copy-Item -LiteralPath (Join-Path $base 'mods/BogdyMenu') -Destination (Join-Path $source 'data') -Recurse
    New-Item -ItemType Directory -Force (Join-Path $source 'build') | Out-Null
    Copy-Item -LiteralPath (Join-Path $base 'mods/ViceHook.dll') -Destination (Join-Path $source 'build/ViceHook.dll')
} else {
    git clone --no-checkout https://github.com/ByBogdy/bogdy-menu.git $source
    if ($LASTEXITCODE) { throw 'Menu source download failed' }
    git -C $source checkout --detach $revision
    if ($LASTEXITCODE) { throw 'Pinned menu revision unavailable' }
}
git -C $source apply --check (Join-Path $root 'mod-menu\rez-menu.patch')
if ($LASTEXITCODE) { throw 'REZ menu patch does not match pinned source' }
git -C $source apply (Join-Path $root 'mod-menu\rez-menu.patch')
if ($LASTEXITCODE) { throw 'REZ menu patch failed' }
if ($GameInputPatch) {
    git -C $source apply --include=src/pads.cpp --check $GameInputPatch
    if ($LASTEXITCODE) { throw 'GameInput patch does not match menu source' }
    git -C $source apply --include=src/pads.cpp $GameInputPatch
    if ($LASTEXITCODE) { throw 'GameInput patch failed' }
    if (!(Select-String -LiteralPath (Join-Path $source 'src/pads.cpp') -SimpleMatch 'getGamePadHoldMask' -Quiet)) {
        throw 'GameInput patch was not included in the release source'
    }
}

# Embed the existing REZ launcher logo; no upstream logo is served from a stale toast cache.
$logo=[Convert]::FromBase64String((Get-Content -LiteralPath (Join-Path $root 'mod-menu/rez-logo.png.b64') -Raw).Trim())
if(([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($logo))).Replace('-','').ToLowerInvariant() -ne '8511f4663a3564cd778f1a27351dcaba748f8da3aed58483d0b34118e1f33b2b'){throw 'REZ logo checksum mismatch'}
New-Item -ItemType Directory -Force (Join-Path $source 'src/res') | Out-Null
foreach($name in 'logo-128.png','logo-1024.png'){[IO.File]::WriteAllBytes((Join-Path $source "src/res/$name"),$logo)}
[IO.File]::WriteAllBytes((Join-Path $source 'data/banner.png'),$logo)
Get-ChildItem -LiteralPath (Join-Path $source 'data') -Recurse -File | Where-Object { $_.Extension -in '.html','.js' } | ForEach-Object {
    $text=[IO.File]::ReadAllText($_.FullName).Replace('Bogdy Menu','REZ Menu').Replace('BOGDY MENU','REZ MENU')
    [IO.File]::WriteAllText($_.FullName,$text)
}
$install=@'
REZ Menu {VERSION}

Close the game and launcher. Use the launcher-compatible bundle beside
rez-engine.exe, then Mods > Install / update and select ReZ Menu.
F2 opens the menu; controller: RB + d-pad left.
For manual use, copy the mods folder beside rez-engine.exe. Keep one menu
plugin installed. BogdyMenu.asi and BogdyMenu/ retain their compatibility
names; upstream MIT credits are in licences. Existing settings are retained.
No extra root ViceHook.dll copy is required by the engine's mods loader.
'@
[IO.File]::WriteAllText((Join-Path $source 'release/INSTALL-bogdy.txt'),$install)
# Release script builds MSVC C++17 and verifies ViceHook against its pinned SHA-256.
Push-Location $source
try {
    & cmd.exe /d /c 'release-bogdy.bat < nul'
    if ($LASTEXITCODE) { throw 'REZ Menu build failed' }
} finally { Pop-Location }
$zipName = 'BogdyMenu-1.0.0-rez.4-victory.zip'
$zip = Join-Path $source "dist\$zipName"
if (!(Test-Path $zip)) { throw "Menu ZIP missing: $zip" }
# Only the archive is bundled in engine packages. The launcher installs the plugin when enabled.
$bundle = Join-Path $OutDirectory 'bundle\mods'
New-Item -ItemType Directory -Force $bundle | Out-Null
Copy-Item -LiteralPath $zip, "$zip.sha256" -Destination $bundle
# A separate, ready-to-extract ZIP supports existing REZ installations.
Copy-Item -LiteralPath $zip -Destination (Join-Path $OutDirectory 'ReZ-Menu-1.0.0-rez.4.zip')
$sha = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
"$sha  ReZ-Menu-1.0.0-rez.4.zip" | Set-Content (Join-Path $OutDirectory 'ReZ-Menu-1.0.0-rez.4.zip.sha256') -Encoding ascii
Write-Output "MENU_BUNDLE=$(Split-Path -Parent $bundle)"
$launcherZip=Join-Path $OutDirectory 'REZ-Menu-Launcher-Install.zip'
Compress-Archive -LiteralPath $bundle -DestinationPath $launcherZip
Write-Output "MENU_SHA256=$sha"
