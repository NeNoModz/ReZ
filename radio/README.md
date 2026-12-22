# REZ Spotify Car Radio

Companion `vi_radio.asi` based on c4k3ss/GTA-VI-Spotify-Radio, pinned at
`61b8dfe527c50dec7d256112fc898099414d9a6d` (MIT, 0.3.3-rc.3).
`rez-radio.patch` preserves its station clone, checked wave-player hook,
Spotify process-loopback capture, original-output attenuation/recovery,
song text and the game's subsequent radio mixing. REZ adds only a versioned
status/skip ABI, a bounded nonblocking skip queue, a process-lifetime pin for
ViceHook reload compatibility, and a managed-build self-update exclusion.
No game assets or Spotify recordings are distributed.

`BUILD_REZ_RADIO.ps1` downloads the immutable source via GitHub API, checks
every file against its upstream Git blob hash, applies the reviewed patch,
and builds/tests with upstream's pinned Rust 1.100.1. The Windows CI then
checks loading, ABI, inactive state, rejected cold skip requests and the
module pin, builds the REZ menu, and packages only the radio and menu update.

The menu's QR opens the official Spotify Connect setup page; it is explicitly
labelled as instructions, not OAuth or device authentication. Spotify desktop
is still required to decode playback. This feeds the actual game radio mixer;
no separate overlay player is supplied. See READ_ME_SPOTIFY.txt for setup.

The source uses the same 0x6af783d4 Xbox build as REZ. Its hook discovery uses
code signatures rather than the runtime executable's name. This is evidence
of likely compatibility, not an in-game proof. REZ playback, capture routing,
phone device selection and CPU/FPS overhead require a user's game test.
