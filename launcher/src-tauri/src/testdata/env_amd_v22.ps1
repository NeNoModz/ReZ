# ReZ V2.2: the engine environment that PLAY_AMD.ps1 and PREPARE_AMD.ps1 both set (dot-sourced by
# both). Every REZ_ variable outside the engine's RUNTIME_ONLY list (crates/rez-gpu/src/pipeline/manifest.rs)
# is part of the warm pipeline manifest's identity: when PREPARE and PLAY set different ones, the first start
# throws away what PREPARE made. So the switches that shape pipelines are set here, once, for both.
#
# - REZ_* the caller set (by hand or a test) that the engine reads (engine-switches.txt, generated from
#   crates/ by CHECK_SWITCHES.ps1 -Update) pass through; any other REZ_* is cleared.
# - The launcher's choices (REZ_LAUNCHER_SWITCHES="KEY=value;...") are applied, validated.
# - AMD-only values (32-lane waves, CPU set, VRAM saving) only when the card is AMD; NVIDIA and other cards
#   keep the engine's own defaults.
Set-StrictMode -Version Latest

# Set by the scripts themselves: a caller's value is not kept.
$script:BogdyOwnedSwitches = 'REZ_CACHE_DIR', 'REZ_DATA_DIR', 'REZ_GAME_DIR', 'REZ_FSR_PATH', 'REZ_DLSS_PATH'

function Get-BogdyEngineSwitch {
    <#
    .SYNOPSIS
        The REZ_ variable names the engine reads (scripts\engine-switches.txt, one per line).
    #>
    [CmdletBinding()]
    [OutputType([string[]])]
    param([Parameter(Mandatory)][string]$ScriptsDirectory)
    $list = Join-Path $ScriptsDirectory 'engine-switches.txt'
    if (!(Test-Path -LiteralPath $list -PathType Leaf)) { return [string[]]@() }
    [string[]](Get-Content -LiteralPath $list | Where-Object { $_ -match '^REZ_[A-Z0-9_]+$' })
}

function Get-BogdyGpuVendor {
    <#
    .SYNOPSIS
        AMD, NVIDIA or OTHER: the launcher's choice (GPU_VENDOR, for hybrid laptops) or REZ_GPU_VENDOR when
        given, else AMD when an AMD display adapter is present, else NVIDIA when one is, else OTHER.
    #>
    [CmdletBinding()]
    [OutputType([string])]
    param([string]$Requested)
    if ($Requested -match '^(AMD|NVIDIA)$') { return $Requested.ToUpperInvariant() }
    $ids = @()
    try { $ids = @(Get-CimInstance -ClassName Win32_VideoController -ErrorAction Stop | ForEach-Object { "$($_.PNPDeviceID)" }) } catch { $ids = @() }
    if ($ids -match 'VEN_1002') { return 'AMD' }
    if ($ids -match 'VEN_10DE') { return 'NVIDIA' }
    'OTHER'
}

