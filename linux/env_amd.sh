# shellcheck shell=bash
# ReZ on Linux: the same engine environment as scripts/ENV_AMD.ps1 and the parts of PLAY_AMD.ps1
# that set it. A line-for-line port: change both, or scripts/CHECK_LINUX_PARITY.ps1 fails. Sourced, not run.
#
# The caller provides:
#   hw_gpus               one "vendorid|name" line for each display adapter (1002, 10de, ...)
#   hw_vram_bytes         the largest adapter's own memory, 0: unknown
#   hw_ram_bytes          physical memory
#   hw_cpus               logical processors
#   hw_screen_height      the tallest screen, 0: unknown
#   engine_path PATH      PATH as the engine (a Windows program under Wine) reads it
# victory_dry_run=1 (play.sh --print-env): nothing is written.
# (play.sh takes them from hw.sh and common.sh; the parity test simulates them.)

rez_say() { printf '%s\n' "$*" >&2; }
rez_blank() { [[ ! ${1-} =~ [^[:space:]] ]]; }
# Case-insensitive, as PowerShell's -match: the pattern is written in lower case.
rez_match() { local s=${1-}; [[ ${s,,} =~ $2 ]]; }
# Sets NAME only when it is blank: a value the caller set wins.
rez_default() { if rez_blank "${!1-}"; then export "$1=$2"; fi; }

# The newest DATA/*/settings.ini (the F10 menu's file); nothing when there is none.
rez_newest_ini() {
    local f best=
    for f in "$1"/*/settings.ini; do
        [[ -f $f ]] || continue
        if [[ -z $best || $f -nt $best ]]; then best=$f; fi
    done
    printf '%s' "$best"
}

rez_saved_setting() { # DATA KEY
    local ini
    ini=$(rez_newest_ini "$1")
    [[ -n $ini ]] || return 0
    LC_ALL=C sed '1s/^\xEF\xBB\xBF//' "$ini" |
        sed -n -E "s/^[[:space:]]*$2[[:space:]]*=[[:space:]]*([^;#[:space:]]+).*/\1/Ip" | tail -n 1
}

# Sets MODE_CONSOLE and MODE_RESOLUTION; false for 'default' (custom) or an unknown name.
rez_picture_mode() {
    local name=${1-}
    name=${name#"${name%%[![:space:]]*}"}; name=${name%"${name##*[![:space:]]}"}
    MODE_CONSOLE= MODE_RESOLUTION=
    case ${name,,} in
        series-s-fsr|series-s) MODE_CONSOLE=series-s ;;
        1080p-to-1440p|1080p-fsr|native-1440p) MODE_CONSOLE=series-x MODE_RESOLUTION=2560x1440 ;;
        series-x) MODE_CONSOLE=series-x ;;
        *) return 1 ;;
    esac
}

rez_older_radeon() {
    local newer='rx[[:space:]]*(6|7|9)[0-9]{3}'
    local older='rx[[:space:]]*(5[0-9]{3}|[45][0-9]{2})($|[^0-9])|rx vega|radeon[[:space:]]*(\(tm\))?[[:space:]]*(pro[[:space:]]+)?(rx[[:space:]]+)?(vii|vega)|r[79] [0-9]{3}|radeon hd'
    rez_match "$1" "$newer" && return 1
    rez_match "$1" "$older"
}

rez_card_names() { hw_gpus | cut -d '|' -f 2- | tr '\n' ' '; }

# AMD, NVIDIA, INTEL (an Arc without a Radeon or GeForce of its own, experimental) or OTHER (Get-BogdyGpuVendor).
rez_gpu_vendor() { # REQUESTED
    local id name amd=0 nvidia=0 radeon=0 arc=0
    local card='radeon(\(tm\))? (rx|pro|vii)' apu='vega [0-9]+ graphics'
    if rez_match "${1-}" '^(amd|nvidia)$'; then printf '%s' "${1^^}"; return; fi
    while IFS='|' read -r id name; do
        case $id in
            1002) amd=1; if rez_match "$name" "$card" && ! rez_match "$name" "$apu"; then radeon=1; fi ;;
            10de) nvidia=1 ;;
            8086) if rez_match "$name" '(^|[^a-z])arc([^a-z]|$)'; then arc=1; fi ;;
        esac
    done < <(hw_gpus)
    if ((nvidia && !radeon)); then printf NVIDIA; elif ((arc && !radeon)); then printf INTEL; elif ((amd)); then printf AMD; else printf OTHER; fi
}

