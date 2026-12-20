[CmdletBinding()]
param([string]$GameDirectory, [switch]$VerifyToolOnly, [switch]$SuitParts)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$toolVersion = '0.6.0'
$archiveSha = '12377a440076b35b6f9444e397cefb3d76efac1fef098b8b46d6ef232bb74441'
$cache = Join-Path $PSScriptRoot 'tool-v0.6.0'
$archive = Join-Path $PSScriptRoot 'vicerpf-v0.6.0-windows-x64.zip'
$namesFile = $null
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

function Prepare-Names {
    $packed = Join-Path $PSScriptRoot 'vicerpf-names-v0.6.0.tsv.gz'
    if (!(Test-Path -LiteralPath $packed -PathType Leaf)) {
        Write-Host 'Downloading the published filename list (about 4 MB)...'
        Invoke-WebRequest -UseBasicParsing -Uri 'https://raw.githubusercontent.com/0x000NULL/vicerpf/8577dd196c24e49135ab8790611a69ed57ecb6da/names/vicerpf-names.tsv.gz' -OutFile $packed
    }
    # Verify the immutable upstream Git blob, including Git's length prefix.
    $data = [IO.File]::ReadAllBytes($packed)
    if ($data.Length -ne 4133029) { throw 'Published filename list size mismatch.' }
    $prefix = [Text.Encoding]::ASCII.GetBytes("blob $($data.Length)`0")
    $hash = [Security.Cryptography.SHA1]::Create()
    try {
        [void]$hash.TransformBlock($prefix, 0, $prefix.Length, $prefix, 0)
        [void]$hash.TransformFinalBlock($data, 0, $data.Length)
        $got = ([BitConverter]::ToString($hash.Hash)).Replace('-', '').ToLowerInvariant()
    } finally { $hash.Dispose() }
    if ($got -ne '9d9c4c3b7507d2efc5a05ed23b6f1b4d6df5169e') { throw 'Published filename list checksum mismatch.' }
    $destination = Join-Path $cache 'rez-reference-names.txt'
    $stream = [IO.File]::OpenRead($packed)
    $gzip = New-Object IO.Compression.GZipStream($stream, [IO.Compression.CompressionMode]::Decompress)
    $reader = New-Object IO.StreamReader($gzip, [Text.Encoding]::UTF8)
    $writer = New-Object IO.StreamWriter($destination, $false, (New-Object Text.UTF8Encoding($false)))
    $count = 0
    $samples = @()
    $firstName = $null
    try {
        while (($line = $reader.ReadLine()) -ne $null) {
            if (!$line -or $line.StartsWith('#')) { continue }
            $name = $line.Split([char]9)[0].Trim()
            if (!$name -or $name.Length -gt 4096 -or $name.Contains([char]0)) { throw 'Invalid published filename record.' }
            $writer.WriteLine($name)
            $count++
            if (!$firstName) { $firstName=$name }
            if ($name.StartsWith('ambient_') -and $samples.Count -lt 4) { $samples += $name }
        }
    } finally { $writer.Dispose(); $reader.Dispose(); $gzip.Dispose(); $stream.Dispose() }
    if ($count -lt 700000 -or !$firstName) { throw "Published filename list is incomplete: $count records." }
    Write-Host "Loaded $count published filenames."
    return @{ Path=$destination; Count=$count; FirstName=$firstName; BaseSamples=$samples }
}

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
    $start.StandardOutputEncoding = New-Object Text.UTF8Encoding($false)
    $start.StandardErrorEncoding = New-Object Text.UTF8Encoding($false)
    if ($namesFile) { $start.EnvironmentVariables['VICERPF_NAMES'] = $namesFile }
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
function Select-Humanoids([object[]]$Peds) {
    $humans = @($Peds | Where-Object {
        $_.PSObject.Properties.Name -contains 'name' -and
        $_.PSObject.Properties.Name -contains 'kind' -and $_.kind -eq 'human body'
    } | Sort-Object name -Unique)
    $result = @()
    foreach ($sex in @('male', 'female')) {
        # Actual published base names are ambient_malebody/femalebody. Prefer
        # those full adult bodies over their head/upper/build variants.
        $match = @($humans | Where-Object { $_.name -eq "ambient_${sex}body" })
        if (!$match.Count) { $match = @($humans | Where-Object { $_.name -eq "ambient_$sex" -or $_.name -match "(^|_)${sex}(_|$)" }) }
        if ($match.Count) { $result += $match[0] }
    }
    # The catalogue's actual classification is authoritative. Some valid base
    # names use short body/build labels rather than the words male/female.
    foreach ($human in $humans) {
        if ($result.Count -ge 2) { break }
        if (!@($result | Where-Object { $_.name -eq $human.name }).Count) { $result += $human }
    }
    return $result
}
function Get-SuitTargets {
    # Eight base slots. The head has no separate low/high entries in the reference layout.
    $fallback = [ordered]@{
        'sc_slow_demon_bodyuppergen_mr1_000_o_full' = ''
        'sc_slow_demon_bodylowergen_mr1_000_o_full' = 'c5c8a45cdcf68fe5'
        'sc_slow_demon_head_mr1_gen_000_o_full' = ''
        'sc_slow_demon_head_mr1_gen_000_o_eyes_full' = '3b4f4ef9e304fd09'
        'schelmetdemon_mr1_000_regular_ws00_full' = '186bbe4a131c81aa'
        'schornsdemon_mr1_000_regular_ws00_full' = ''
        'scloweraccsdemon_mr1_001_regular_ws00_full' = '275e4deecbabe821'
        'scupperaccsdemon_mr1_001_regular_ws00_full' = ''
    }
    foreach ($name in $fallback.Keys) {
        [pscustomobject]@{Name=$name; Alias=$fallback[$name]}
        if ($name -ne 'sc_slow_demon_head_mr1_gen_000_o_full') {
            foreach ($lod in '+hi','+lo') { [pscustomobject]@{Name=$name+$lod; Alias=''} }
        }
    }
}
function Export-SuitParts([string]$Root, [string]$OutDir, [scriptblock]$Read) {
    $targets = @(Get-SuitTargets)
    if ($targets.Count -ne 22 -or @($targets.Name | Sort-Object -Unique).Count -ne 22) { throw 'Invalid suit part list.' }
    New-Item -ItemType Directory -Path $OutDir -ErrorAction Stop | Out-Null
    $archivePath = Join-Path $Root 'packs.rpf/packs/base/models/metapeds_s.rpf'
    $rows = foreach ($target in $targets) {
        $dest = Join-Path $OutDir ($target.Name + '.zdd')
        $ok = $false
        foreach ($key in @($target.Name,$target.Alias)) {
            if (!$key) { continue }
            try {
                & $Read (Join-Path $archivePath ($key + '.zdd')) $dest
                if ((Get-Item -LiteralPath $dest).Length -le 16) { throw 'Empty part' }
                $ok = $true
                break
            } catch {
                if (Test-Path -LiteralPath $dest) { Remove-Item -LiteralPath $dest -Force }
            }
        }
        if ($ok) {
            [pscustomobject]@{name=$target.Name; available=$true; bytes=(Get-Item -LiteralPath $dest).Length; sha256=(Get-FileHash -Algorithm SHA256 -LiteralPath $dest).Hash}
        } else {
            Write-Host "Unavailable: $($target.Name)"
            [pscustomobject]@{name=$target.Name; available=$false; bytes=0; sha256=$null}
        }
    }
    $found = @($rows | Where-Object { $_.available }).Count
    [IO.File]::WriteAllText((Join-Path $OutDir 'parts.json'), (ConvertTo-Json -InputObject $rows -Depth 4))
    Compress-Archive -Path (Join-Path $OutDir '*') -DestinationPath "$OutDir.zip" -ErrorAction Stop
    Write-Host "Collected $found of 22 part references. Output $OutDir.zip"
    if (!$found) { throw 'No matching parts. Keep the diagnostic ZIP.' }
}

