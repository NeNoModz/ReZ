# ReZ 1.0 · Windows x64

[Download ReZ 1.0 Essential](https://github.com/NeNoModz/ReZ/releases/download/v1.0.0/ReZ-1.0-Windows-x64.zip) · [Release notes and SHA-256](https://github.com/NeNoModz/ReZ/releases/tag/v1.0.0)

ReZ runs your own authorized game installation. The portable ZIP includes the launcher, standard AMD engine, shaders, FSR, XeSS, frame generation support, startup scripts and required licenses. Game files, optional mods, radio, developer tools and experimental Genesis builds are separate.

## Get started

You need Windows x64, an x86-64-v3 CPU (including AVX2, BMI2 and FMA), a compatible DirectX 12 GPU, [PowerShell 7](https://aka.ms/powershell-release?tag=stable), the [Visual C++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe) and [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/). NVIDIA support is experimental.

1. Download the release ZIP above. The build is unsigned. Compare its SHA-256 with the release notes. If security software flags it, stop and report the detection.
2. Extract the entire ZIP to a new writable folder. Keep the launcher beside the versions folder. Leave your previous installation intact for rollback.
3. Open **ReZ-Launcher.exe** and select the folder containing **game_scarlett_master.exe**. Allow the first launch to prepare shaders and pipelines.

## Picture settings

Press **F10 → Picture → Resolution** to choose an output size, then restart the game. For **3200 × 1800** on a 2560 × 1440 monitor, select **Borderless**. Both sizes are 16:9. The output scales to fit, while the internal rendering resolution depends on your upscaler. If custom output cannot be applied, ReZ falls back to 2560 × 1440.

## Development

[Windows tests](https://github.com/NeNoModz/ReZ/actions/runs/51098427379) cover the workspace, launcher, startup parity and experimental renderer. In-game graphics, stability and frame rates still need hardware testing.

[Genesis V handoff](docs/GENESIS_V_HANDOFF.md) · [Genesis III](docs/GENESIS_III_HANDOFF.md) · [Command replay](docs/COMMAND_REPLAY.md) · [Provenance](PROVENANCE.md) · [GPL-3.0-or-later](LICENSE) · [Notices](NOTICE.md)