# V2.3, once: 'default' anisotropy and texture distance get the tested values (Update-BogdyTestedSetting).
rez_update_tested_setting() { # TITLE_DATA CARD_MB
    local ini=$1/settings.ini marker=$1/victory-tested-settings-v23
    local text new key value seen=0 count=1 changed=() keys=(anisotropy) values=(16x) i cr=$'\r'
    [[ ${victory_dry_run-} == 1 ]] && return 0
    [[ ${REZ_KEEP_SETTINGS-} =~ ^[[:space:]]*1[[:space:]]*$ || -e $marker || ! -f $ini ]] && return 0
    # The x keeps the trailing newlines through the command substitution.
    text=$(LC_ALL=C sed -b '1s/^\xEF\xBB\xBF//' "$ini"; printf x)
    text=${text%x}
    [[ -n $text ]] || return 0
    if (($2 >= 11264)); then keys+=(tex_lod_scale_global) values+=(1.5) count=2; fi
    for i in "${!keys[@]}"; do
        key=${keys[$i]} value=${values[$i]}
        if printf '%s' "$text" | grep -qiE "^[[:blank:]]*$key[[:blank:]]*="; then seen=$((seen + 1)); fi
        if printf '%s' "$text" | grep -qiE "^[[:blank:]]*$key[[:blank:]]*=[[:blank:]]*default[[:blank:]]*$cr?\$"; then
            new=$(printf '%s' "$text" | sed -b -E "s/^([[:blank:]]*$key[[:blank:]]*=[[:blank:]]*)default([[:blank:]]*\r?)\$/\1$value\2/I"; printf x)
            text=${new%x}
            changed+=("$key = $value")
        fi
    done
    if ((${#changed[@]})); then
        cp -- "$ini" "$ini.bak-v23"
        printf '%s' "$text" > "$ini"
        rez_say "Tested settings filled in where 'default' was: ${changed[*]} (before: settings.ini.bak-v23; F10 changes them)"
    fi
    if ((seen == count)); then : > "$marker"; fi
}

# This start's output size and ultrawide (Set-BogdyOutputSize).
rez_output_size() { # DATA
    local data=$1 ultrawide saved note current picked=0 size mode=0 height
    if rez_blank "${REZ_ULTRAWIDE-}"; then
        ultrawide=$(rez_saved_setting "$data" ultrawide)
        if rez_match "$ultrawide" '^(on|off)$'; then export REZ_ULTRAWIDE=${ultrawide,,}; else export REZ_ULTRAWIDE=auto; fi
    fi
    rez_blank "${REZ_RESOLUTION-}" || return 0
    if rez_picture_mode "${REZ_PICTURE_MODE-}"; then mode=1; fi
    saved=$(rez_saved_setting "$data" resolution)
    [[ $saved =~ ^[0-9]{3,4}x[0-9]{3,4}$ ]] || saved=
    note=$(rez_saved_setting "$data" resolution_picked)
    if [[ -n $saved && -n $note ]]; then
        if ((mode)); then
            current=${REZ_PICTURE_MODE#"${REZ_PICTURE_MODE%%[![:space:]]*}"}
            current=${current%"${current##*[![:space:]]}"}
        else current=f10; fi
        if [[ ${note,,} == "${current,,}" ]]; then picked=1; fi
    elif [[ -n $saved ]] && ! { ((mode)) && [[ -n $MODE_RESOLUTION ]]; }; then
        # No note: a size the scripts never write was picked by hand.
        [[ $saved == 2560x1440 ]] || picked=1
        if [[ $saved == 1920x1080 ]]; then
            height=$(hw_screen_height)
            if ((height > 1080)); then picked=1; else picked=0; fi
        fi
    fi
    if ((picked)); then size=$saved; elif ((mode)); then size=$MODE_RESOLUTION; else size=$saved; fi
    [[ -n $size ]] || return 0
    export REZ_RESOLUTION=$size
    if ((picked)); then export REZ_RESOLUTION_SOURCE=picked; else export REZ_RESOLUTION_SOURCE=default; fi
    rez_say "Output size $size."
}

# The launcher's Play page choices (the same keys and checks as ENV_AMD.ps1).
rez_launcher_switches() {
    local kv k v
    local -a list
    # The launcher asked for ray tracing On (rez_engine_environment gives the F10 menu's 'off' way).
    rez_rt_asked=0
    rez_blank "${REZ_LAUNCHER_SWITCHES-}" && return 0
    IFS=';' read -r -a list <<< "$REZ_LAUNCHER_SWITCHES"
    for kv in "${list[@]}"; do
        [[ $kv == *=* ]] || continue
        k=${kv%%=*} v=${kv#*=}
        k=${k^^}
        case $k in
            XESS_FG|FRAME_GENERATOR|HDR) [[ $v =~ ^[A-Za-z0-9.]{1,8}$ ]] && export "REZ_$k=$v" ;;
            RT) if [[ $v =~ ^(hardware|off)$ ]]; then export REZ_RT="$v"; if [[ $v == hardware ]]; then rez_rt_asked=1; else rez_rt_asked=0; fi; fi ;;
            # The launcher's output size: used exactly, over the picture mode's and the F10 menu's.
            RESOLUTION)
                if [[ $v =~ ^[0-9]{3,4}x[0-9]{3,4}$ ]] && rez_blank "${REZ_RESOLUTION-}"; then
                    export REZ_RESOLUTION=$v REZ_RESOLUTION_SOURCE=picked
                fi ;;
            UPSCALER_SCALE) [[ $v =~ ^[A-Za-z0-9.]{1,8}$ ]] && export REZ_UPSCALER_SCALE_DEFAULT="$v" ;;
            FRAME_GENERATION) [[ $v =~ ^[A-Za-z0-9.]{1,8}$ ]] && export REZ_FRAME_GENERATION_DEFAULT="$v" ;;
            GPU_VENDOR) rez_match "$v" '^(amd|nvidia)$' && export REZ_GPU_VENDOR="$v" ;;
            MFG_UNLOCKER) [[ $v =~ ^[01]$ ]] && export REZ_MFG_UNLOCKER="$v" ;;
            VEHICLE_AUTO_CENTER) rez_match "$v" '^(on|off)$' && export REZ_VEHICLE_AUTO_CENTER="${v,,}" ;;
            REVERB_BYPASS) [[ $v == 1 ]] && export REZ_REVERB_BYPASS=1 ;;
            ULTRAWIDE) [[ $v =~ ^(on|off)$ ]] && export REZ_ULTRAWIDE="$v" ;;
            STREAM_BUDGET_MB) [[ $v =~ ^[0-9]{1,5}$ ]] && export REZ_STREAM_BUDGET_MB="$v" ;;
            CARD_BUDGET_MB) [[ $v =~ ^[0-9]{1,6}$ ]] && export REZ_CARD_BUDGET_MB="$v" ;;
            VRAM_TARGET_PCT|AMD_VRAM_PCT) [[ $v =~ ^[0-9]{1,2}$ ]] && export "REZ_$k=$v" ;;
            KEPT_MIPS_MB) [[ $v =~ ^[0-9]{1,5}$ ]] && export REZ_KEPT_MIPS_MB="$v" ;;
            DSTORAGE_WORKERS) [[ $v =~ ^[0-9]{1,2}$ ]] && export REZ_DSTORAGE_WORKERS="$v" ;;
            INFLATE_CACHE_MB) [[ $v =~ ^[0-9]{1,4}$ ]] && export REZ_INFLATE_CACHE_MB="$v" ;;
            VRAM_GUARD) [[ $v =~ ^[01]$ ]] && export REZ_VRAM_GUARD="$v" ;;
        esac
    done
    return 0
}

