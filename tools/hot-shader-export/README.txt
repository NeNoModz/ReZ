REZ profiled shader export

Close the game, extract this tool into a writable folder, then run
EXPORT_HOT_SHADERS.cmd. Attach the REZ-Hot-Shaders-*.zip it creates here.

This reads the cache selected in your launcher, or the default
%LOCALAPPDATA%\ReZ\rez-cache, and exports only five original shader
containers named in your GPU profile. It does not launch the game,
change settings, rewrite the cache, install anything, or upload files.
It works with Windows PowerShell included in Windows; PS7 is not required.

If the cache is not found, open PowerShell in this folder and run:
  .\EXPORT_HOT_SHADERS.ps1 -CacheDirectory 'E:\path\to\rez-cache'
The correct folder contains pipelines\created-shaders.bin.

The exporter scans a length-prefixed VICPSHD1 journal and uses the same
BLAKE3 short-container hashes as the renderer. Duplicate keys use the
last complete record; incomplete final records are ignored. The output
manifest includes full hashes, byte lengths, and any requested hashes
that were not found. Existing output folders are never overwritten.

This is a diagnostic exporter, not an FPS improvement. Its purpose is to
provide the exact shader inputs needed to investigate the measured hot
passes instead of guessing at unrelated shader changes.
