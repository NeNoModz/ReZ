# Native FPS audit — experimental, not a measured FPS claim

The user authorized an intensive audit and rewrites where justified, while preserving graphics,
pacing, XeSS, FSR, road streaming and shadows. Three Astra low agents and two Astra medium agents
reviewed CPU/streaming, GPU queues, shader specialization and independent correctness.

## Strongest GPU finding: diagnostic atomics left in AMD production shaders

Six AMD ray-query shaders execute rt_count unconditionally, unlike the standard shader pack.
The helper performs a wave population count and an InterlockedAdd into a shared CPU-mapped
WRITE_BACK / L0 buffer. Its consumers are diagnostic log reports, not rendered outputs.
There are 66 source call sites; this is a source count, not a measured per-frame execution count.
The patch uses the same REZ_RT_COUNTS compile guard as the standard shader pack. Compiling with
that define restores the old helper. Rays, geometry, lighting, precision and outputs are unchanged.

## Triangle-only specialization

The host rejects procedural BLAS geometry and builds triangle descriptors only. The translator and
standard replacement pack already declare skip-procedural flags, but 242 declarations in 47 AMD
files lack them. REZ_RT_TRIANGLE_ONLY=1 at shader compilation adds the same static specialization.
It defaults off and preserves existing flags, dynamic flags, geometry and candidate-loop limits.
51 programs include the affected code; the audit includes a 52nd program with diagnostic counters.

The Windows shader audit compiles the pinned reference commit, counters-off shaders, and counters-off
plus triangle-only shaders, including existing uncapped/shadow-merge variants. It validates DXIL,
records binary sizes/static flags/atomic/wave instruction counts, checks unrelated binaries are identical,
and restores counters in a fourth mode to check exact original DXIL. Instruction counts are static
compiler evidence, not GPU time or FPS. Driver ISA, runtime hit frequency and RX 7800 XT frame times
still need measurement. No upscaler, frame-generator, quality or pacing code is changed.

## CPU changes

- Queue dependency checks avoid materializing resource Touch maps just to classify diagnostics in a
  release build; they select the same newest actual compute-flight fence. Already-waited prefixes are
  excluded only where Host::order would ignore them. Original title fence floors remain intact.
- Disjoint sorted upload ranges bypass a heap overlap sweep. Overlapping uploads keep the existing
  last-write-wins algorithm and produce the same ordered byte spans.
- Geometry buffer first-fit allocation caches an upper bound on free-run length. An unsuccessful scan
  learns the exact bound; releases raise it for merged runs. Impossible requests skip repeated scans
  without changing allocation order, addresses, memory limits, residency or streaming data.

Standalone Rust differential tests and synthetic timing tools compare the production algorithms.
Synthetic worst-case speedups are local subsystem results; they do not establish a game FPS gain.
Windows cargo tests/checks cover GPU integration and the diagnostic build.

## Shader-only A/B trial (after the validation job passes)

Extract the REZ-AMD-RT-audit artifact. Keep TRY_RT_AUDIT.ps1 beside its original/baseline/candidate
folders. On Windows run:

    ./TRY_RT_AUDIT.ps1 -Root 'D:/Games/ReZ' -Mode original
    ./TRY_RT_AUDIT.ps1 -Root 'D:/Games/ReZ' -Mode baseline
    ./TRY_RT_AUDIT.ps1 -Root 'D:/Games/ReZ' -Mode candidate

Original = pinned reference shader binaries. Baseline = diagnostic counters removed, flags unchanged.
Candidate = counters removed plus triangle-only queries. Each run makes a fresh copy of the installed
AMD shader pack and overlays only changed programs. Installed engine/shaders/settings remain intact.
The existing replacement digest keeps different shader binaries from reusing the wrong pipelines.
Shader-only trials do not include the CPU engine changes.

Warm shader/pipeline caches before measurement. Compare native rendered FPS, GPU time and frame-time
distribution over the same stationary and high-speed driving route, weather and camera. Repeat trials
in alternating order. Keep the same graphics, RT, XeSS/FSR and frame-generation settings. Check alpha
foliage, translucent shadows, roads and nearby/distant geometry. A compiled shader difference alone
cannot certify image parity or a massive FPS increase.

## First Windows evidence

Production Rust upload planning matched 20,000 randomized batches. Median planner times included
256 reverse-ordered disjoint uploads: 2,043.8 ns -> 711.5 ns; overlapping batches retain their
fallback and show noise/small overhead rather than a universal improvement. The synthetic fragmented
allocator case (1,024 holes, 4,096 impossible-fit requests) measured 4,331,500 ns -> 6,600 ns.
These measurements are from a hosted Windows CPU, not game frame times.

The first DXC run compiled all 72 program/variant entries in original, counters-off and triangle-only
modes plus 12 counters-restored binaries. Atomics fell from 225 to 93 static call sites; first-lane
checks fell from 134 to 2. Ray-query allocations remain 411. All unrelated baseline binaries and
all counters-restored binaries matched their references exactly. The initial final check failed
because it counted wave operations by an intrinsic alias rather than DXIL opcode 135; the corrected
checker has a parser regression test and re-inspects the same hashed binaries.

The isolated vector-load experiment compiled 12 variants successfully and reduced rawBufferLoad
call sites from 4,426 to 4,242 with the same ray flags and atomic/wave operations. It remains a separate
generated overlay; the shipping source pack has not adopted it.

The first GPU integration run compiled and passed 994 tests, with one pre-existing branding fixture
failure. The fixture now tests mixed-case REZ names and excludes legacy Bogdy names, with production
cache behavior unchanged. A complete rerun and diagnostics check is tracked separately.

## Completed verification

The corrected accounting job passed and rechecked every original blob hash: 132 diagnostic atomics,
132 wave population counts and 132 first-lane checks were removed across the compiled variants.
The triangle specialization keeps 411 query allocations and marks all 411 triangle-only (previously 78).
The GPU integration rerun and diagnostic compilation both passed.

Use a short ASCII package path for trials: the launcher's existing override filter accepts only printable
ASCII paths up to 260 characters. The trial helper now rejects paths outside that range instead of letting
the launcher silently fall back. Before recording a benchmark, confirm the engine logs the intended
shader folder with refused=0. The scalar/vector artifact is separate; keep its two folders beside the
latest TRY_RT_AUDIT.ps1 and select -Mode scalar or -Mode vector. Neither trial changes graphics settings.

There is still no measured game FPS number or hardware image-parity result. The strongest confirmed
finding is production diagnostic GPU work, now removed and verified in compiled shaders.
