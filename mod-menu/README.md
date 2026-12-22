# REZ Menu 1.0.0-rez.4

F2 opens the REZ Command Center; RB + d-pad left opens it on a controller.
Navigate with arrows and Enter, go back with Backspace, and pin favourites with Tab.

| Category | Controls |
| --- | --- |
| Car & Vehicle Spawner | Categories, search, police variants, boats, aircraft, spawn inside, placement, remove previous |
| NPCs & Bodyguards | Character and animal spawner, companions, nearby NPC inspection and commands |
| Player & Movement | God mode, health, wanted level, noclip, super jump, wardrobe, character models |
| Weapons & Loadouts | Weapon browser, saved loadouts, infinite ammunition, gun modes |
| Vehicle Workshop | Repair, flip, paint, wheels, tuning, nitrous, grip, saved vehicles, Auto Drive |
| Teleport & Locations | Waypoint, coordinates, named places, bookmarks, undo |
| World & Sandbox | Time, weather, population, traffic, gravity, telekinesis, tornado, black hole and other toys |
| Camera & Scene Studio | Freecam, cinematic paths, scene presets, object editor, visual overlays |
| Advanced Spawning | Supported objects and entities by model name or hash |
| Settings & Controls | Appearance, hotkeys, reset, saved preferences, diagnostics |

The REZ Aurora refresh pairs cyan and violet accents with navy and indigo surfaces across the menu, search, controls and notifications. The header groups the REZ logo and version. Page titles, breadcrumbs, selection counts and the selected control's details have dedicated space. Lists adapt to the available height, and long control hints fit their own cells. Custom theme images, colors and optional script headings are supported.

Opening and closing ease into place. Page contents fade in, the focus highlight moves between rows and the scrollbar follows selection. Inputs take effect immediately. When Windows disables client-area animations, the menu snaps into place. The pinned ViceHook runtime stays the same.
Features are inherited from upstream and need in-game validation on REZ. Native availability depends on the game build.

## Build and install

On Windows with MSVC C++ and Windows SDK installed, run `./scripts/BUILD_REZ_MENU.ps1` from REZ.
The script checks out the exact upstream revision below, applies `rez-menu.patch`, builds the plugin,
and obtains the SHA-pinned ViceHook runtime. It fails on patch, compiler or hash errors.
The `REZ menu refresh` GitHub Actions workflow produces the menu-only ZIP and launcher installer bundle. The two archives install the same plugin.

For manual installation, close the game, extract the ZIP's `mods` folder beside `rez-engine.exe`,
and leave `ViceHook.dll` inside `mods` (the engine loads it there).
Keep one menu plugin installed at a time. Start the game and press F2.
For launcher installation, the full Windows package includes the menu archive and SHA sidecar;
the existing Mods page installs it when enabled. This preserves Off behavior and user preferences.

The existing `BogdyMenu.asi` and `BogdyMenu/` disk names are retained for launcher and saved-setting compatibility.
F2, F3, F4, F11, F12 and Home use the upstream REZ-compatible key layout; engine keys F5–F10 stay reserved.
Use the menu in story mode/offline. Back up saves before experimenting.

## Source and credits

Based on [Bogdy Menu](https://github.com/ByBogdy/bogdy-menu), revision
`c594346865102f2a3d2129fb1e003a022dfa3e76` (1.0.0), MIT, by ByBogdy and contributors;
it is based on Kerosene by ACDevkit (MIT). REZ supplies the patch, theme, navigation and packaging.
Upstream licences and notices are included in the resulting ZIP; no game files are redistributed.

For older launchers, install the replacement `ReZ-Launcher.exe` from the [rez.4 launcher repair package](https://github.com/NeNoModz/ReZ/actions/runs/50960329656/artifacts/17507086221) in the launcher folder next to `versions`. Older launchers skip updates between REZ revisions of 1.0.0. The repair includes the matching menu archive.

With the repaired launcher, extract `REZ-Menu-Launcher-Install.zip` beside the selected version's `rez-engine.exe`, leave the inner ZIP compressed, then choose Mods > Install / update > ReZ Menu. The inner archive keeps its BogdyMenu-*-victory.zip name plus matching SHA-256 so older portable launchers recognize the update. REZ does not show the obsolete advice to remove SDL3.dll; that file is part of the renderer runtime.


## Spotify Car Radio (rez.3)

F2 > Spotify Car Radio (also under Vehicle Workshop) shows the companion
radio plugin's station, hook and mixer-block status, queues next/previous
requests, opens Spotify, and displays a QR to the official Spotify Connect
setup guide. The QR is explicitly a help link, not an account pairing token.
The game wheel's Spotify station controls listening. The menu has no audio
player of its own. The companion plugin feeds the actual game's radio mixer;
see ../radio/README.md and the packaged READ_ME_SPOTIFY.txt.
