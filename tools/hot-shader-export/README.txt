REZ profiled shader export

Close the game, extract this tool into a writable folder, then run
EXPORT_HOT_SHADERS.cmd. Attach the REZ-Hot-Shaders-*.zip it creates here.

This searches for the cache used by your launcher, including portable
installs and %LOCALAPPDATA%\ReZ\rez-cache. It exports up to five shader
containers named in your GPU profile. It does not launch the game,
change settings, rewrite the cache, install anything, or upload files.
It works with Windows PowerShell included in Windows; PS7 is not required.

Look for 39f0e9aeb156a61c.dxbc in the ZIP. If the cache is missing or
the tool warns that this compute shader was absent, drag the rez-cache
folder used during profiling onto EXPORT_HOT_SHADERS.cmd.
Alternatively, open PowerShell in this folder and run
  .\EXPORT_HOT_SHADERS.ps1 -CacheDirectory 'E:\path\to\rez-cache'
The correct folder contains pipelines\created-shaders.bin.

The exporter scans a length-prefixed VICPSHD1 journal and uses the same
BLAKE3 short-container hashes as the renderer. Duplicate keys use the
last complete record; incomplete final records are ignored. The output
manifest includes full hashes, byte lengths, and any requested hashes
that were not found. Existing output folders are never overwritten.

Where available, the console and manifest show DXIL stage, shader model,
LLVM bitcode size, Xbox XDAT prefix presence and the original PSV0
compute group dimensions [X, Y, Z]. These dimensions count threads
per group. The number of groups dispatched depends on the workload.
A null field means unavailable or inapplicable. Matching containers
are still exported when metadata cannot be read.

This is a diagnostic exporter, not an FPS improvement. Its purpose is to
provide the exact shader inputs needed to investigate the measured hot
passes instead of guessing at unrelated shader changes.
