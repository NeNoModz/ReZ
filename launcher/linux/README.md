# VIctory Bogdy Launcher on Linux (experimental)

The same launcher, with the Windows pieces switched off. It installs a release the way it does on
Windows, then starts the release's own `linux/play.sh` (Proton through umu-launcher) where Windows
starts PowerShell. It has been written without a Linux machine at hand: report what does not work.

## What it needs

- x86-64 Linux with a Vulkan driver (Mesa RADV for AMD is the first target).
- `bash` and `umu-run` (umu-launcher) in the PATH.
- GE-Proton 11-16 or newer, or Proton Experimental (Steam). The Play page shows which one a start uses;
  set `PROTONPATH` before starting the launcher, or `linux_proton` in `config.json`, to choose another.
- A release from V2.4 on: its package carries `linux/`. Older ones say so and do not start.
- Microsoft's shader compiler once: `bash linux/setup.sh --install-compiler` in the release folder.
- To build: Rust (the pinned toolchain), Node, and Tauri's packages
  (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libxdo-dev`, `libssl-dev`, `librsvg2-dev`, `libayatana-appindicator3-dev`).

## Build and install

```
cd launcher && npm ci && npm run build          # the program: src-tauri/target/release/victory-bogdy-launcher
bash linux/package.sh                            # src-tauri/target/linux-package/*.tar.gz (+ .sha256)
tar xzf VIctory-Bogdy-Launcher-*-linux-x86_64.tar.gz && bash VIctory-Bogdy-Launcher-*/install.sh
```

## Where things are

The same layout as on Windows, under `~/.local/share` (`XDG_DATA_HOME`) instead of `%LOCALAPPDATA%`:
`VIctoryBogdy/launcher/{config.json,versions/<tag>}`, `VIctoryBogdy/amd-preload-v1/logs`, `VIctoryBogdy/data`,
`VIctoryBogdy/bogdy-cache`, `VIctoryBogdy/proton` (the Proton prefix). `linux/play.sh` is told these
folders by `VICTORY_LINUX_DATA`, `VICTORY_LINUX_CACHE` and `VICTORY_LINUX_LOGS`.

## Off on Linux

The launcher's own update (the release file is the Windows program: download the new one), administrator
actions (NVIDIA profile), the Visual C++ and Direct3D 12 runtime downloads, the AMD SDK script, the
launcher's own preparation of versions before beta.23, the Windows HDR check and Windows' registry reads.