# Set-BogdyEngineEnvironment. Folders are Linux paths; GAME_DIR may be empty. Sets REZ_CARD_VENDOR_IS.
rez_engine_environment() { # ROOT CACHE DATA GAME_DIR
    local root=$1 cache=$2 data=$3 game=$4 scripts=$1/scripts
    local room=${REZ_TEXTURE_ROOM_PERCENT-} profile=${REZ_TEXTURE_PROFILE-}
    [[ $room =~ ^[0-9]{1,2}$ ]] || room=
    if [[ -n $room ]]; then
        room=$((10#$room))
        ((room >= 50 && room <= 97)) || { rez_say "TextureRoomPercent $room is outside 50-97"; return 1; }
    fi
    rez_match "$profile" '^[a-z-]{1,40}$' || profile=default

    # 1. The caller's switches that the engine reads survive; the rest is cleared.
    local -A engine=() kept=()
    local -a dropped=()
    local name upper value line unprintable='[^ -~]'
    if [[ -f $scripts/engine-switches.txt ]]; then
        while IFS= read -r line || [[ -n $line ]]; do
            line=${line%$'\r'}
            [[ $line =~ ^REZ_[A-Z0-9_]+$ ]] && engine[$line]=1
        done < "$scripts/engine-switches.txt"
    fi
    # The launcher's inputs share the engine's REZ_ prefix: kept here until their readers below use them.
    local -A transport=()
    for name in REZ_LAUNCHER_SWITCHES REZ_F10_START REZ_NO_AUTO_DEPS; do
        if [[ -n ${!name-} ]]; then transport[$name]=${!name}; fi
    done
    for name in $(compgen -e); do
        upper=${name^^}
        [[ $upper == REZ_* ]] || continue
        value=${!name}
        case $upper in
            REZ_CACHE_DIR|REZ_DATA_DIR|REZ_GAME_DIR|REZ_FSR_PATH|REZ_DLSS_PATH) ;;
            # 1 to 260 printable ASCII characters (a regex bound over 255 does not compile everywhere).
            *) if [[ -n ${engine[$upper]-} && -n $value ]] && ((${#value} <= 260)) && (LC_ALL=C; [[ ! $value =~ $unprintable ]]); then
                   kept[$upper]=$value
               else dropped+=("$upper"); fi ;;
        esac
        unset "$name"
    done
    if ((${#dropped[@]})); then rez_say "Not read by this engine, dropped: ${dropped[*]}"; fi
    for name in "${!kept[@]}"; do export "$name=${kept[$name]}"; rez_say "Your switch kept: $name=${kept[$name]}"; done
    for name in "${!transport[@]}"; do export "$name=${transport[$name]}"; done

    # 2. The launcher's choices.
    rez_launcher_switches

    # 3. Folders and switches for every card.
    export REZ_CACHE_DIR REZ_DATA_DIR REZ_FSR_PATH
    REZ_CACHE_DIR=$(engine_path "$cache")
    REZ_DATA_DIR=$(engine_path "$data")
    if [[ -n $game ]]; then export REZ_GAME_DIR; REZ_GAME_DIR=$(engine_path "$game"); fi
    REZ_FSR_PATH=$(engine_path "$root/fsr")
    if [[ -e $root/dlss ]]; then export REZ_DLSS_PATH; REZ_DLSS_PATH=$(engine_path "$root/dlss"); fi
    rez_default REZ_PROMPTS auto
    rez_default REZ_PRELOAD_THREADS max
    case ${profile,,} in
        default|detail|detail-and-streaming) ;;
        *) export REZ_MIP_BIAS=-0.5; rez_say 'Texture test: mip bias -0.5' ;;
    esac

    local vendor title_data=$data/7952987A defaults=$scripts/default-settings.ini height card
    vendor=$(rez_gpu_vendor "${REZ_GPU_VENDOR-}")
    REZ_CARD_VENDOR_IS=$vendor
    if [[ -f $defaults && ! -e $title_data/settings.ini && ${victory_dry_run-} == 1 ]]; then
        rez_say "First start: $title_data/settings.ini would be written; values that come from it are not shown."
    elif [[ -f $defaults && ! -e $title_data/settings.ini ]]; then
        local -a edits=(-e '1s/^\xEF\xBB\xBF//')
        height=$(hw_screen_height)
        if ((height > 0 && height <= 1080)); then edits+=(-e 's/^resolution = 2560x1440/resolution = 1920x1080/I'); fi
        card=$(rez_card_names)
        if [[ $vendor != AMD ]] || { rez_match "$card" nvidia && ! rez_match "$card" 'radeon rx'; }; then
            edits+=(-e 's/^(upscaler|upscaler_sharpening|fsr_version|frame_generator|ray_tracing|antilag2|reflex|directional_shadow_quality|local_shadow_quality|reflection_quality|tex_lod_scale_global) = [^\r]+/\1 = default/I')
        fi
        if [[ $vendor == AMD ]] && rez_older_radeon "$card"; then edits+=(-e 's/^frame_generator = xess/frame_generator = fsr/I'); fi
        mkdir -p -- "$title_data"
        LC_ALL=C sed -b -E "${edits[@]}" "$defaults" > "$title_data/settings.ini"
        : > "$title_data/victory-tested-settings-v23"
    elif [[ $vendor == AMD ]]; then
        rez_update_tested_setting "$title_data" "$((($(hw_vram_bytes) + 524288) / 1048576))"
    fi
    rez_output_size "$data"
    # The launcher's ray tracing On: a preset the F10 menu left at 'off' gives way to the full one for this start.
    local f10_key='(^|;)!?ray_tracing=' f10=${REZ_F10_START-}
    if ((rez_rt_asked)) && [[ ! ${f10,,} =~ $f10_key ]] && [[ $(rez_saved_setting "$data" ray_tracing) == [Oo][Ff][Ff] ]]; then
        export REZ_F10_START=${f10:+$f10;}ray_tracing=full
        rez_say 'Ray tracing on (launcher): the full preset for this start (the F10 menu has it off).'
    fi
    if rez_picture_mode "${REZ_PICTURE_MODE-}"; then
        rez_say "Picture mode $REZ_PICTURE_MODE: Xbox $MODE_CONSOLE, output size ${REZ_RESOLUTION:-unchanged}."
    fi

    # 4. AMD only. A value the caller set wins (0 turns a switch off).
    if [[ $vendor != AMD ]]; then
        rez_say "Card: $vendor; the engine's own defaults (no AMD-only settings)"
        if [[ $vendor == INTEL ]]; then rez_say "Intel Arc support is experimental: not tested on an Arc card by this project."; fi
        return 0
    fi
    # Ray tracing fully off hung an RX 9060 XT (Windows): from RDNA 2 on, 'off' runs the lowest preset.
    local rt_off=0 rt_off_from_file=0 ini cards
    if rez_match "${REZ_RT-}" '^off$'; then rt_off=1; fi
    if rez_blank "${REZ_RT-}"; then
        for ini in "$data"/*/settings.ini; do
            [[ -f $ini ]] || continue
            if grep -qiE '^[[:space:]]*host_ray_tracing[[:space:]]*=[[:space:]]*off[[:space:]]*$' "$ini"; then rt_off=1; rt_off_from_file=1; fi
        done
    fi
    cards=$(rez_card_names)
    if ((rt_off)) && [[ ${REZ_RT_TRUE_OFF-} != 1 ]] && ! rez_older_radeon "$cards"; then
        export REZ_RT=hardware REZ_RT_PRESET=off
        # The off is the player's own F10 choice: the engine keeps the row at off and editable.
        if ((rt_off_from_file)); then export REZ_RT_OFF_FROM_FILE=1; fi
        rez_say 'Ray tracing off: the lowest preset (full off hangs some Radeon cards).'
    fi
    local -a amd=(
        REZ_HOST_MAX_WAVE=32
        REZ_DSTORAGE_STAGING_MB=256
        REZ_DSTORAGE_PRIORITY=above
        REZ_THIN_BOOST=highest
        REZ_THIN_REWRITE_BOOST=1
        REZ_DSTORAGE_YIELD_MS=4
        REZ_THIN_SLOW_MS=30
        REZ_FSR_FG_PROXY=0
        REZ_OPT_VIEW_MIRROR=1
        REZ_OPT_RELEASE_HELD=1
        REZ_FEED_QUEUES=1
        REZ_CORE_THREADS=main
        REZ_COLD_SKIP=1
    )
    local cpus
    cpus=$(hw_cpus)
    if ((cpus <= 12)); then amd+=(REZ_SUBRENDER_WORKERS=6); fi
    if [[ ! ${REZ_VRAM_SAVING-} =~ ^[[:space:]]*0[[:space:]]*$ ]]; then
        if (($(hw_vram_bytes) >= 15 * 1073741824)); then amd+=(REZ_KEPT_MIPS_MB=2048); else amd+=(REZ_KEPT_MIPS_MB=1024); fi
        amd+=(REZ_VRAM_TARGET_PCT=88)
    fi
    amd+=(REZ_FSR_FG_PACING_TUNING=1)
    for line in "${amd[@]}"; do rez_default "${line%%=*}" "${line#*=}"; done
    local ram_gb
    ram_gb=$((($(hw_ram_bytes) + 536870912) / 1073741824))
    if ((ram_gb >= 16)); then
        rez_default REZ_KEEP_DRAWN_PIPELINES 1
        rez_default REZ_PRELOAD_NO_DEPTH all
    fi
    if ((ram_gb >= 32)); then rez_default REZ_KEEP_QUAD all; fi
    if [[ -n $room ]] && ((room != 80)); then
        export REZ_VRAM_TARGET_PCT=$((room < 95 ? room : 95))
        rez_say "Texture room: card memory target $REZ_VRAM_TARGET_PCT% of the budget"
    fi
    rez_say "Card: AMD; $cpus logical processors, RAM $ram_gb GB"
}

# PLAY_AMD.ps1, after the environment: sets PLAY_CONSOLE, PLAY_STREAM_BUDGET, PLAY_CARD_BUDGET.
rez_play_settings() { # DATA CONSOLE
    local data=$1 mode mb card_mb ram_gb
    PLAY_CONSOLE=$2 PLAY_STREAM_BUDGET= PLAY_CARD_BUDGET=
    mode=${REZ_PICTURE_MODE-}
    rez_blank "$mode" && mode=$(rez_saved_setting "$data" picture_mode)
    case ${mode,,} in
        series-s-fsr|series-s) PLAY_CONSOLE=series-s ;;
        1080p-to-1440p|1080p-fsr|native-1440p|series-x) PLAY_CONSOLE=series-x ;;
    esac
    if [[ ${REZ_STREAM_BUDGET_MB-} =~ ^[[:space:]]*([0-9]+)[[:space:]]*$ ]]; then
        mb=$((10#${BASH_REMATCH[1]}))
        if ((mb > 0)); then PLAY_STREAM_BUDGET=$mb; fi
    elif [[ $REZ_CARD_VENDOR_IS == AMD ]]; then
        card_mb=$((($(hw_vram_bytes) + 524288) / 1048576))
        if ((card_mb > 0 && card_mb <= 6656)); then PLAY_STREAM_BUDGET=2000
        elif ((card_mb > 6656 && card_mb <= 8704)); then PLAY_STREAM_BUDGET=2500; fi
    fi
    if [[ $REZ_CARD_VENDOR_IS == AMD && ! ${REZ_PREFETCH-} =~ ^[[:space:]]*0[[:space:]]*$ ]] &&
        rez_blank "${REZ_DSTORAGE_PREFETCH_MB-}"; then
        ram_gb=$((($(hw_ram_bytes) + 536870912) / 1073741824))
        if ((ram_gb >= 32)); then export REZ_DSTORAGE_PREFETCH_MB=6144; fi
    fi
    if [[ ${REZ_CARD_BUDGET_MB-} =~ ^[[:space:]]*([0-9]+)[[:space:]]*$ ]]; then
        mb=$((10#${BASH_REMATCH[1]}))
        if ((mb >= 1024)); then PLAY_CARD_BUDGET=$mb; fi
    fi
}

# The engine's command line, as PLAY_AMD.ps1 builds it. Sets PLAY_ARGS (after rez_play_settings).
rez_play_args() { # TITLE_AS_THE_ENGINE_READS_IT INTRO(0|1)
    PLAY_ARGS=(run "$1" --execute --console "$PLAY_CONSOLE")
    if [[ -n $PLAY_STREAM_BUDGET ]]; then PLAY_ARGS+=(--stream-budget "$PLAY_STREAM_BUDGET"); fi
    if [[ -n $PLAY_CARD_BUDGET ]]; then PLAY_ARGS+=(--card-budget "$PLAY_CARD_BUDGET"); fi
    PLAY_ARGS+=(--)
    if (($2 == 0)); then PLAY_ARGS+=(-skipToIIS); fi
}
