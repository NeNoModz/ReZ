[CmdletBinding()]
param([string]$GameDirectory, [switch]$VerifyToolOnly)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$toolVersion = '0.6.0'
$archiveSha = '12377a440076b35b6f9444e397cefb3d76efac1fef098b8b46d6ef232bb74441'
$cache = Join-Path $PSScriptRoot 'tool-v0.6.0'
$archive = Join-Path $PSScriptRoot 'vicerpf-v0.6.0-windows-x64.zip'
if (![Environment]::Is64BitProcess) { throw 'Run the 64-bit Windows PowerShell supplied by Windows.' }
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
if (!(Test-Path -LiteralPath $archive -PathType Leaf)) {
    Write-Host 'Downloading the pinned vicerpf 0.6.0 reference reader (about 7 MB)...'
    Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/0x000NULL/vicerpf/releases/download/v0.6.0/vicerpf-v0.6.0-windows-x64.zip' -OutFile $archive
}
if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant() -ne $archiveSha) {
    throw 'Reference reader checksum mismatch. No downloaded program was run.'
}
# Re-extract the checked bytes rather than trusting a cached executable.
if (Test-Path -LiteralPath $cache) { Remove-Item -LiteralPath $cache -Recurse -Force }
Expand-Archive -LiteralPath $archive -DestinationPath $cache
$tools = @(Get-ChildItem -LiteralPath $cache -Recurse -File -Filter vicerpf.exe)
if ($tools.Count -ne 1) { throw 'Pinned archive does not contain one vicerpf.exe.' }
$tool = $tools[0].FullName

