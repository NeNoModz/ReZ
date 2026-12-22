# REZ Genesis II Alpha 1

Experimental AMD shader update for the Windows Genesis I engine. Target RX 7800 XT.
This package uses the existing launcher, engine, settings and provider DLLs.
It changes 56 AMD compute shaders and supplies 20 corresponding optional
uncapped variants. It leaves other shaders, including the separate shadow
tile merge variant, in place. No game files are included.

## Install alongside Genesis I

1. Close the game and launcher. Keep the original v2.4.0-genesis.1 installation
   and allow enough disk space for a full copy of that version folder.
2. Extract the ZIP outside the installation. Open PowerShell in the extracted
   directory and run `./INSTALL_GENESIS_II.ps1`. Paste the full path to the
   v2.4.0-genesis.1 folder when prompted. The installer checks the published
   engine hash, checksums and required shader paths before creating the new copy.
3. In Play, select **v2.4.0-genesis.2.alpha.1**. Allow preparation to complete.
   Use default shader selection without a REZ_SHADER_REPLACE override.
4. Switch back by closing the game and selecting **v2.4.0-genesis.1**.
   Do not overwrite your original version or share caches manually.

## Compare

Use the same save, camera, weather, resolution and graphics settings.
Warm each version separately. Alternate versions on the same high-speed route
at least five times each. Start at native 1440p with frame generation off.
Compare real FPS, 1% and 0.1% lows, frame-time spikes, RAM and VRAM. Keep
first-run compilation separate. Check distant roads, textures, high-speed
streaming, shadows, reflections, water and underwater edges in motion.
Test XeSS, FSR, frame generation and launcher controls separately.

This is an evaluation build. Neither speed nor visual parity is established.
Require repeatable higher native FPS, equal or better quality, stable lows
and pacing, improved memory behavior, reliable streaming and all required
features before adoption. Roll back on any regression and save the log
and matching screenshots. This build makes no changes to CPU streaming.

## Build from the source checkout

Use a full Git checkout, Python 3.10+ and Microsoft DXC v1.8.2505.1 with
dxc and dxv on PATH. Run from the repository root.

```
python tools/build_genesis_ii.py REZ-Genesis-II-Alpha-1.zip
```

The experiment combines Wave32 vote changes, bounded shadow coordinates,
sample lookup arithmetic, conversion cleanup, grouped raw reads and water
mask and lighting changes. See the GENESIS_II research notes in docs.