function Set-BogdyEngineEnvironment {
    <#
    .SYNOPSIS
        Sets this start's REZ_ environment, the same for PLAY_AMD.ps1 and PREPARE_AMD.ps1.
    .PARAMETER Root
        The release folder (rez-engine.exe, fsr\, dlss\).
    .PARAMETER Cache
        REZ_CACHE_DIR.
    .PARAMETER Data
        REZ_DATA_DIR (saves and settings).
    .PARAMETER GameDirectory
        REZ_GAME_DIR, when known.
    .OUTPUTS
        The vendor the values were chosen for: AMD, NVIDIA or OTHER.
    #>
    [CmdletBinding()]
    [OutputType([string])]
    param(
        [Parameter(Mandatory)][string]$Root,
        [Parameter(Mandatory)][string]$Cache,
        [Parameter(Mandatory)][string]$Data,
        [string]$GameDirectory,
        # The launcher's texture room (50-97; 80 = unchanged) and texture profile. Both shape the pipeline
        # manifest identity (REZ_VRAM_TARGET_PCT, REZ_MIP_BIAS), so PLAY and PREPARE must pass the same.
        # Unset: REZ_TEXTURE_ROOM_PERCENT / REZ_TEXTURE_PROFILE from the launcher.
        [Nullable[int]]$TextureRoomPercent,
        [string]$TextureProfile
    )
    if ($null -eq $TextureRoomPercent -and "$env:REZ_TEXTURE_ROOM_PERCENT" -match '^\d{1,2}$') { $TextureRoomPercent = [int]$env:REZ_TEXTURE_ROOM_PERCENT }
    if ($null -ne $TextureRoomPercent -and ($TextureRoomPercent -lt 50 -or $TextureRoomPercent -gt 97)) { throw "TextureRoomPercent $TextureRoomPercent is outside 50-97" }
    if ([string]::IsNullOrWhiteSpace($TextureProfile)) { $TextureProfile = if ("$env:REZ_TEXTURE_PROFILE" -match '^[a-z-]{1,40}$') { $env:REZ_TEXTURE_PROFILE } else { 'default' } }
    # 1. The caller's own switches that the engine reads survive (issue #170); the rest is cleared.
    $engine = Get-BogdyEngineSwitch -ScriptsDirectory $PSScriptRoot
    $kept = @{}; $dropped = [System.Collections.Generic.List[string]]::new()
    foreach ($item in @(Get-ChildItem env:REZ_* -ErrorAction SilentlyContinue)) {
        $name = $item.Name.ToUpperInvariant()
        if ($name -in $engine -and $name -notin $script:BogdyOwnedSwitches -and "$($item.Value)" -match '^[\x20-\x7E]{1,260}$') { $kept[$name] = $item.Value }
        elseif ($name -notin $script:BogdyOwnedSwitches) { $dropped.Add($name) }
        Remove-Item "env:$($item.Name)"
    }
    if ($dropped.Count) { Write-Host "Not read by this engine, dropped: $($dropped -join ' ')" }
    foreach ($name in $kept.Keys) { Set-Item "env:$name" $kept[$name] }
    if ($kept.Count) { Write-Host "Your switches kept: $(($kept.Keys | Sort-Object | ForEach-Object { "$_=$($kept[$_])" }) -join ' ')" }

    # 2. The launcher's Play page choices (validated; the engine reads every key, CHECK_SWITCHES.ps1 checks it).
    if ($env:REZ_LAUNCHER_SWITCHES) {
        foreach ($kv in $env:REZ_LAUNCHER_SWITCHES.Split(';')) {
            $k, $v = $kv.Split('=', 2)
            if ($null -eq $v) { continue }
            if ($k -in @('XESS_FG', 'FRAME_GENERATOR', 'HDR') -and $v -match '^[A-Za-z0-9.]{1,8}$') { Set-Item "env:REZ_$k" $v }
            elseif ($k -eq 'RT' -and $v -cmatch '^(hardware|off)$') { $env:REZ_RT = $v }
            # V2.2: the launcher's render scale and frame generation are the start values the F10 menu can change
            # (REZ_<X>_DEFAULT): they no longer fix and lock the menu's rows. HDR is only sent as off (0).
            elseif ($k -eq 'UPSCALER_SCALE' -and $v -match '^[A-Za-z0-9.]{1,8}$') { $env:REZ_UPSCALER_SCALE_DEFAULT = $v }
            elseif ($k -eq 'FRAME_GENERATION' -and $v -match '^[A-Za-z0-9.]{1,8}$') { $env:REZ_FRAME_GENERATION_DEFAULT = $v }
            # The vendor whose card a hybrid laptop runs on, and NVIDIA's opt-in MFG unlocker.
            elseif ($k -eq 'GPU_VENDOR' -and $v -match '^(AMD|NVIDIA)$') { Set-Item "env:REZ_$k" $v }
            elseif ($k -eq 'MFG_UNLOCKER' -and $v -match '^[01]$') { Set-Item "env:REZ_$k" $v }
            # The vehicle camera's auto-center (on|off); auto, the launcher's default, sends nothing and leaves it to
            # the F10 menu / bindings.ini (a change there wins for the run).
            elseif ($k -eq 'VEHICLE_AUTO_CENTER' -and $v -match '^(on|off)$') { Set-Item "env:REZ_$k" $v.ToLowerInvariant() }
            elseif ($k -eq 'VEHICLE_AUTO_CENTER') { }
            elseif ($k -eq 'REVERB_BYPASS' -and $v -eq '1') { $env:REZ_REVERB_BYPASS = '1' }
            # The title's stream budget (lower only; 0 = the title's own) and the card budget the layer goes by
            # (--card-budget), both in MB: PLAY_AMD.ps1 turns them into the engine's arguments.
            elseif ($k -eq 'STREAM_BUDGET_MB' -and $v -match '^\d{1,5}$') { $env:REZ_STREAM_BUDGET_MB = $v }
            elseif ($k -eq 'CARD_BUDGET_MB' -and $v -match '^\d{1,6}$') { $env:REZ_CARD_BUDGET_MB = $v }
            # The launcher's VRAM/texture room (AMD path; the engine logs each).
            elseif ($k -in @('VRAM_TARGET_PCT', 'AMD_VRAM_PCT') -and $v -match '^\d{1,2}$') { Set-Item "env:REZ_$k" $v }
            elseif ($k -eq 'KEPT_MIPS_MB' -and $v -match '^\d{1,5}$') { $env:REZ_KEPT_MIPS_MB = $v }
            elseif ($k -eq 'INFLATE_CACHE_MB' -and $v -match '^\d{1,4}$') { $env:REZ_INFLATE_CACHE_MB = $v }
            elseif ($k -eq 'VRAM_GUARD' -and $v -match '^[01]$') { $env:REZ_VRAM_GUARD = $v }
        }
    }

    # 3. Folders and switches for every card.
    $oldCache = Join-Path (Split-Path -Parent $Cache) ('la' + 'rp-cache')
    if ((Test-Path -LiteralPath $oldCache) -and -not (Test-Path -LiteralPath $Cache)) { Rename-Item -LiteralPath $oldCache -NewName (Split-Path -Leaf $Cache) }
    $env:REZ_CACHE_DIR = $Cache
    $env:REZ_DATA_DIR = $Data
    # One spelling for PLAY and PREPARE (the value is part of the identity).
    if ($GameDirectory) { $env:REZ_GAME_DIR = (Get-Item -LiteralPath $GameDirectory -ErrorAction Stop).FullName.TrimEnd('\') }
    $env:REZ_FSR_PATH = Join-Path $Root 'fsr'
    if (Test-Path -LiteralPath (Join-Path $Root 'dlss')) { $env:REZ_DLSS_PATH = Join-Path $Root 'dlss' }
    # (REZ_DS_TRIGGERS is no longer set here: the engine's default is on and the F10 DualSense row changes it.)
    foreach ($pair in @(@('REZ_PROMPTS', 'auto'), @('REZ_PRELOAD_THREADS', 'max'))) {
        if ([string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($pair[0]))) { Set-Item "env:$($pair[0])" $pair[1] }
    }
    # The launcher's 'detail' profiles have no mip bias since V2.1; the test profiles keep -0.5 (the only
    # part of them this engine reads). Every card.
    if ($TextureProfile -notin 'default','detail','detail-and-streaming') {
        $env:REZ_MIP_BIAS = '-0.5'
        Write-Host 'Texture test: mip bias -0.5'
    }

    # 4. AMD only. A value the caller set wins (0 turns a switch off).
    $vendor = Get-BogdyGpuVendor -Requested $env:REZ_GPU_VENDOR
    if ($vendor -ne 'AMD') {
        Write-Host "Card: $vendor; the engine's own defaults (no AMD-only settings)"
        return $vendor
    }
    $amd = [ordered]@{
        # 32-lane waves: half the driver's compile time of the long compute pipelines (RX 9060 XT).
        'REZ_HOST_MAX_WAVE' = '32'
        # V1.3 CPU savings, off in the engine by default.
        'REZ_OPT_VIEW_MIRROR' = '1'
        'REZ_OPT_RELEASE_HELD' = '1'
        # V2.1 test3 (user-tested): the fed heap's queue per announcing thread and a core of its own for the
        # title's main thread; cold work skipped.
        'REZ_FEED_QUEUES' = '1'
        'REZ_CORE_THREADS' = 'main'
        'REZ_COLD_SKIP' = '1'
    }
    # V2.1 (user-tested on a 6c/12t Ryzen): 6 sub-render workers (engine: 8) on 12 logical processors or fewer.
    $logicalProcessors = [Environment]::ProcessorCount
    if ($logicalProcessors -le 12) { $amd['REZ_SUBRENDER_WORKERS'] = '6' }
    # VRAM saving (V1.8/V2.1, user-tested): kept mip levels capped at 1024 MB, card memory target 88%.
    # REZ_VRAM_SAVING=0 turns it off.
    $vramSaving = "$env:REZ_VRAM_SAVING" -notmatch '^\s*0\s*$'
    if ($vramSaving) { $amd['REZ_KEPT_MIPS_MB'] = '1024'; $amd['REZ_VRAM_TARGET_PCT'] = '88' }
    # Frame generation pacing tuning, as the tested V2.2 road profile.
    $amd['REZ_FSR_FG_PACING_TUNING'] = '1'
    foreach ($name in $amd.Keys) {
        if ([string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($name))) { Set-Item "env:$name" $amd[$name] }
    }
    # First start (PREPARE or PLAY): this release's tested settings, never written over a player's own file.
    $defaultSettings = Join-Path $PSScriptRoot 'default-settings.ini'
    $titleData = Join-Path $Data '7952987A'
    if ((Test-Path -LiteralPath $defaultSettings -PathType Leaf) -and -not (Test-Path -LiteralPath (Join-Path $titleData 'settings.ini'))) {
        $settings = Get-Content -LiteralPath $defaultSettings -Raw -Encoding UTF8
        # A screen of 1080 lines or fewer renders at its own size, not at 1440p.
        $height = 0
        try { $height = [int](Get-CimInstance Win32_VideoController -ErrorAction Stop | Measure-Object CurrentVerticalResolution -Maximum).Maximum } catch {}
        if ($height -gt 0 -and $height -le 1080) { $settings = $settings -replace '(?m)^resolution = 2560x1440', 'resolution = 1920x1080' }
        # Those picks were tested on Radeon: a GeForce keeps the engine's own for these.
        $card = ''
        try { $card = (Get-CimInstance Win32_VideoController -ErrorAction Stop).Name -join ' ' } catch {}
        if ($card -match 'NVIDIA' -and $card -notmatch 'Radeon RX') {
            $settings = $settings -replace '(?m)^(frame_generator|ray_tracing|antilag2|reflex|directional_shadow_quality|local_shadow_quality|reflection_quality) = [^\r\n]+', '$1 = default'
        }
        New-Item -ItemType Directory -Force $titleData | Out-Null
        Set-Content -LiteralPath (Join-Path $titleData 'settings.ini') -Value $settings -NoNewline -Encoding utf8NoBOM
    }
    # The output size the F10 menu saved (resolution in settings.ini). The engine reads it only from
    # REZ_RESOLUTION at the launch, and it is part of the pipeline manifest identity: PREPARE and PLAY
    # must agree. The caller's REZ_RESOLUTION wins.
    if ([string]::IsNullOrWhiteSpace($env:REZ_RESOLUTION)) {
        $resolutionIni = Get-ChildItem -LiteralPath $Data -Directory -ErrorAction SilentlyContinue |
            ForEach-Object { Join-Path $_.FullName 'settings.ini' } | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
            Sort-Object { (Get-Item -LiteralPath $_).LastWriteTime } -Descending | Select-Object -First 1
        if ($resolutionIni) {
            $line = Select-String -LiteralPath $resolutionIni -Pattern '^\s*resolution\s*=\s*(\d{3,4}x\d{3,4})\s*$' | Select-Object -Last 1
            if ($line) {
                $env:REZ_RESOLUTION = $line.Matches[0].Groups[1].Value
                Write-Host "Output size $env:REZ_RESOLUTION (F10 menu)."
            }
        }
    }
    # V2.2 preload (AMD): with 16 GB of RAM or more the pipelines drawn in
    # earlier sessions stay made and every non-depth-tested one is preloaded at the start, so nothing is made again
    # in play; 32 GB or more also keeps the quad variants. The player is held until all are made
    # (REZ_PRELOAD_HOLD, the engine's default). A value the caller set wins.
    $ramGb = [Math]::Round((Get-CimInstance -ClassName Win32_ComputerSystem -ErrorAction SilentlyContinue).TotalPhysicalMemory / 1GB)
    $preload = [ordered]@{}
    if ($ramGb -ge 16) { $preload['REZ_KEEP_DRAWN_PIPELINES'] = '1'; $preload['REZ_PRELOAD_NO_DEPTH'] = 'all' }
    if ($ramGb -ge 32) { $preload['REZ_KEEP_QUAD'] = 'all' }
    foreach ($name in $preload.Keys) {
        if ([string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($name))) { Set-Item "env:$name" $preload[$name] }
    }
    Write-Host "Preload: RAM $ramGb GB; kept drawn $(if ($env:REZ_KEEP_DRAWN_PIPELINES) { $env:REZ_KEEP_DRAWN_PIPELINES } else { 'engine default' }), no-depth $(if ($env:REZ_PRELOAD_NO_DEPTH) { $env:REZ_PRELOAD_NO_DEPTH } else { 'engine default' }), quad $(if ($env:REZ_KEEP_QUAD) { $env:REZ_KEEP_QUAD } else { 'engine default' })"
    # The launcher's "texture room %" is the card memory target as a share of the budget (the engine takes
    # 50-95). 80 is the untouched default of launchers up to 1.4.0, which always send it: target unchanged.
    if ($null -ne $TextureRoomPercent -and $TextureRoomPercent -ne 80) {
        $env:REZ_VRAM_TARGET_PCT = "$([Math]::Min([int]$TextureRoomPercent, 95))"
        Write-Host "Texture room: card memory target $env:REZ_VRAM_TARGET_PCT% of the budget"
    }
    elseif ($null -ne $TextureRoomPercent) { Write-Host 'Texture room: 80 (launcher default), target unchanged' }
    Write-Host "Card: AMD; $logicalProcessors logical processors, sub-render workers $(if ($env:REZ_SUBRENDER_WORKERS) { $env:REZ_SUBRENDER_WORKERS } else { "the engine's" }), fed-heap queues $env:REZ_FEED_QUEUES, main-thread core $env:REZ_CORE_THREADS"
    Write-Host "VRAM saving: $(if ($vramSaving) { "on (kept mips $env:REZ_KEPT_MIPS_MB MB, target $env:REZ_VRAM_TARGET_PCT%)" } else { 'off (REZ_VRAM_SAVING=0)' })"
    $vendor
}
