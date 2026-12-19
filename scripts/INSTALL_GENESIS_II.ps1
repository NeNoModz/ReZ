# Run from the extracted Alpha 1 bundle, outside the installed version.
[CmdletBinding()]
param([string]$GenesisFolder)
$ErrorActionPreference = 'Stop'
if (!$GenesisFolder) { $GenesisFolder = Read-Host 'Paste the path to your v2.4.0-genesis.1 folder' }
$source = Get-Item -LiteralPath ($GenesisFolder.Trim().Trim('"')) -Force
if (!$source.PSIsContainer -or $source.Name -ne 'v2.4.0-genesis.1') { throw 'Choose the existing v2.4.0-genesis.1 folder.' }
if (Get-Process -Name rez-engine -ErrorAction SilentlyContinue) { throw 'Close the game before installing.' }
$dest = Join-Path $source.Parent.FullName 'v2.4.0-genesis.2.alpha.1'
if (Test-Path -LiteralPath $dest) { throw "Will not overwrite $dest" }
if ($PSScriptRoot.StartsWith($source.FullName, [StringComparison]::OrdinalIgnoreCase)) { throw 'Extract the trial outside the Genesis I installation.' }
$engine = Join-Path $source.FullName 'rez-engine.exe'
if ((Get-FileHash -LiteralPath $engine -Algorithm SHA256).Hash -ne '875b8a9c524ec7081600f8c1bbf0547f62f0e05f154d2df71fa84750eda5a635') {
    throw 'This trial requires the original Windows x64 Genesis I engine.'
}
$files = @{}
foreach ($line in Get-Content -LiteralPath (Join-Path $PSScriptRoot 'SHADERS.sha256')) {
    if ($line -cnotmatch '^([0-9a-f]{64})  (shader-replace-amd/(?:rt-uncapped/)?[0-9a-f]{16}\.compute\.dxil)$') { throw 'Invalid shader manifest.' }
    $rel = $Matches[2]
    $hash = $Matches[1]
    if ($files.ContainsKey($rel)) { throw "Repeated shader $rel" }
    if (!(Test-Path -LiteralPath (Join-Path $source.FullName $rel) -PathType Leaf)) { throw "Incomplete AMD pack, missing $rel" }
    if ((Get-FileHash -LiteralPath (Join-Path $PSScriptRoot $rel) -Algorithm SHA256).Hash -ne $hash) { throw "Failed checksum for $rel" }
    $files[$rel] = $hash
}
if ($files.Count -ne 76 -or @($files.Keys | Where-Object { $_ -like '*/rt-uncapped/*' }).Count -ne 20) { throw 'Incomplete trial.' }
# A junction in the copy could direct a shader overwrite back to the original.
if (($source.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
    (Get-ChildItem -LiteralPath $source.FullName -Force -Recurse -Attributes ReparsePoint | Select-Object -First 1)) {
    throw 'This installer requires a regular version folder without links or junctions.'
}
$stage = Join-Path $source.Parent.FullName ('.alpha-' + [guid]::NewGuid().ToString('N'))
try {
    Copy-Item -LiteralPath $source.FullName -Destination $stage -Recurse -Force
    foreach ($rel in $files.Keys) {
        $target = Join-Path $stage $rel
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot $rel) -Destination $target -Force
        if ((Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash -ne $files[$rel]) { throw "Copy failed for $rel" }
    }
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'SHADERS.sha256') -Destination (Join-Path $stage 'GENESIS-II-ALPHA1.sha256')
    [IO.Directory]::Move($stage, $dest)
} catch {
    Write-Warning "Install stopped. If present, the incomplete staging copy is at $stage"
    throw
}
Write-Output "Installed $dest"
Write-Output 'Select v2.4.0-genesis.2.alpha.1 in Play. For rollback select v2.4.0-genesis.1.'
