#!/usr/bin/env bash
# Installs the launcher for this user (no administrator rights): the program and icon under
# ~/.local/share/ReZ/launcher and an entry in the applications menu.
# `bash install.sh --remove` takes them away again (the game's files and caches are kept).
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
data=${XDG_DATA_HOME:-$HOME/.local/share}
[[ $data == /* ]] || { echo 'XDG_DATA_HOME must be an absolute path.' >&2; exit 1; }
dest=$data/ReZ/launcher
entry=$data/applications/victory-rez-launcher.desktop
if [[ ${1:-} == --remove ]]; then
    rm -rf -- "$dest" "$entry"
    echo 'Removed the launcher (versions, saves and caches under ~/.local/share/ReZ are kept).'
    exit 0
fi
mkdir -p -- "$dest" "$data/applications"
install -m 0755 -- "$here/victory-rez-launcher" "$dest/victory-rez-launcher"
install -m 0644 -- "$here/victory-rez-launcher.png" "$dest/victory-rez-launcher.png"
sed -e "s|@PROGRAM@|$dest/victory-rez-launcher|g" -e "s|@ICON@|$dest/victory-rez-launcher.png|g" "$here/victory-rez-launcher.desktop" > "$entry"
echo "Installed: $dest"
echo 'The game starts through bash, umu-run (umu-launcher) and Proton: see README.md.'
