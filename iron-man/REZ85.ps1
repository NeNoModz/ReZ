param([ValidateSet("Check","Enable","Disable")][string]$Mode="Check",[string]$GameDirectory)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$toolVersion = '0.6.0'
$archiveSha = '12377a440076b35b6f9444e397cefb3d76efac1fef098b8b46d6ef232bb74441'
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
$cache = Join-Path $env:TEMP ("REZ85-" + [guid]::NewGuid())
Expand-Archive -LiteralPath $archive -DestinationPath $cache
$tools = @(Get-ChildItem -LiteralPath $cache -Recurse -File -Filter vicerpf.exe)
if ($tools.Count -ne 1) { throw 'Pinned archive does not contain one vicerpf.exe.' }
$tool = $tools[0].FullName
$writer = Join-Path $PSScriptRoot 'REZ-ZDD-Writer.exe'
if(!(Test-Path -LiteralPath $writer -PathType Leaf)){throw 'Missing REZ-ZDD-Writer.exe. Extract the complete fix over Alpha 2.'}
if((Get-FileHash -LiteralPath $writer -Algorithm SHA256).Hash -ne 'a3cf7d886b9361bb376e843fd910398e471a54500c2184c975f29f86a24a801f'){throw 'Writer hash mismatch.'}
Write-Host 'ReZ Mark 85 Alpha 2.1 | explicit RSC8 virtual and physical sizes'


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
$namesFile = (Prepare-Names).Path
$env:VICERPF_NAMES = $namesFile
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
function Run-Rpf {
    $program = $tool
    if($args[0] -in @('check','install','uninstall')){ $program = $writer }
    & $program mod @args
    if ($LASTEXITCODE) {throw "vicerpf failed during $($args[0]). See output above."}
}
$src=Join-Path $PSScriptRoot 'Suit'
$patch=Join-Path $PSScriptRoot 'BogdyMenu.asi'
$store=Join-Path $env:LOCALAPPDATA 'ReZ\mods\menu-bogdy\BogdyMenu.asi'
$backup=Join-Path $env:LOCALAPPDATA 'ReZ\Mark85-backup'
function Digest($path){(Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash}
function Restore-Menu {
    foreach($pair in @(@($store,'stored.asi'),@($live,'active.asi'))){
        $old=Join-Path $backup $pair[1]
        if((Test-Path -LiteralPath $old) -and (Test-Path -LiteralPath $pair[0]) -and ((Digest $pair[0]) -eq (Digest $patch))){
            [IO.File]::Copy($old,$pair[0],$true)
        }
    }
}
try {
    if(Get-Process -Name 'ReZ-Launcher','rez-engine','bogdy','game_scarlett_master' -ErrorAction SilentlyContinue){throw 'Close the game and launcher first.'}
    if($Mode -eq 'Disable'){
        $settings=Get-Content (Join-Path $backup 'state.json') -Raw | ConvertFrom-Json
        $mods=$settings.mods
        $live=Join-Path $mods 'BogdyMenu.asi'
        Restore-Menu
        if($settings.game -ne $GameDirectory){throw 'Select the same game as installation.'}
        if(Test-Path (Join-Path $backup 'installed')){
            Run-Rpf uninstall $GameDirectory REZ85 --mods $mods
            Remove-Item (Join-Path $backup 'installed')
        }
        $loader=Join-Path $mods 'vicerpf_mods.dll'
        $stamp=Join-Path $backup 'loader.sha'
        if((Test-Path $stamp) -and (Test-Path $loader) -and ((Digest $loader) -eq (Get-Content $stamp -Raw).Trim())){
            Move-Item -LiteralPath $loader -Destination (Join-Path $backup 'vicerpf_mods.dll')
        }
        Move-Item -LiteralPath $backup -Destination ($backup+'-'+[guid]::NewGuid())
        Write-Host 'Mark 85 disabled. Backup retained.'
        return
    }
    if(!(Test-Path -LiteralPath (Join-Path $PSScriptRoot 'payload.sha256')) -or !(Test-Path -LiteralPath $src)){
        throw 'Extract the fix inside the original Alpha 2 folder beside Suit, not in a subfolder.'
    }
    foreach($line in Get-Content (Join-Path $PSScriptRoot 'payload.sha256')){
        $hash,$rel=$line -split '  ',2
        if((Digest (Join-Path $PSScriptRoot $rel)) -ne $hash){throw "Changed file $rel"}
    }
    $stage=Join-Path $cache 'Suit'
    $relative='packs.rpf/packs/base/models/metapeds_s.rpf'
    $targetDir=Join-Path $stage $relative
    New-Item -ItemType Directory -Path $targetDir -Force | Out-Null
    $originals=Get-Content (Join-Path $PSScriptRoot 'templates.json') -Raw | ConvertFrom-Json
    foreach($t in Get-SuitTargets){
        $expected=@($originals | Where-Object {$_.name -eq $t.Name})
        if($expected.Count -ne 1){throw 'Unexpected reference list'}
        $ok=$false
        foreach($id in @($t.Name,$t.Alias)){
            if(!$id){continue}
            $tmp=Join-Path $cache ($id+'.zdd')
            try {
                Read-Resource (Join-Path (Join-Path $GameDirectory $relative) ($id+'.zdd')) $tmp
                if((Digest $tmp) -ne $expected[0].sha256){throw 'Game version or template mismatch'}
                Copy-Item -LiteralPath (Join-Path (Join-Path $src $relative) ($t.Name+'.zdd')) -Destination (Join-Path $targetDir ($id+'.zdd'))
                $ok=$true
                break
            }catch{Write-Warning "$id - $_"}
        }
        if(!$ok){throw "No verified original for $($t.Name). No mod installed."}
    }
    Write-Host 'Checking all 22 wrapped dictionaries with the ReZ writer. The game is unchanged.'
    Run-Rpf check $GameDirectory $stage
    Write-Host 'Archive check passed. This does not prove the outfit appears.'
    if($Mode -eq 'Check'){return}
    if(Test-Path $backup){throw 'Existing backup. Run Disable first.'}
    Add-Type -AssemblyName System.Windows.Forms
    $dialog=New-Object Windows.Forms.FolderBrowserDialog
    $dialog.Description='Select the test ReZ VERSION mods folder with ViceHook.dll and BogdyMenu.asi.'
    if($dialog.ShowDialog() -ne 'OK'){throw 'Cancelled.'}
    $mods=$dialog.SelectedPath
    $live=Join-Path $mods 'BogdyMenu.asi'
    foreach($file in @($store,$live,(Join-Path $mods 'ViceHook.dll'))){
        if(!(Test-Path -LiteralPath $file -PathType Leaf)){throw "Install and enable ReZ Menu first. Missing $file"}
    }
    foreach($item in 'REZ85.asi','rpf','vicerpf_mods.dll'){
        if((Test-Path (Join-Path $mods $item)) -and ($item -ne "rpf" -or @(Get-ChildItem -LiteralPath (Join-Path $mods $item) -Force).Count)){throw "Use a clean test version. Existing $item detected."}
    }
    Write-Host "Game $GameDirectory | Mods $mods | Shared menu $store"
    if((Read-Host 'This replaces the shared ReZ menu until disabled and builds a test archive. Type ENABLE to proceed') -cne 'ENABLE'){return}
    Run-Rpf init --name REZ85 --version 0.2 --game $GameDirectory $stage
    if(@((Get-Content (Join-Path $stage 'vicerpf-mod.json') -Raw|ConvertFrom-Json).files).Count -ne 22){throw 'Expected exactly 22 entries.'}
    New-Item -ItemType Directory -Path $backup | Out-Null
    Copy-Item $store (Join-Path $backup 'stored.asi')
    Copy-Item $live (Join-Path $backup 'active.asi')
    @{game=$GameDirectory;mods=$mods}|ConvertTo-Json|Set-Content (Join-Path $backup 'state.json') -Encoding UTF8
    Run-Rpf loader --yes --mods $mods
    Digest (Join-Path $mods 'vicerpf_mods.dll') | Set-Content (Join-Path $backup 'loader.sha')
    Run-Rpf install $GameDirectory $stage --mods $mods
    Set-Content (Join-Path $backup 'installed') 'REZ85'
    # Verify the actual rebuilt archive before making the gameplay menu active.
    $rebuilt=Join-Path (Join-Path $mods 'rpf') $relative
    foreach($part in Get-ChildItem -LiteralPath $targetDir -Filter '*.zdd' -File){
        $out=Join-Path $cache ('readback-'+$part.Name)
        Read-Resource (Join-Path $rebuilt $part.Name) $out
        if((Digest $part.FullName) -ne (Digest $out)){throw "Rebuilt file differs for $($part.Name). Use Disable."}
    }
    Write-Host 'Rebuilt archive readback passed for all 22 parts.'
    [IO.File]::Copy($patch,$store,$true)
    [IO.File]::Copy($patch,$live,$true)
    Write-Host 'Installed. Keep ReZ Menu selected. Press F2 in free roam.'
} catch {
    if($Mode -eq 'Enable' -and (Test-Path $backup)){Write-Warning 'Keep this folder. Use Disable to recover the saved menu.'}
    throw
} finally {
    Remove-Item -LiteralPath $cache -Recurse -Force -ErrorAction SilentlyContinue
}
