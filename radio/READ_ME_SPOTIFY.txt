REZ Spotify Car Radio - game audio integration test

INSTALL
1. Close the game and REZ launcher.
2. Extract this ZIP beside the active version's rez-engine.exe, merging mods.
   Keep the inner BogdyMenu-1.0.0-rez.3-victory.zip compressed.
   If you already installed an upstream vi_radio.dll, remove that old copy;
   keep only the supplied vi_radio.asi. Do not remove unrelated plugins.
3. Reopen the launcher > Mods > Install / update > ReZ Menu, then Play.
4. Open Spotify DESKTOP, sign in there, and choose music. Windows 11 required.
5. Get in a car and select Spotify on the GAME'S radio wheel.
   F2 > Spotify Car Radio shows setup, actual hook status and next/previous.

The game receives Spotify's decoded audio before its radio mixing. The game's
radio volume, car speakers, distance and effects then apply. Spotify desktop
must stay open as the decoder; its separate Windows output is lowered while
the station plays and restored afterward. No Spotify API key/password enters
REZ. This is per-app capture of Spotify only; no microphone capture is used.
If audio capture is blocked by your antivirus, the station cannot receive it.

PHONE
Use the same Spotify account on PC and phone. In Spotify on the phone, open
Devices and select the PC (use the same Wi-Fi for the first connection).
F2 > Spotify Car Radio > Phone Setup QR opens Spotify's official Connect help.
That QR is instructions, not a sign-in/pairing token. Use Spotify's own sign-in.

Keep Spotify's own volume slider at 100%, Normalize volume on Normal.
Use the GAME'S radio volume to adjust what you hear. Do not mute Spotify in
Windows' mixer: that would also mute the captured source.

VALIDATION / IF SOMETHING IS WRONG
This package has Windows build/unit/ABI checks. It has not been run in REZ's
game in this workspace. The underlying project reports runs on other runtimes.
Check F2 > Spotify Car Radio for: supported image, station, audio hook, and
audio blocks reaching the mixer. If silent or missing, attach mods/vi_radio.log
and your REZ runtime log. Do not change graphics/upscaler settings to fix audio.

The plugin stays mapped until game exit so reloading the mod menu cannot unload
live audio hooks. Restart the game after updates. The upstream updater is
disabled in this REZ build. Existing renderer, shaders, FSR/XeSS and pacing
files are not replaced. Audio overhead/FPS still need an in-game measurement.

UNINSTALL
Close the game, then remove mods/vi_radio.asi and mods/vi_radio.toml.
Leave the REZ Menu installed if you want to keep it. Remove vi_radio.* cache/log
files only if you no longer need them. If a crash left Spotify quiet, raise its
Windows mixer entry, or start the game again so the saved-volume recovery runs.

SOURCE / LICENCE
Based on c4k3ss/GTA-VI-Spotify-Radio (MIT), version 0.3.3-rc.3,
commit 61b8dfe527c50dec7d256112fc898099414d9a6d.
https://github.com/c4k3ss/GTA-VI-Spotify-Radio
REZ adds a small menu ABI, safe process-lifetime pinning and managed packaging.
Upstream MIT licence and documentation are in licenses/.
Not affiliated with Spotify or Rockstar Games.
