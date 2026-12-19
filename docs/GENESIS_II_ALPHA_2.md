# Genesis II Alpha 2 verification

Keep Alpha 1 on hold pending resolution of the Defender detection.
This workflow produces no download, release or installer. It checks the
engine output directory only. Any future distribution needs its own scan.

Run `python tools/genesis_alpha2.py prepare <new-directory>` from a full
clone. The tool stages committed HEAD in a disposable checkout with LF
endings. It generates 56 AMD sources for the normal Cargo shader compiler.
The expected file list includes 20 optional uncapped variants. The eight
paired-mask changes cover four programs in both modes.

The Windows workflow tests the translator, builds the Genesis engine and
checks the staged files with Defender. A runner without active protection
cannot complete the check. A passing scan cannot resolve an earlier alert.

The two experimental translator switches remain off by default. Test
`REZ_GENESIS_PREFIX=1` and `REZ_GENESIS_EMPTY_MASK=1` separately and
together on the RX 7800 XT. The switches affect translated shaders only.
The staged replacement shaders already contain the paired-mask change.
Use a separate baseline and warm the caches for each run. Record native
frame times, lows and high-speed spikes at matched settings. Compare
fixed-camera lighting, motion and shadow captures before accepting changes.
