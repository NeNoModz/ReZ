# Genesis II AMD shadow trials

Research build for RX 7800 XT. No GPU performance or frame equivalence result yet.
Use the matching Genesis I package at 5e8c5d5 with its full AMD shader folder.
Extract the ZIP outside the installation. Run from the extracted folder in
PowerShell, changing the package path and mode as needed.

```powershell
$env:REZ_CARD_TIMES = '1'
.\TRY_RT_AUDIT.ps1 -Root 'C:\ReZ' -Mode original
```

Close the game between runs. Each launch creates a fresh copy under perf-trials
and sets REZ_SHADER_REPLACE for the launch. Confirm the override path in the
engine log before measuring. The launcher script and GPU execution have not
been exercised here. A normal launch without an override uses the original pack.

- original recompiles the 20 Genesis I shaders with the same DXC.
- baseline adds sample math, half cleanup and pixel conversion reuse.
- candidate adds contiguous buffer reads to baseline.

Compare baseline with candidate to isolate reads and original with candidate
for the total effect. Also compare the stock installed pack against original
to separate compiler changes. Use the default AMD shader modes. Warm each
configuration, rotate run order over at least five matched runs, and replay
the same shadow-heavy route at native resolution without caps, upscaling
or frame generation. Record GPU pass times, median frame time and 1% lows.
Check identical shadow masks and ray counts at matched temporal phases,
including scene edges and streaming transitions. Inspect D3D12 validation
separately for out-of-range accesses and verify XeSS, FSR, pacing and frame
generation separately. Reject regressions or gains within measurement noise.

## Evidence

DXC v1.8.2505.1, cs_6_6 -O3 -Qstrip_reflect. Across 20 AMD programs the
candidate reduced static raw load calls from 25968 to 22236 and SSA results
from 482536 to 475072. The summed component masks still request 25968 words.
Each shader kept its static trace and sample counts and both peak liveness
metrics. Actual transactions, bandwidth and hardware registers remain unknown.

Only matched adjacent scalar reads through the same raw SRV are grouped.
The scalar index is clamped before word conversion. At the maximum base
2147483584, even the fourth word starts at 2147483596, without wrapping.
Alignment remains four bytes. Address tests cover 196632 cases. They do
not establish view bounds or driver behavior for partially invalid reads.

The separate abort experiment found identical binaries for six pairs in
each of two modes. DXC already removes the unreachable tests. Exclude it.

## Rebuild from the research branch

```sh
python -m unittest discover -s tools -p test_genesis_reads.py
python tools/build_genesis_shadow.py --out ../study --dxc dxc
python tools/genesis_reads.py --out ../study --dxc dxc > ../reads.csv
python tools/genesis_abort.py --dxc dxc > ../abort.csv
python tools/package_genesis_reads.py ../study ../trial.zip
```

The ZIP includes the recorded reference CSV. Compare fresh CSVs with the
committed tables before relying on a different compiler version.
