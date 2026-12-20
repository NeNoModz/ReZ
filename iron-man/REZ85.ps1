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
$env:VICERPF_NAMES = (Prepare-Names).Path
function Run-Rpf {
    & $tool mod @args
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
    foreach($line in Get-Content (Join-Path $PSScriptRoot 'payload.sha256')){
        $hash,$rel=$line -split '  ',2
        if((Digest (Join-Path $PSScriptRoot $rel)) -ne $hash){throw "Changed file $rel"}
    }
    Run-Rpf check $GameDirectory $src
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
    $stage=Join-Path $cache 'Suit'
    Copy-Item -LiteralPath $src -Destination $stage -Recurse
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
    [IO.File]::Copy($patch,$store,$true)
    [IO.File]::Copy($patch,$live,$true)
    Write-Host 'Installed. Keep ReZ Menu selected. Press F2 in free roam.'
} catch {
    if($Mode -eq 'Enable' -and (Test-Path $backup)){Write-Warning 'Keep this folder. Use Disable to recover the saved menu.'}
    throw
} finally {
    Remove-Item -LiteralPath $cache -Recurse -Force -ErrorAction SilentlyContinue
}
