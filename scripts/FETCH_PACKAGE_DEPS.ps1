param([Parameter(Mandatory)][string]$OutDirectory)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $OutDirectory | Out-Null
$work = Join-Path $OutDirectory 'downloads'
New-Item -ItemType Directory -Force $work | Out-Null
$archives = @(
    @('d3d12','https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.620.2/microsoft.direct3d.d3d12.1.620.2.nupkg'),
    @('fsr','https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/archive/refs/tags/v2.4.0.zip'),
    @('xess','https://github.com/intel/xess/archive/refs/tags/v3.0.2.zip'),
    @('sdl','https://github.com/libsdl-org/SDL/releases/download/release-3.4.22/SDL3-3.4.22-win32-x64.zip')
)
foreach ($archive in $archives) {
    $zip = Join-Path $work "$($archive[0]).zip"
    Invoke-WebRequest -Uri $archive[1] -OutFile $zip
    Expand-Archive -LiteralPath $zip -DestinationPath (Join-Path $work $archive[0]) -Force
}
# PACKAGE_AMD.ps1 validates every copied DLL against its existing immutable SHA-256 pins.
$mapping = @{
    'D3D12/D3D12Core.dll' = 'd3d12'
    'fsr/amd_fidelityfx_loader_dx12.dll' = 'fsr'
    'fsr/amd_fidelityfx_upscaler_dx12.dll' = 'fsr'
    'fsr/amd_fidelityfx_framegeneration_dx12.dll' = 'fsr'
    'xess/libxess.dll' = 'xess'
    'xess/libxess_fg.dll' = 'xess'
    'xess/libxell.dll' = 'xess'
    'SDL3.dll' = 'sdl'
}
$packager = Get-Content (Join-Path $PSScriptRoot 'PACKAGE_AMD.ps1') -Raw
foreach ($relative in $mapping.Keys) {
    $name = Split-Path -Leaf $relative
    $source = Join-Path $work $mapping[$relative]
    $pattern = [regex]::Escape($relative.Replace('/','\')) + "' = '([0-9a-f]{64})'"
    $match = [regex]::Match($packager, $pattern)
    if (!$match.Success) { throw "No immutable pin for $relative" }
    $pin = $match.Groups[1].Value
    $found = @(Get-ChildItem $source -Recurse -File -Filter $name | Where-Object { (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant() -eq $pin })
    if (!$found.Count) { throw "Official archives contain no pinned $relative; refusing substitution" }
    $dest = Join-Path $OutDirectory $relative
    New-Item -ItemType Directory -Force (Split-Path $dest) | Out-Null
    Copy-Item $found[0].FullName $dest
}