function Start-Reader([string[]]$NativeArguments) {
    $quoted = foreach ($value in $NativeArguments) {
        if ($value -match '["\r\n]') { throw 'Unsupported quote or newline in a reference path.' }
        '"' + ([regex]::Replace($value, '(\\+)$', '$1$1')) + '"'
    }
    $start = New-Object Diagnostics.ProcessStartInfo
    $start.FileName = $tool
    $start.Arguments = $quoted -join ' '
    $start.WorkingDirectory = Split-Path -Parent $tool
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $process = New-Object Diagnostics.Process
    $process.StartInfo = $start
    [void]$process.Start()
    return $process
}
function Read-Text([string[]]$NativeArguments) {
    $process = Start-Reader $NativeArguments
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        $process.WaitForExit()
        if ($process.ExitCode -ne 0) { throw "vicerpf failed: $($stderr.Result)" }
        return $stdout.Result
    } finally { $process.Dispose() }
}
function Read-Resource([string]$Entry, [string]$Destination) {
    $process = Start-Reader @('--exe', $gameExe, 'cat', $Entry, '--loose')
    try {
        $stderr = $process.StandardError.ReadToEndAsync()
        $file = [IO.File]::Open($Destination, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write)
        try { $process.StandardOutput.BaseStream.CopyTo($file) } finally { $file.Dispose() }
        $process.WaitForExit()
        if ($process.ExitCode -ne 0) { throw "Reference resource read failed: $($stderr.Result)" }
        $header = [IO.File]::OpenRead($Destination)
        try {
            $magic = New-Object byte[] 4
            if ($header.Length -lt 16 -or $header.Read($magic, 0, 4) -ne 4 -or [Text.Encoding]::ASCII.GetString($magic) -ne 'RSC8') {
                throw 'The native reference has no RSC8 resource header.'
            }
        } finally { $header.Dispose() }
    } finally { $process.Dispose() }
}
function Json-Lines([string]$Text) {
    foreach ($line in ($Text -split '\r?\n')) {
        if ($line.Trim().StartsWith('{')) { $line | ConvertFrom-Json }
    }
}
$version = Read-Text @('--version')
if ($version.Trim() -ne "vicerpf $toolVersion") { throw "Unexpected reader version: $version" }
if ($VerifyToolOnly) {
    $help = Read-Text @('convert', '--help')
    if (!$help.Contains('--out')) { throw 'The expected conversion command is absent.' }
    Write-Host 'REZ_REFERENCE_READER_OK: checked upstream archive, native x64 reader launches, conversion CLI present.'
    return
}
if (!$GameDirectory -and $env:REZ_GAME_DIR) { $GameDirectory = $env:REZ_GAME_DIR }
if (!$GameDirectory -and $env:LOCALAPPDATA) {
    $config = Join-Path $env:LOCALAPPDATA 'ReZ/launcher/config.json'
    if (Test-Path -LiteralPath $config -PathType Leaf) {
        $saved = Get-Content -LiteralPath $config -Raw | ConvertFrom-Json
        if ($saved.PSObject.Properties.Name -contains 'game_dir') { $GameDirectory = [string]$saved.game_dir }
    }
}
if (!$GameDirectory -or !(Test-Path -LiteralPath (Join-Path $GameDirectory 'game_scarlett_master.exe') -PathType Leaf)) {
    Add-Type -AssemblyName System.Windows.Forms
    $dialog = New-Object Windows.Forms.FolderBrowserDialog
    $dialog.Description = 'Select the MAIN GAME folder containing game_scarlett_master.exe and packs.rpf.'
    try {
        if ($dialog.ShowDialog() -ne [Windows.Forms.DialogResult]::OK) { throw 'No game folder selected.' }
        $GameDirectory = $dialog.SelectedPath
    } finally { $dialog.Dispose() }
}
$GameDirectory = [IO.Path]::GetFullPath($GameDirectory)
$gameExe = Join-Path $GameDirectory 'game_scarlett_master.exe'
if (!(Test-Path -LiteralPath $gameExe -PathType Leaf) -or !(Test-Path -LiteralPath (Join-Path $GameDirectory 'packs.rpf') -PathType Leaf)) {
    throw 'Choose the main game folder, not the launcher or mods folder.'
}
$output = Join-Path $PSScriptRoot ('REZ-Iron-Man-References-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
if (Test-Path -LiteralPath $output) { throw 'Output already exists. Run again in a second.' }
New-Item -ItemType Directory -Path $output | Out-Null
$utf8 = New-Object Text.UTF8Encoding($false)
Write-Host 'Reading the native character catalogue. Existing game files are not modified.'
$catalogue = Read-Text @('--exe', $gameExe, '--json', 'catalog', 'peds', $GameDirectory)
[IO.File]::WriteAllText((Join-Path $output 'ped-catalogue.jsonl'), $catalogue, $utf8)
$peds = @(Json-Lines $catalogue | Where-Object { $_.PSObject.Properties.Name -contains 'name' })
$selected = @()
foreach ($sex in @('male', 'female')) {
    $exact = @($peds | Where-Object { $_.name -eq "ambient_$sex" })
    $match = @($peds | Where-Object { $_.kind -eq 'human body' -and $_.name -match "(^|_)${sex}(_|$)" } | Sort-Object name)
    if ($exact.Count) { $selected += $exact[0] }
    elseif ($match.Count) { $selected += $match[0] }
}
if (!$selected.Count) {
    throw "No named humanoid base fragments found. Keep $output for diagnosis; nothing was installed."
}
$entries = @()
function Export-Entry([string]$Entry, [string]$Label) {
    if ($Label -notmatch '^[a-zA-Z0-9_+.-]+$') { throw 'Unexpected archive model name.' }
    $dir = Join-Path $output $Label
    New-Item -ItemType Directory -Path $dir | Out-Null
    $log = Read-Text @('--exe', $gameExe, 'convert', $Entry, '-o', $dir)
    [IO.File]::WriteAllText((Join-Path $dir 'convert.txt'), $log, $utf8)
    if (!(Get-ChildItem -LiteralPath $dir -Recurse -File -Filter '*.glb')) { throw "No glTF rig/model was produced for $Label." }
    Read-Resource $Entry (Join-Path $dir ([IO.Path]::GetFileName($Entry)))
    return @{ name=$Label; source=$Entry.Substring($GameDirectory.Length).TrimStart('\','/'); native_and_glb=$true }
}
foreach ($ped in $selected) {
    $name = [string]$ped.name
    Write-Host "Exporting humanoid skeleton: $name"
    $entry = Join-Path $GameDirectory "packs.rpf/packs/base/models/metaped_fragments.rpf/$name.zft"
    $entries += Export-Entry $entry $name
}
foreach ($name in @('prop_am_generator_01a', 'prop_am_compressor_01a', 'prop_am_outboard_motor_01a')) {
    $foundText = Read-Text @('--exe', $gameExe, '--json', 'find', $GameDirectory, "$name.zdr")
    $found = @(Json-Lines $foundText | Where-Object { $_.PSObject.Properties.Name -contains 'path' })
    if ($found.Count) {
        $path = [string]$found[0].path
        if (!$path.StartsWith($GameDirectory, [StringComparison]::OrdinalIgnoreCase)) { throw 'Reader returned a resource outside the selected game.' }
        Write-Host "Exporting static donor reference: $name"
        $entries += Export-Entry $path $name
    }
}
@{ reader='vicerpf 0.6.0'; reader_archive_sha256=$archiveSha; references=$entries; installed=$false;
   purpose='Native skeleton/bind and donor format inspection for REZ Iron Man. This does not install a mod.' } |
    ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $output 'reference-manifest.json') -Encoding UTF8
$archiveOutput = "$output.zip"
Compress-Archive -Path (Join-Path $output '*') -DestinationPath $archiveOutput
Write-Host "DONE: $archiveOutput" -ForegroundColor Green
Write-Host 'Send that REZ-Iron-Man-References ZIP back in the chat. No game EXE, save or password is included.'
