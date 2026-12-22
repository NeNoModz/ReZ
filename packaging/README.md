> UNSIGNED BUILD: Windows may block downloaded scripts. Before extracting the
> ZIP, use Properties -> Unblock -> Apply if available. A trusted code-signing
> certificate is not configured. Unblocking does not satisfy AllSigned or
> managed signing policies. Preserve saved games/settings when re-extracting.

# ReZ Windows development package


**Extract and double-click.** This ZIP holds what is needed to play without the launcher: the program,
`SDL3.dll`, `D3D12\D3D12Core.dll` (DirectX Agility SDK 1.620.2), `fsr\` (AMD FSR SDK 2.4.0), `xess\`
(Intel XeSS SDK 3.0.2), the replacement shaders and the scripts.

1. Extract the whole ZIP (with its folders) to a folder of your own, for example `C:\ReZ`.
2. Double-click **`PLAY.cmd`**. The first time it asks for the game folder (the one holding
   `game_scarlett_master.exe`) and keeps it in `game-folder.txt`. Delete that file to choose another.
3. **`PREPARE.cmd`** makes the shaders and pipelines without the game; the next start reuses them.

You need Windows x64, a CPU with AVX2/BMI2/FMA, your own authorized game installation,
[PowerShell 7](https://aka.ms/powershell-release?tag=stable) and the
[x64 Visual C++ Redistributable](https://aka.ms/vs/17/release/vc_redist.x64.exe). ReZ gameplay validation is pending; NVIDIA support is experimental. Logs: `%LOCALAPPDATA%\ReZ\amd-preload-v1\logs`.

**Linux (experimental, untested):** started from a terminal with Proton, see `linux/README.md`.

Licences: `LICENSE` (GPL-3.0), `NOTICE.md` and `licenses\THIRD-PARTY.txt`.
