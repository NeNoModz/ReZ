# Lines of V2.2 PLAY_AMD.ps1 (V2.2 test package, 2026-12-12) that hand memory choices to the engine.
$v22Keep = @{}; foreach ($n in 'REZ_KEPT_MIPS_MB','REZ_TEX_KEEP_RECENT','REZ_TEX_KEEP_FLOOR_MB','REZ_PSO_RETRY_ORIGINAL','REZ_NO_SPEED_DROP','REZ_DSTORAGE_PRIORITY','REZ_DSTORAGE_STATS','REZ_STREAM_STATS','REZ_KEEP_QUAD','REZ_QUAD_HOLD','REZ_MIP_PRECREATE','REZ_MEM_LOG','REZ_D3D12_DRED','REZ_TITLE_COUNTERS') { $v = [Environment]::GetEnvironmentVariable($n); if ($v) { $v22Keep[$n] = $v } }
foreach ($k in $v22Keep.Keys) { Set-Item "env:$k" $v22Keep[$k] }
        # layer goes by (--card-budget), both in MB, as REZ_STREAM_BUDGET_MB / REZ_CARD_BUDGET_MB.
        elseif ($k -eq 'STREAM_BUDGET_MB' -and $v -match '^\d{1,5}$') { $env:REZ_STREAM_BUDGET_MB = $v }
        elseif ($k -eq 'CARD_BUDGET_MB' -and $v -match '^\d{1,6}$') { $env:REZ_CARD_BUDGET_MB = $v }
if ($streamBudget) { $arguments += @('--stream-budget', "$streamBudget") }
if ($cardBudget) { $arguments += @('--card-budget', "$cardBudget") }