$version = Read-Text @('--version')
if ($version.Trim() -ne "vicerpf $toolVersion") { throw "Unexpected reader version: $version" }
$namesInfo = Prepare-Names
$namesFile = [string]$namesInfo.Path
if ($VerifyToolOnly) {
    $sample = Join-Path $cache ('Test Parts ' + [guid]::NewGuid())
    Export-SuitParts $cache $sample {
        param($entry,$dest)
        if ($entry -match 'bodylowergen' -or $entry -match '\+lo\.zdd$') { throw 'Test missing' }
        [IO.File]::WriteAllBytes($dest, [byte[]]::new(32))
    }
    $sampleRows = @(Get-Content -LiteralPath (Join-Path $sample 'parts.json') -Raw | ConvertFrom-Json | ForEach-Object { $_ } )
    $saved = @(Get-ChildItem -LiteralPath $sample -Filter '*.zdd')
    if ($saved.Count -ne 14 -or !(Test-Path -LiteralPath "$sample.zip") -or $sampleRows.Length -lt 1) { throw 'Suit part export fixture failed.' }
    Write-Host 'REZ_PARTS_TEST_OK: 22 targets, missing LODs and alias recovery checked.'
    $help = Read-Text @('convert', '--help')
    if (!$help.Contains('--out')) { throw 'The expected conversion command is absent.' }
    $fixture = @([pscustomobject]@{name='0x01234567';kind='other'}, [pscustomobject]@{name='crm_animal';kind='mammal'},
        [pscustomobject]@{name='ambient_infantbody';kind='human body'}, [pscustomobject]@{name='ambient_femalebb';kind='human body'},
        [pscustomobject]@{name='ambient_malebody';kind='human body'}, [pscustomobject]@{name='ambient_femalebody';kind='human body'})
    $selection = @(Select-Humanoids $fixture)
    if ($selection.Count -ne 2 -or $selection[0].name -ne 'ambient_malebody' -or $selection[1].name -ne 'ambient_femalebody') { throw 'Published humanoid selection check failed.' }
    $fallback = @(Select-Humanoids @([pscustomobject]@{name='ambient_m_01';kind='human body'}, [pscustomobject]@{name='ambient_f_01';kind='human body'}))
    if ($fallback.Count -ne 2) { throw 'Abbreviated humanoid selection check failed.' }
    $roundtrip = Join-Path $cache 'native-reader-names-check.tsv'
    $environment = Read-Text @('names', 'export', $roundtrip, '--all')
    if ($environment -match '^([0-9]+) names written') { $loadedNames=[int]$Matches[1] }
    else { throw 'Native reader did not report the loaded filename list.' }
    if ($loadedNames -lt 700000) { throw 'Native reader did not load the published filename list.' }
    $readerCheck = New-Object IO.StreamReader($roundtrip, [Text.Encoding]::UTF8)
    $seen = $false
    try {
        $expected = ([string]$namesInfo.FirstName).ToLowerInvariant() + [char]9
        while (($line = $readerCheck.ReadLine()) -ne $null) {
            if ($line.StartsWith($expected)) { $seen=$true; break }
        }
    } finally { $readerCheck.Dispose() }
    if (!$seen) { throw 'Native reader lost the published humanoid names.' }
    Write-Host ('REZ_REFERENCE_NAMES_OK: selected ' + (($selection | ForEach-Object {$_.name}) -join ', '))
    Write-Host 'REZ_REFERENCE_READER_OK: checked reader/list, native x64 CLI launches and loads names, catalogue selection checked.'
    return
}
if (!$GameDirectory -and $env:REZ_GAME_DIR) { $GameDirectory = $env:REZ_GAME_DIR }
if (!$GameDirectory -and $env:LOCALAPPDATA) {
    $config = Join-Path $env:LOCALAPPDATA 'ReZ/launcher/config.json'
    if (Test-Path -LiteralPath $config -PathType Leaf) {
        $saved = Get-Content -LiteralPath $config -Raw -Encoding UTF8 | ConvertFrom-Json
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
if ($SuitParts) {
    $out = Join-Path $PSScriptRoot ('REZ-Mark85-Parts-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
    if ((Test-Path -LiteralPath $out) -or (Test-Path -LiteralPath "$out.zip")) { throw 'Please run again in a second.' }
    Write-Host 'Reading character part templates. Nothing is installed.'
    Export-SuitParts $GameDirectory $out { param($entry,$dest) Read-Resource $entry $dest }
    return
}
$output = Join-Path $PSScriptRoot ('REZ-Iron-Man-References-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
if (Test-Path -LiteralPath $output) { throw 'Output already exists. Run again in a second.' }
New-Item -ItemType Directory -Path $output | Out-Null
$utf8 = New-Object Text.UTF8Encoding($false)
Write-Host 'Reading the native character catalogue. Existing game files are not modified.'
$catalogue = Read-Text @('--exe', $gameExe, '--json', 'catalog', 'peds', $GameDirectory)
[IO.File]::WriteAllText((Join-Path $output 'ped-catalogue.jsonl'), $catalogue, $utf8)
$peds = @(Json-Lines $catalogue | Where-Object { $_.PSObject.Properties.Name -contains 'name' })
$selected = @(Select-Humanoids $peds)
if (!$selected.Count) {
    @{ reader_version=$version.Trim(); loaded_names=$namesInfo.Count; reason='No named humanoid base fragments in the actual catalogue'; installed=$false } |
        ConvertTo-Json | Set-Content -LiteralPath (Join-Path $output 'diagnostic.json') -Encoding UTF8
    Compress-Archive -Path (Join-Path $output '*') -DestinationPath "$output.zip"
    throw "No named humanoid base fragments found. Send $output.zip for diagnosis; nothing was installed."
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
@{ reader='vicerpf 0.6.0'; reader_archive_sha256=$archiveSha; published_names=$namesInfo.Count; references=$entries; installed=$false;
   purpose='Native skeleton/bind and donor format inspection for REZ Iron Man. This does not install a mod.' } |
    ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $output 'reference-manifest.json') -Encoding UTF8
$archiveOutput = "$output.zip"
Compress-Archive -Path (Join-Path $output '*') -DestinationPath $archiveOutput
Write-Host "DONE: $archiveOutput" -ForegroundColor Green
Write-Host 'Send that REZ-Iron-Man-References ZIP back in the chat. No game EXE, save or password is included.'
