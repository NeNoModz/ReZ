REZ Iron Man - native game reference exporter

This is a read-only reference collector, not an Iron Man installer.

1. Extract this small ZIP to its own folder. Windows PowerShell 5.1 is enough.
2. Run EXPORT_GAME_REFERENCES.cmd. It downloads the official, pinned vicerpf
   0.6.0 x64 reader (about 7 MB) and verifies its SHA-256 before launching it.
3. It uses the game folder saved in REZ. If asked, select your MAIN game
   folder containing game_scarlett_master.exe and packs.rpf.
4. Send the resulting REZ-Iron-Man-References-<time>.zip back in the chat.

It exports the available male/female humanoid base skeletons as glTF and
native resource references, plus up to three existing static prop donors.
These references let us check actual bind transforms and the game's native
model format. This does not itself make the supplied Mark 85 game-ready.

It does not install/load a mod, repack archives, change renderer/shaders,
copy the game executable, read saves, or collect account credentials.
Keep the exported game-resource references private for this development work.
If no named humanoid base is found, keep the catalogue/error for diagnosis.

Reference reader: https://github.com/0x000NULL/vicerpf/releases/tag/v0.6.0
Archive SHA-256: 12377a440076b35b6f9444e397cefb3d76efac1fef098b8b46d6ef232bb74441
