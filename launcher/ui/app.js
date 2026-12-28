// SPDX-License-Identifier: GPL-3.0-or-later
// ReZ launcher front end. Everything shown from the network is set as text, never as HTML.
const T = window.__TAURI__;
const invoke = T.core.invoke;
const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];

const STRINGS = {
  en: {
    'nav.play': 'Play', 'nav.versions': 'Versions', 'nav.settings': 'Settings', 'nav.news': 'News',
    'hero.sub': 'Experimental AMD port', 'play.version': 'Version', 'play.picture': 'Picture', 'play.button': 'PLAY',
    'pic.game': 'As the in-game menu says (F10)', 'pic.1440': '1440p (1080p scene)', 'pic.native': 'Native 1440p', 'pic.fsr': 'Series S + AMD FSR · recommended',
    'pic.s': 'Series S without FSR', 'pic.x': 'Series X (game default)', 'pic.1080fsr': '1440p (1080p scene) + AMD FSR (+FG)',
    'play.quality': 'Image quality', 'q.perf': 'Performance (AMD FSR)', 'q.native': 'Quality (native, fewer FPS)', 'q.native22': 'Quality (FSR Quality, 1/1.5)',
    'play.amdProfile': 'AMD profile', 'play.amdDefault': 'Standard', 'play.amdNitidez': 'Nitidez',
    'play.amdProfileNote': 'Sharper textures with convolution reverb disabled.',
    'play.ultrawide': 'Ultrawide (21:9, 32:9)', 'play.ultrawideAuto': 'Auto: on screens wider than 16:9', 'play.ultrawideOn': 'On: your screen\u2019s shape', 'play.ultrawideOff': 'Off', 'play.ultrawideNote': 'A resolution you pick in the F10 menu is used exactly and wins over the \u201cPicture\u201d one until you change the picture here.',
    'play.vehicleCamera': 'Vehicle camera auto-center', 'play.cameraGame': 'Use the F1 setting', 'play.cameraAuto': 'Automatic', 'play.cameraOn': 'On', 'play.cameraOff': 'Off',
    's.rt': 'Ray tracing', 'play.fg': 'Frame generation', 'fg.fsr': 'AMD FSR 2X', 'fg.xess': 'XeSS', 'fg.off': 'Off', 'settings.rtnote': 'Better light, shadows and reflections; costs about 5 FPS. The first time it prepares its shaders.',
    'settings.rtwins': 'Ray tracing is on: the test mode is not used.', 'settings.rtmissing': 'The chosen version has no ray tracing switch the launcher could turn on.',
    rtPreparing: 'Ray tracing: its shaders are prepared first (this can take a few minutes), then the game starts.',
    'versions.title': 'Versions', 'versions.all': 'All', 'versions.releases': 'Releases', 'versions.betas': 'Betas',
    'versions.installed': 'Installed', 'versions.refresh': 'Refresh', loading: 'Loading…',
    'settings.title': 'Settings', 'settings.folders': 'Folders', 'settings.game': 'Game folder (holding game_scarlett_master.exe)',
    'settings.tables': 'BCPack texture tables (yours, not included)', pick: 'Choose…', findTables: 'Find',
    'tables.copied': 'BCPack tables found and put in place: ', 'tables.ok': 'BCPack tables are fine.', 'tables.invalid': 'That file is not a valid BCPack table file (size or content). Choose your bcpack-tables.bin.', 'tables.missing': 'Your BCPack tables were not found. They do not come with the project (they cannot be redistributed): you need your own bcpack-tables.bin. Leave it in Downloads, Desktop, Documents or the game folder and press Find, or pick it with Choose….',
    'open.game': 'Open game', 'open.versions': 'Open versions', 'open.logs': 'Open logs',
    'settings.picture': 'Picture and textures', 'settings.fsrq': 'AMD FSR quality', 'q.quality': 'Quality', 'q.balanced': 'Balanced',
    'q.performance': 'Performance', 'settings.fg': 'Frame generation (FSR picture). Below 30 real FPS fast things can look double: set it to Off', off: 'Off',
    'settings.aniso': 'Texture filtering', 'aniso.game': "The game's own", 'aniso.16': '16x anisotropic',
    'settings.room': 'Room for textures (% of VRAM)', 'settings.reserve': 'VRAM reserve (MiB)',
    'mem.title': 'Memory (VRAM and RAM)', 'mem.auto': 'Automatic VRAM (the game decides; recommended)', 'mem.vram': 'Card memory target (% of VRAM)', 'mem.risk': 'Above 88 % the card can run out of memory: risk of a game or graphics hang (black screen, driver reset). Use at your own risk.', 'mem.kept': 'Kept texture levels (MB; 0 = automatic)', 'mem.stream': 'Streaming budget (MB; 0 = the game’s own, can only lower it)', 'mem.inflate': 'RAM for decompressed streaming data (MB; 0 = automatic by your RAM)', 'mem.note': 'Applied when you press PLAY on V2.2 and later. Out-of-range values are not saved.', 'mem.reset': 'Reset memory', 'mem.card': 'Card: {mb} MB of VRAM. If you set it by hand, recommended: {pct} %.', 'mem.cardunknown': 'The card’s VRAM could not be read. Recommended: {pct} %.', 'mem.range': 'Out of range: {min}-{max} MB, or 0 for automatic.',
    'settings.game.h': 'Game', 's.fps': 'FPS at the top', 's.panel': 'Stats panel', 's.full': 'Fullscreen',
    's.mouse': 'Capture the mouse', 's.ime': 'English keyboard', 's.discord': 'Discord Rich Presence',
    's.build': 'Build for your processor', 'build.auto': 'Automatic (recommended)', 'build.zen2': 'AMD Zen 2 or newer', 'build.generic': 'Generic (Intel and older AMD)',
    'build.again': 'Saved. To apply it, remove the version and install it again.', updateNow: 'Update now', updating: 'Downloading the launcher…',
    's.skip': 'Skip shader preparation', reset: 'Recommended', 'settings.note': 'These are the same settings as the in-game F1 menu.',
    'news.title': 'News',
    install: 'Install', installed: 'Installed', remove: 'Remove', notes: 'Release notes', beta: 'BETA', release: 'RELEASE',
    noZip: 'No verifiable package', downloading: 'Downloading', extracting: 'Checking and extracting',
    'chk.game': 'Game folder', 'chk.tables': 'Texture tables', 'chk.pwsh': 'PowerShell 7', 'chk.runner': 'bash and umu-run (Linux)', 'chk.proton': 'Proton / GE-Proton', 'chk.version': 'Installed version',
    noVersion: 'Install a version in "Versions"', started: 'Starting the game… its console opens.',
    saved: 'Saved', updateAvail: 'A new launcher is available: ', openReleases: 'Open downloads', removeAsk: 'Remove this installed version?',
    netErr: 'Could not reach GTAHub: ', none: 'No versions in this list.',
    latest: 'LATEST', newVersion: 'A newer version is available: ', installNew: 'Install', 'settings.exp': 'Test mode (advanced)', 'exp.none': 'None (recommended)', 'settings.expnote': 'Turns on a set of options of the chosen version to compare performance. Leave it on None to play normally.',
  },
};
// Launcher 0.1.5: profiles, auto-preparation, PC analysis, FPS summary and comparison, report, free space.
Object.assign(STRINGS.en, {
  'nav.pc': 'My PC', 'nav.perf': 'Performance', close: 'Close', yes: 'Yes', no: 'No', unknown: 'Unknown',
  'profile.label': 'Profile', 'profile.apply': 'Apply', 'profile.save': 'Save current…', 'profile.ok': 'Save', 'profile.delete': 'Delete',
  'prof.quality': 'Quality', 'prof.performance': 'Performance', 'prof.rt-pretty': 'Pretty RT', 'profile.ask': 'Profile name (keeps picture, FSR, frame generation, filtering, textures, ray tracing, image quality and HDR):',
  'profile.applied': 'Profile applied', 'profile.builtin': "The launcher's own profiles cannot be deleted.", rollback: '↩ Play the previous one: ',
  'nav.saves': 'Saved games', 'prep.compiling': 'Compiling pipelines (the long part): ', 'prep.cancel': 'Cancel', 'prep.skip': 'Play without waiting',
  'prep.cancelled': 'Preparation stopped. What was done is kept and the next time goes on from there.', 'prep.anyway': 'You can play without preparing: expect more stutters while it compiles.',
  'defaults.given': 'New default: Series S + FSR picture (or your own FSR picture) and 2X frame generation. You can change it whenever you like.',
  'pre.fsr': "AMD's FSR files are missing: without them there is no FSR and no frame generation. Download them now from GTAHub (SHA-256 checked)? Cancel starts the game without FSR.",
  'pre.fgpic': 'Frame generation is set to 2X, but the chosen picture does not use FSR, so it will not turn on. Change the picture to Series S + FSR? Cancel starts with your picture and no frame generation.',
  'pre.d3d12': "Your Windows 10 stops below Shader Model 6.6 and the game cannot draw. Download Microsoft's D3D12Core.dll 1.614 (NuGet) into this version's folder? Windows' own files are not touched.",
  'pre.d3d12.no': 'Without that file the game will most likely fail. Continue anyway?',
  'pre.rtretry': 'The components the game needs could not be downloaded (it cannot be played without them). Retry? ', 'pre.rtblock': 'PLAY blocked: game components are missing. Check your connection and press PLAY again.',
  'pre.fetching': 'Downloading and checking...', 'pre.fetched': 'Installed and checked', 'pre.fetchfail': 'It could not be installed. Start without it? ', 'pre.rtfail': 'The AMD/Microsoft DLLs could not be downloaded (check the connection): ',
  'pre.vcruntime': 'Microsoft Visual C++ 2015-2022 x64 is missing: install it from Microsoft and try again. Continue anyway?',
  'pre.cpu': 'This version is built for AMD Zen 2 or newer and your processor lacks some of its instructions: it may crash. If the version offers a generic ZIP, remove it and install it again. Continue anyway?',
  'saves.title': 'Saved games', 'saves.over': 'Start from zero', 'saves.now': 'In the game now', 'saves.copies': 'Kept copies', 'saves.keep': 'Keep a copy',
  'saves.note': 'Close the game before changing anything. Every change first keeps an automatic copy of everything (the last 10 stay); your own named copies are never removed on their own.',
  'saves.slot': 'Saved game ', 'saves.none': 'There are no saved games.', 'saves.nocopies': 'No copies yet.', 'saves.use': 'Use this one', 'saves.delete': 'Delete', 'saves.name': 'My game', 'saves.slots': ' saved game(s)', 'saves.auto': 'Automatic', 'saves.done': 'Done',
  'saves.askOver': "Start the story from zero? The saved games and the player profile are taken away (the game's settings stay). A copy is kept first.",
  'saves.importedName': 'Imported: ', 'saves.importDir': 'Import folder…', 'saves.importZip': 'Import .zip…', 'saves.play': 'Play with this', 'saves.imported': 'Saved game imported into your copies.',
  'saves.importNote': "Bring saved games from another PC or a friend: choose their saves folder (or one holding SARC0001~… folders) or a .zip. They are kept as one more copy and your game settings stay; your current saved games are not touched until you choose “Use this one” or “Play with this”.",
  'saves.askImportPlay': 'Saved game imported. Play with it now? It replaces the current saved games, which are kept first.',
  'saves.askPlay': 'Play with this copy? It replaces the current saved games (kept first) and starts the game.',
  'saves.askSlot': 'Delete this saved game? An automatic copy is kept first.', 'saves.askUse': 'Play with this copy? It replaces the current saved games, which are kept first.', 'saves.askCopy': 'Delete this copy for good? This cannot be undone.',
  'prep.start': "Preparing this mode's shaders and pipelines (first time only)…", 'prep.shaders': 'Preparing shaders: ', 'prep.pipelines': 'Preparing pipelines: ',
  'prep.translating': 'Translating shaders · ', 'prep.making': "Preparing this version's pipelines (the ones the game made before): ", 'prep.of': ' of ', 'prep.eta': ' · about ', 'prep.done': 'Prepared. Starting…', 'prep.fail': 'The preparation failed: ',
  'pc.title': 'Analyse my PC', 'pc.analyse': 'Analyse', 'pc.note': "Read with Windows' own tools (DXGI, D3D12, registry). Nothing leaves your PC.",
  'pc.hw': 'Your PC', 'pc.rec': 'Recommended for your PC', 'pc.check': 'System check', 'pc.none': 'Press Analyse.', 'pc.apply': 'Apply',
  'pc.analysing': 'Analysing…', 'pc.applied': 'Recommendation applied (ray tracing stays as you had it).',
  'f.cpu': 'Processor', 'f.gpu': 'Graphics card', 'f.driver': 'Driver', 'f.ram': 'RAM', 'f.screen': 'Display', 'f.rebar': 'Resizable BAR / SAM',
  'f.hags': 'Hardware-accelerated GPU scheduling', 'f.gamemode': 'Game Mode', 'f.disk': 'Free space (versions and caches)', 'f.win': 'Windows',
  'item.picture': 'Picture', 'item.fsr': 'AMD FSR quality', 'item.framegen': 'Frame generation', 'item.rt': 'Ray tracing', 'item.room': 'Room for textures',
  'rt.off': 'Off', 'why.picture.s': 'Series S + FSR measured best on the test PC (6 cores): the processor is the limit, and the Series S scene asks less of it.',
  'why.picture.x': 'You have {cores} cores and {vram} GB of VRAM, more than the test PC: you can try the Series X scene (1080p + FSR to 1440p). If it runs worse, go back to Series S + FSR.',
  'why.fsr.quality': 'With {vram} GB of VRAM, Quality looks better and costs little: the processor is the limit.', 'why.fsr.balanced': 'With {vram} GB of VRAM, Balanced leaves more memory for textures.',
  'why.fg.on': 'Frame generation x2 doubles the frames you see; measured on the test PC, it is the recommended choice.', 'why.fg.cpu': 'With {cores} cores the processor is the limit: frame generation x2 helps a lot to make it look smooth.',
  'why.fg.vram': 'With {vram} GB of VRAM frame generation would take memory from textures: better off.',
  'why.rt.optional': 'Optional: with {vram} GB you can turn it on in Settings for better light and reflections, for about 5 FPS.', 'why.rt.tight': 'With {vram} GB it is tight: try it only if you have performance to spare.',
  'why.rt.no': 'With less than 8 GB of VRAM ray tracing does not fit next to the textures: leave it off.',
  'why.room.full': '80 % of VRAM for textures, as measured with 16 GB.', 'why.room.low': 'With {vram} GB more VRAM is left free for the rest (fewer stutters and crashes).',
  'note.cpu.limit': 'Your processor has {cores} cores: the game will be CPU-limited (fewer real FPS). Close other programs while playing.',
  'note.ram.low': 'You have {ram} GB of RAM: below 16 GB there can be stutters and crashes. Close the browser and other programs.',
  'note.vram.unknown': 'Your VRAM could not be read: the recommendation is cautious.',
  'chk2.driver': 'Graphics driver', 'chk2.rebar': 'Resizable BAR / SAM', 'chk2.hags': 'Hardware-accelerated GPU scheduling', 'chk2.gamemode': 'Windows Game Mode',
  'chk2.disk': 'Disk space (30 GB or more)', 'chk2.tables': 'BCPack tables',
  'fix.driver': 'Your driver is from before 2025. Install the latest: AMD Software: Adrenalin Edition (amd.com/support) or NVIDIA\'s.',
  'fix.rebar': 'It looks off (or Windows does not report it). Turn it on in the BIOS: "Above 4G Decoding" and "Re-Size BAR Support" (AMD: Smart Access Memory).',
  'fix.hags': 'Turn it on in Settings → System → Display → Graphics → Change default graphics settings, then restart.',
  'fix.gamemode': 'Turn it on in Settings → Gaming → Game Mode.', 'fix.disk': 'Free some space (Settings → Free space below, or in Windows): versions and the shader cache need room.',
  'fix.tables': 'Your bcpack-tables.bin is missing: in Settings press Find or Choose…. It does not come with the project.',
  'perf.title': 'Performance', 'perf.view': 'View report', 'perf.copy': 'Copy', 'perf.issue': 'Open GTAHub issue', 'perf.compare': 'Compare installations',
  'perf.note': "Measured from the game's own log when it closes: real FPS (median of 5-second windows). Light scenes = few draws per frame (cutscenes and close shots). The report has no name, paths or identifiers, and nothing is sent by itself.",
  'perf.none': 'No measured sessions yet: play from the launcher and, when the game closes, it shows here.', 'perf.last': 'Last session', copied: 'Copied',
  'perf.noSession': 'Nothing played yet: play a few minutes with this version and the report will carry the numbers.',
  'perf.issueNote': 'GTAHub opens with the report already written: check it and submit it yourself if you want.',
  'col.version': 'Version', 'col.mode': 'Mode', 'col.sessions': 'Sessions', 'col.light': 'Light scenes', 'col.world': 'World', 'col.all': 'All', 'col.long': '>100 ms', 'col.errors': 'Errors',
  'fps.title': 'Session summary', 'fps.light': 'Real FPS in light scenes (cutscenes)', 'fps.world': 'Real FPS in the world', 'fps.all': 'Real FPS (all played)',
  'fps.long': 'Frames over 100 ms', 'fps.errors': 'Errors in the log', 'fps.minutes': 'Minutes measured', 'fps.nodata': 'No measurements were found in the log (a very short session?).',
  'clean.title': 'Free space', 'clean.note': 'Only what the launcher put there: versions not chosen, unfinished downloads and logs older than 30 days. Never the shader caches.',
  'clean.scan': 'Find', 'clean.delete': 'Delete the ticked ones', 'clean.ask': 'Delete the ticked items? This cannot be undone.', 'clean.freed': 'Freed: ', 'clean.empty': 'Nothing to free.',
  'kind.version': 'Version not chosen', 'kind.partial': 'Unfinished download', 'kind.logs': 'logs older than 30 days',
});
const lang = 'en';
try { localStorage.setItem('lang', lang); } catch {}
const t = (k) => STRINGS.en[k] ?? k;

// Safe start after a crash (V2.4 on).
Object.assign(STRINGS.en, {
  'safe.ask': 'The last session ended in a crash. Start in safe mode this time? No frame generation or Anti-Lag/Reflex, FSR 3.1 in performance mode, ray tracing at its lowest and textures one level down. This time only: your settings are not changed. \u201cNo\u201d starts as usual.',
});

// Low / Medium / High (V2.4 on).
Object.assign(STRINGS.en, {
  'lvl.low': 'Low', 'lvl.medium': 'Medium', 'lvl.high': 'High', 'lvl.recommended': 'Recommended for your PC',
  'lvl.note': 'A starting point by your PC\u2019s and card\u2019s memory, not a measurement. It changes only what is listed and only when you press; the rest stays as it is.',
  'lvl.ask': 'Set the {level} level? It changes: {changes}. If the picture changes, pipelines have to be prepared again.',
});

// "Create report" (ZIP).
Object.assign(STRINGS.en, {
  'report.zip': 'Create report (ZIP)', 'report.making': 'Creating the report…', 'report.done': 'Report created: {path}',
  'report.ask': 'Create a ZIP with the logs of the last sessions, the launcher and game settings and the PC facts (GPU, driver, memory, processor and Windows)? User names, email addresses and keys are removed; no game files or saved games are in it. It is not sent anywhere: it is saved in Documents and you decide who gets it.',
});

// Game menu (F10) options of the Play page (V2.4 on).
Object.assign(STRINGS.en, {
  'ownedAddons.label': 'I own the Ultimate Edition content',
  'ownedAddons.note': 'Compatibility for legitimately purchased content only. This is your declaration; it does not verify purchases or accounts.',
  'hdr.auto': 'Automatic (as Windows says)', 'hdr.on': 'Always on', 'hdr.off': 'Off (SDR)',
  'hdr.windowsOff': 'Windows HDR is off: the game will run in SDR. Turn it on in Settings > System > Display.',
  'fg.needsUpscaler': 'No frame generation without an upscaler: this picture turns it off. Choose AMD FSR or XeSS under \u201cMore game menu options\u201d.',
  'f10.title': 'More game menu options (F10)', 'f10.count': '{n} chosen', 'f10.reset': 'Everything as in the game menu',
  'f10.note': 'What you leave \u201cas in the game menu\u201d is not touched. What you choose here is applied at every start; in the game F10 can change it for that session.',
  'f10.g.picture': 'Display', 'f10.g.upscaling': 'Upscaling', 'f10.g.latency': 'Latency', 'f10.g.performance': 'Performance', 'f10.g.detail': 'Textures and detail',
  'f10.g.rt': 'Ray tracing', 'f10.g.effects': 'Picture effects', 'f10.g.game': 'Game', 'f10.g.other': 'Other', 'f10.g.controller': 'DualSense controller',
  'f10.k.resolution': 'Resolution', 'f10.k.display_mode': 'Window mode', 'f10.k.vsync': 'V-Sync', 'f10.k.frame_rate': 'Frame-rate cap', 'f10.k.exposure': 'Exposure (EV)', 'f10.k.gamma': 'Gamma (15 = the game\u2019s)',
  'f10.k.upscaler': 'Upscaler', 'f10.k.upscaler_mode': 'Upscaler mode', 'f10.k.upscaler_sharpening': 'Upscaler sharpening', 'f10.k.fsr_version': 'AMD FSR version', 'f10.k.upscaler_sharpener': 'DLSS sharpener', 'f10.k.ray_reconstruction': 'Ray Reconstruction', 'f10.k.dlss_preset': 'DLSS preset',
  'f10.k.antilag2': 'AMD Anti-Lag 2', 'f10.k.antilag2_max_fps': 'Anti-Lag 2 frame limit', 'f10.k.reflex': 'NVIDIA Reflex',
  'f10.k.fps_mode': 'FPS mode', 'f10.k.crowd_density': 'Crowd density', 'f10.k.traffic_density': 'Traffic density', 'f10.k.draw_scale': 'Draw distance',
  'f10.k.texture_detail': 'Texture detail', 'f10.k.anisotropy': 'Anisotropic filtering', 'f10.k.lod_scale': 'Object detail distance',
  'f10.k.lighting_vrs': 'Lighting shading rate', 'f10.k.upscaler_mip_bias': 'Upscaler texture LOD bias',
  'f10.k.ray_tracing': 'Ray tracing level', 'f10.k.rt_directional_shadows': 'Ray-traced sun shadows', 'f10.k.rt_local_shadows': 'Ray-traced local shadows',
  'f10.k.global_illumination_quality': 'Global illumination and reflections',
  'f10.k.motion_blur': 'Motion blur', 'f10.k.depth_of_field': 'Depth of field', 'f10.k.vignette': 'Vignette', 'f10.k.aim_vignette': 'Aim and speed vignette', 'f10.k.dark_edges': 'Dark screen edges', 'f10.k.heat_haze': 'Heat haze',
  'f10.k.first_person': 'First-person view', 'f10.k.first_person_fov': 'First-person field of view', 'f10.k.weather_fix': 'Dynamic weather fix',
  'f10.k.discord_presence': 'Discord presence', 'f10.k.panel_scale': 'F9 overlay size',
  'f10.k.ds_triggers': 'Adaptive triggers', 'f10.k.ds_haptics': 'Haptics', 'f10.k.ds_lightbar': 'Lightbar', 'f10.k.ds_strength_left': 'Left trigger strength', 'f10.k.ds_strength_right': 'Right trigger strength',
  'f10.n.resolution': 'Wins over \u201cPicture\u201d. Changing it prepares pipelines again.', 'f10.n.upscaler_mode': 'Takes the place of \u201cImage quality\u201d.', 'f10.n.antilag2': 'It cost some FPS in testing (V1.4).',
  'f10.n.fps_mode': 'On: 60% of people and cars and cheaper effects. Max: about 40%.', 'f10.n.dark_edges': 'Experimental: if square blocks show, turn it back on.', 'f10.n.first_person': 'F7 also toggles it. Game 1.0.2.1 only.',
  'f10.v.off': 'Off', 'f10.v.on': 'On', 'f10.v.borderless': 'Borderless (full screen)', 'f10.v.windowed': 'Windowed', 'f10.v.unlimited': 'Unlimited',
  'f10.v.fsr': 'AMD FSR', 'f10.v.xess': 'Intel XeSS', 'f10.v.dlss': 'NVIDIA DLSS', 'f10.v.upscaler.off': 'The game\u2019s (TAAU)', 'f10.v.native': 'Native', 'f10.v.ultra quality': 'Ultra quality', 'f10.v.quality': 'Quality', 'f10.v.balanced': 'Balanced', 'f10.v.performance': 'Performance', 'f10.v.ultra performance': 'Ultra performance',
  'f10.v.rcas': 'AMD RCAS', 'f10.v.cas': 'AMD CAS', 'f10.v.boost': 'On + Boost', 'f10.v.max': 'Max', 'f10.v.full': 'Full', 'f10.v.lite': 'Lite', 'f10.v.1 level down': '1 level down', 'f10.v.2 levels down': '2 levels down',
  'f10.v.low': 'Low', 'f10.v.medium': 'Medium', 'f10.v.high': 'High', 'f10.v.ultra': 'Ultra', 'f10.v.auto': 'Automatic', 'f10.v.strong': 'Strong', 'f10.v.weak': 'Weak',
  'f10.v.global_illumination_quality.high': 'High · Half-resolution reflections',
  'f10.v.global_illumination_quality.ultra': 'Ultra · Full-resolution reflections',
  'f10.v.auto-soft': 'Automatic (mild)',
  'f10.v.blue': 'Blue', 'f10.v.red': 'Red', 'f10.v.amber': 'Amber', 'f10.v.magenta': 'Magenta', 'f10.v.white': 'White',
});

// Display the launcher's English messages without translation.
const errText = (e) => String(e);

let state = null;
let releases = [];
let releasesStatus = 'idle';
let releaseError = '';
let filter = 'all';
const busy = new Set();

function applyLang() {
  document.documentElement.lang = lang;
  $$('[data-i18n]').forEach((el) => { el.textContent = t(el.dataset.i18n); });
  $$('[data-i18n-ph]').forEach((el) => { el.placeholder = t(el.dataset.i18nPh); });
  renderChecks(); renderReleases(); renderProfiles(); renderAnalysis(); renderPerf(); renderSaves(); renderCache(); renderPreplay(); renderSizes(); renderStorage(); renderGpu(); renderPlayNotes(); renderF10();
}

// Pictures that turn the PC upscaler off (engine PICTURE_MODES): frame generation needs one.
const NO_UPSCALER_PICTURES = ['series-s', '1080p-to-1440p', 'native-1440p', 'series-x'];

function renderPlayNotes() {
  if (!state) return;
  $('#play-hdr-note').hidden = !(state.windows_hdr === false && state.launcher_switches && !state.config.hdr_off);
  const upscaler = state.f10?.length ? (state.config.f10?.upscaler || '') : '';
  const off = upscaler === 'off' || (!upscaler && state.picture_modes && NO_UPSCALER_PICTURES.includes(state.config.own_picture));
  const fg = state.gpu?.supported && state.gpu.vendor === 'NVIDIA' ? '' : state.config.frame_generator;
  $('#play-fg-note').hidden = !(off && (fg === 'fsr' || fg === 'xess'));
}

const f10Text = (key, fallback) => (t(key) === key ? fallback : t(key));
const f10Value = (row, value) => f10Text(`f10.v.${row}.${value}`, f10Text(`f10.v.${value}`, value));

// The rows the launcher's backend says work with this version and card; the first choice of each
// sends nothing.
Object.assign(STRINGS.en, { 'f10.search': 'Find a setting', 'f10.empty': 'No matching settings.' });

const presetNames = { low: 'Max FPS', performance: 'Performance', medium: 'Balanced', high: 'Quality' };
let graphicsPresets = [];
let graphicsPreset = null;
let graphicsRequest = 0;

function graphicsContext() {
  if (!state?.f10?.length) return '';
  return JSON.stringify([state.config.selected, state.gpu?.vendor, state.f10]);
}

async function loadGraphicsPresets() {
  const context = graphicsContext();
  const request = ++graphicsRequest;
  graphicsPreset = null;
  graphicsPresets = [];
  renderGraphicsSummary();
  if (!context) return;
  try {
    const levels = await invoke('preset_levels');
    if (request !== graphicsRequest || context !== graphicsContext()) return;
    graphicsPresets = levels;
    renderGraphicsSummary();
    filterF10();
  } catch { /* Existing overrides work independently of suggested presets. */ }
}

function renderGraphicsSummary() {
  if (!state) return;
  const strip = $('#graphics-presets');
  strip.hidden = !graphicsPresets.length;
  strip.replaceChildren();
  for (const preset of graphicsPresets) {
    const button = el('button', 'graphics-preset');
    button.type = 'button';
    button.setAttribute('aria-pressed', String(graphicsPreset === preset));
    button.append(el('strong', '', presetNames[preset.level] || t(`lvl.${preset.level}`)));
    if (preset.recommended) button.append(el('span', '', 'Recommended for this PC'));
    button.onclick = () => { graphicsPreset = preset; renderGraphicsSummary(); filterF10(); };
    strip.append(button);
  }
  if (graphicsPresets.length) {
    const custom = el('button', 'graphics-preset');
    custom.type = 'button';
    custom.setAttribute('aria-pressed', String(!graphicsPreset));
    custom.append(el('strong', '', 'Custom'));
    custom.onclick = () => { graphicsPreset = null; renderGraphicsSummary(); };
    strip.append(custom);
  }

  const chosen = state.config.f10 || {};
  const groups = overrideRoutes[activeRoute];
  const saved = (state.f10 || []).filter((row) => (!groups || groups.includes(row.group)) && row.values.includes(chosen[row.key]));
  const values = graphicsPreset ? graphicsPreset.options : saved.map((row) => [row.key, chosen[row.key]]);
  const facts = $('#graphics-summary-facts');
  facts.replaceChildren();
  const put = (label, value) => facts.append(el('dt', '', label), el('dd', '', value));
  if (graphicsPreset) {
    put(t('play.picture'), t(PICTURE_KEYS[graphicsPreset.picture] || graphicsPreset.picture));
    put(t('s.rt'), t(graphicsPreset.ray_tracing ? 'f10.v.on' : 'f10.v.off'));
  }
  for (const [key, value] of values) put(t(`f10.k.${key}`), f10Value(key, value));
  $('#graphics-summary-note').textContent = graphicsPreset
    ? 'Preset preview. Apply it to save these choices for the next launch.'
    : saved.length ? 'Saved launcher overrides.' : 'Graphics follow your in-game settings.';
  $('#graphics-summary-title').textContent = graphicsPreset ? presetNames[graphicsPreset.level] : 'Next launch';
  $('#f10-count').textContent = String(saved.length) + ' overrides';
  $('#f10-changed-label').textContent = `Show changed (${saved.length})`;
  $('#f10-changed').disabled = !saved.length;
  if (!saved.length) $('#f10-changed').checked = false;
  $('#f10-reset').disabled = !saved.length;
  $('#apply-graphics-preset').hidden = !graphicsPreset;
  renderVramTarget();
}

function renderVramTarget() {
  if (!state) return;
  const memory = session.running ? session.memory : null;
  const size = analysis?.pc?.vram_mb || memAdvice?.vram_mb;
  const capacity = $('#vram-capacity');
  const tick = $('#vram-target-tick');
  const note = $('#vram-note');
  const segments = $('#vram-segments');
  segments.replaceChildren();
  if (memory?.budget_mb > 0) {
    const amount = (mb) => (mb / 1024).toFixed(1);
    capacity.textContent = `${amount(memory.used_mb)} of ${amount(memory.budget_mb)} GB`;
    tick.hidden = false;
    tick.style.left = `${Math.min(100, 100 * memory.target_mb / memory.budget_mb)}%`;
    tick.parentElement.style.removeProperty('--memory-target');
    let remaining = Math.min(memory.used_mb, memory.budget_mb);
    for (const mb of [...memory.pools, remaining]) {
      const portion = Math.min(mb, remaining);
      if (portion <= 0) continue;
      const segment = el('i', '');
      segment.style.width = `${100 * portion / memory.budget_mb}%`;
      segments.append(segment);
      remaining -= portion;
    }
    note.textContent = `Last game sample · ${amount(memory.target_mb)} GB target`;
    return;
  }
  capacity.textContent = size ? `${(size / 1024).toFixed(1)} GB dedicated` : '—';
  const supported = memAdviceTag === memoryVersion() && (memAdvice?.reach?.card_target || memAdvice?.reach?.card_budget);
  const manual = supported && state.config.vram_manual && size > 0;
  tick.hidden = !manual;
  if (manual) {
    const share = Math.min(memAdvice.max_pct, Math.max(memAdvice.min_pct, state.config.texture_room));
    tick.style.left = `${share}%`;
    tick.parentElement.style.setProperty('--memory-target', `${share}%`);
    note.textContent = `Configured target ${(size / 1024 * share / 100).toFixed(1)} GB · Live usage in F9/F10`;
  } else {
    tick.parentElement.style.removeProperty('--memory-target');
    note.textContent = size ? 'Dedicated adapter capacity · Live usage in F9/F10' : 'Dedicated memory unavailable';
  }
}

function filterF10() {
  const query = $('#f10-search').value.trim().toLocaleLowerCase();
  const changedOnly = $('#f10-changed').checked;
  const groups = overrideRoutes[activeRoute];
  $('#console-quality').hidden = !state?.picture_modes || (activeRoute !== 'graphics' && activeRoute !== 'display') || Boolean(query) || changedOnly;
  $('#graphics-presets').hidden = activeRoute !== 'graphics' || !graphicsPresets.length;
  let shown = 0;
  for (const grid of $$('#f10-groups .f10-grid')) {
    const heading = grid.previousElementSibling;
    const inCategory = !groups || groups.includes(grid.dataset.group);
    const groupMatches = heading.textContent.toLocaleLowerCase().includes(query);
    let matches = 0;
    for (const field of grid.children) {
      field.hidden = !inCategory || (changedOnly && !field.classList.contains('is-override')) || !(groupMatches || field.querySelector('label').textContent.toLocaleLowerCase().includes(query) ||
        field.querySelector('small')?.textContent.toLocaleLowerCase().includes(query));
      if (!field.hidden) matches++;
    }
    grid.hidden = heading.hidden = matches === 0;
    shown += matches;
  }
  const empty = $('#f10-empty');
  empty.hidden = shown > 0 || activeRoute === 'upscaling' && !query;
  empty.textContent = query || changedOnly ? t('f10.empty') : 'No compatible overrides in this section.';
}

function renderF10() {
  if (!state) return;
  const rows = state.f10 || [];
  const panel = $('#f10-panel');
  panel.hidden = !rows.length;
  $('#f10-unavailable').hidden = rows.length > 0;
  const chosen = state.config.f10 || {};
  const picture = state.config.own_picture || '';
  $$('[data-console]').forEach((b) => {
    const value = b.dataset.console;
    b.setAttribute('aria-pressed', String(picture !== '' && (picture.startsWith('series-s') ? value === 'series-s' : value === 'series-x')));
  });
  const rtOff = state.config.rt_chosen && !state.config.ray_tracing;
  const box = $('#f10-groups');
  const focused = document.activeElement?.id;
  box.replaceChildren();
  let grid = null; let group = '';
  for (const row of rows) {
    if (row.group !== group) {
      group = row.group;
      const head = document.createElement('h3'); head.textContent = t(`f10.g.${group}`);
      grid = document.createElement('div'); grid.className = 'f10-grid'; grid.dataset.group = group;
      box.append(head, grid);
    }
    const field = document.createElement('div'); field.className = 'field';
    const label = document.createElement('label'); label.htmlFor = `f10-${row.key}`; label.textContent = t(`f10.k.${row.key}`);
    const select = document.createElement('select'); select.id = `f10-${row.key}`;
    select.append(new Option(t('pic.game'), ''));
    for (const v of row.values) select.append(new Option(f10Value(row.key, v), v));
    select.value = row.values.includes(chosen[row.key]) ? chosen[row.key] : '';
    select.disabled = row.group === 'rt' && rtOff;
    field.classList.toggle('is-override', Boolean(select.value));
    select.onchange = (e) => {
      const f10 = { ...state.config.f10 };
      if (e.target.value) f10[row.key] = e.target.value; else delete f10[row.key];
      graphicsPreset = null;
      saveConfig({ f10 });
    };
    const control = el('div', 'setting-control');
    const changeTo = (index) => {
      if (index === select.selectedIndex) return;
      select.selectedIndex = index;
      select.dispatchEvent(new Event('change', { bubbles: true }));
    };
    if (row.key === 'upscaler_sharpening') {
      const slider = el('input', 'quality-range');
      slider.type = 'range'; slider.min = '0'; slider.max = String(row.values.length); slider.value = String(select.selectedIndex);
      slider.disabled = select.disabled;
      slider.setAttribute('aria-label', label.textContent);
      slider.setAttribute('aria-valuetext', select.selectedOptions[0]?.label || '');
      slider.style.setProperty('--fill', `${100 * Number(slider.value) / row.values.length}%`);
      slider.oninput = () => {
        slider.style.setProperty('--fill', `${100 * Number(slider.value) / row.values.length}%`);
        slider.setAttribute('aria-valuetext', select.options[Number(slider.value)].label);
      };
      slider.onchange = () => changeTo(Number(slider.value));
      control.append(slider, select);
    } else {
      const step = (delta, caption) => {
        const button = el('button', 'step-button', caption);
        button.type = 'button'; button.disabled = select.disabled;
        button.setAttribute('aria-label', `${delta < 0 ? 'Previous' : 'Next'} ${label.textContent}`);
        button.onclick = () => changeTo((select.selectedIndex + delta + select.length) % select.length);
        return button;
      };
      control.append(step(-1, '‹'), select, step(1, '›'));
    }
    field.append(label, control);
    const note = f10Text(`f10.n.${row.key}`, '');
    if (note) { const small = document.createElement('small'); small.textContent = note; field.append(small); }
    grid.append(field);
  }
  renderGraphicsSummary();
  filterF10();
  if (focused?.startsWith('f10-')) document.getElementById(focused)?.focus();
}

function toast(msg, kind = '') {
  const el = $('#toast');
  el.textContent = msg; el.className = `toast ${kind}`; el.hidden = false;
  clearTimeout(toast.timer); toast.timer = setTimeout(() => { el.hidden = true; }, 4500);
}

// Yes/No question in a native window. Never use window.confirm/alert/prompt here: the dialog plugin
// turns them into promises (a bare `if (!confirm(...))` never stops), and prompt() has no Tauri side.
// A failed dialog counts as "No", so nothing destructive happens without an answer.
async function ask(message) {
  try {
    return await T.dialog.confirm(String(message), { title: 'ReZ', kind: 'warning', okLabel: t('yes'), cancelLabel: t('no') });
  } catch (e) { toast(String(e), 'err'); return false; }
}

// A short text asked for inside the launcher's own window; null when cancelled.
function askText(label) {
  const dlg = $('#text-dialog'); const input = $('#text-dialog-input');
  $('#text-dialog-label').textContent = label; input.value = '';
  return new Promise((resolve) => {
    dlg.onclose = () => resolve(dlg.returnValue === 'ok' ? input.value : null);
    dlg.returnValue = '';
    try { dlg.showModal(); input.focus(); } catch { resolve(null); }
  });
}

const navigation = {
  play: [['play', 'Overview'], ['versions', 'Versions'], ['news', 'News']],
  settings: [['graphics', 'Graphics'], ['display', 'Display'], ['upscaling', 'Upscaling & Frame Gen'],
    ['controls', 'Controls'], ['game', 'Game'], ['settings', 'Launcher'], ['experimental', 'Advanced']],
  saves: [['saves', 'Saved games'], ['storage', 'Storage']],
  mods: [['mods', 'Mod Manager'], ['radio', 'Radio']],
  system: [['pc', 'Diagnostics'], ['perf', 'Performance'], ['mobile', 'Phone']],
};
const overrideRoutes = {
  display: ['picture'],
  upscaling: ['upscaling', 'latency'],
  controls: ['controller'],
  game: ['game', 'other'],
};
let activeRoute = 'play';

function show(route) {
  const section = Object.keys(navigation).find((key) => navigation[key].some(([id]) => id === route));
  if (!section) return;
  activeRoute = route;
  const view = overrideRoutes[route] ? 'graphics' : route;
  $$('.primary-tabs button').forEach((button) => {
    if (button.dataset.section === section) button.setAttribute('aria-current', 'true');
    else button.removeAttribute('aria-current');
  });
  const links = $('#subnav-links');
  links.replaceChildren();
  for (const [id, label] of navigation[section]) {
    const button = el('button', '', label);
    button.type = 'button';
    if (id === route) button.setAttribute('aria-current', 'page');
    button.onclick = () => show(id);
    links.append(button);
  }
  $('#toolbar-search').hidden = view !== 'graphics';
  $('#upscaling-extras').hidden = route !== 'upscaling';
  $('#profile-field').hidden = state?.profiles_useful === false || !['play', 'settings'].includes(section);
  $('main').scrollTop = 0;
  $$('.view').forEach((v) => v.classList.toggle('active', v.id === `view-${view}`));
  if (view === 'graphics') {
    if (state?.installed?.length && !memAsked) loadMemoryAdvice();
    $('#view-graphics h1').textContent = navigation.settings.find(([id]) => id === route)[1];
    $('#f10-search').value = '';
    filterF10();
    loadGraphicsPresets();
  }
  if (view === 'versions' && (releasesStatus === 'idle' || releasesStatus === 'error' || !releases.length)) loadReleases();
  if (view === 'news') loadNews();
  if (view === 'saves') loadSaves();
  if (view === 'storage') loadStorage();
  if (view === 'pc') { if (analysis) renderAnalysis(); else analyse(); }
  if (view === 'perf') loadPerf();
  if (view === 'mobile') loadMobile();
  if (view === 'mods') loadMods();
}

Object.assign(STRINGS.en, {
  'pwsh.busy': 'Downloading and verifying PowerShell 7…',
  'pwsh.retry': 'PowerShell 7 · Retry',
  'pwsh.ready': 'PowerShell 7 is ready.',
  'pwsh.error': 'Could not install PowerShell 7. Click Retry. ',
});

// Startup, install and Play can overlap. Share one download and leave a retry control on failure.
let shellTask = null, shellError = '';
function ensureShell() {
  if (state.platform === 'linux' || state.pwsh_ok) return Promise.resolve(state.pwsh_ok);
  if (shellTask) return shellTask;
  shellError = '';
  shellTask = Promise.resolve().then(() => invoke('ensure_pwsh')).then((installed) => {
    state.pwsh_ok = true;
    if (installed) toast(t('pwsh.ready'), 'ok');
    return true;
  }).catch((e) => {
    shellError = errText(e);
    toast(t('pwsh.error') + shellError, 'err');
    return false;
  }).finally(() => { shellTask = null; renderChecks(); });
  renderChecks();
  return shellTask;
}

let starting = false;
function renderReadiness() {
  if (!state) return;
  const box = $('#checks'); box.replaceChildren();
  // The table file is asked for only by versions before beta.23 (later ones carry it).
  const items = [
    [state.game_ok, 'chk.game', 'game'], ...(state.tables_needed ? [[state.tables_ok, 'chk.tables', 'tables']] : []),
    // Linux (experimental): bash and umu-run start the game, under a Proton the launcher can find.
    ...(state.platform === 'linux'
      ? [[state.pwsh_ok, 'chk.runner', null], [!!state.proton, 'chk.proton', null]]
      : [[state.pwsh_ok, state.pwsh_ok ? 'chk.pwsh' : shellTask ? 'pwsh.busy' : 'pwsh.retry', 'shell']]),
    [state.installed.length > 0, 'chk.version', 'versions'],
    ...(preplay.some((c) => c.code === 'driver') ? [[preplay.find((c) => c.code === 'driver').level === 'ok', 'pp.driver', 'pc']] : []),
  ];
  for (const [ok, key, go] of items) {
    const card = el('div', 'diagnostic-card');
    const name = el('span', '', t(key));
    const status = el('span', `check-state ${ok ? 'ok' : 'bad'}`, ok ? 'Ready' : 'Check');
    card.append(name, status);
    if (!ok && go) {
      const labels = { game: 'Choose folder', tables: 'Find', shell: 'Install', versions: 'Open versions', pc: 'Diagnose' };
      const action = el('button', 'ghost', labels[go]);
      action.type = 'button';
      action.setAttribute('aria-label', `${labels[go]} · ${t(key)}`);
      action.disabled = go === 'shell' && !!shellTask;
      if (go === 'shell' && shellError) action.title = shellError;
      action.onclick = { game: () => $('#pick-game').click(), tables: () => findTables(true),
        shell: ensureShell, versions: () => show('versions'), pc: () => show('pc') }[go];
      card.append(action);
    }
    box.append(card);
  }
}

function renderChecks() {
  if (!state) return;
  renderReadiness();
  const note = $('#own-note');
  if (note) { note.hidden = !state.self_contained; note.textContent = t('own.note'); }
  const tf = $('#tables-field'); if (tf) tf.hidden = !state.tables_needed;
  const sel = $('#play-version'); const keep = state.config.selected; sel.replaceChildren();
  const tags = [...state.installed].reverse();
  if (!tags.length) { const o = new Option(t('noVersion'), ''); sel.append(o); }
  for (const tag of tags) sel.append(new Option(versionLabel(tag), tag));
  if (tags.includes(keep)) sel.value = keep;
  const runnerReady = state.platform === 'linux' ? state.pwsh_ok && state.proton : !shellTask;
  launchReady = Boolean(state.game_ok && runnerReady && tags.length);
  renderSession();
  renderRollback();
  renderHeroHardware();
  renderLaunchProfiles();
}

function renderSettings() {
  renderExperiments();
  const s = state.settings;
  // From beta23 the version keeps its own picture (Series X, the engine's own, until chosen);
  // the earlier ones the F1 menu's.
  // V2.3: the Xbox modes, or "" for what the game's own menu says.
  const inMenu = $('#play-picture option[value=""]');
  inMenu.hidden = inMenu.disabled = !state.picture_modes;
  $('#play-picture').value = state.picture_modes ? (state.config.own_picture || '')
    : state.self_contained ? (state.config.own_picture || 'series-x') : (s.REZ_MENU_PICTURE || 'series-s-fsr');
  // Only what the chosen version takes (its own table): the rest is hidden, never saved.
  $$('select[data-key]').forEach((el) => {
    const takes = allowedOf(el.dataset.key);
    el.closest('.field').hidden = !takes.length;
    [...el.options].forEach((o) => { o.hidden = o.disabled = !takes.includes(o.value); });
    const v = s[el.dataset.key]; const first = el.dataset.default ?? el.options[0].value;
    el.value = [...el.options].some((o) => o.value === v && !o.disabled) ? v : first;
  });
  $$('input[type=checkbox][data-key]').forEach((el) => {
    el.closest('.switch').hidden = !allowedOf(el.dataset.key).length;
    const v = s[el.dataset.key];
    // Not saved, or saved empty where "off" has a value of its own: the start's own default.
    const unset = v === undefined || (v === '' && el.dataset.on !== '' && offValue(el) !== '');
    el.checked = unset ? defaultOn(el) : v === el.dataset.on;
  });
  const note = $('#settings-version');
  if (note) { note.hidden = !state.config.selected; note.textContent = t('settings.version') + versionLabel(state.config.selected); }
  $('#game-dir').value = state.config.game_dir; $('#tables-path').value = state.config.tables_path;
  $('#skip-prep').checked = state.config.skip_preparation;
  $('#skip-intro').checked = !!state.config.skip_intro;
  $('#owned-addons').checked = !!state.config.owned_addons;
  $('#cpu-build').value = state.config.cpu_build || '';
  // V2.2 on: what is not chosen here is left to the game's own menu (ray tracing: on there).
  const v22 = isV22(state.config.selected);
  const rtOn = state.config.ray_tracing || (v22 && !state.config.rt_chosen);
  $('#ray-tracing').checked = rtOn;
  $('#play-rt').checked = rtOn;
  for (const id of ['#play-fg', '#play-quality']) { const o = $(`${id} option[value=""]`); o.hidden = o.disabled = !v22; }
  $('#play-fg').value = state.config.frame_generator || (v22 ? '' : 'fsr');
  // "Always on" goes by name to V2.2 on; earlier ones are always sent the automatic HDR.
  const hdr = $('#play-hdr');
  hdr.options[0].dataset.i18n = v22 ? 'pic.game' : 'hdr.auto';
  hdr.options[0].textContent = t(hdr.options[0].dataset.i18n);
  hdr.options[1].hidden = hdr.options[1].disabled = !v22;
  hdr.value = state.config.hdr_off ? 'off' : (v22 && state.config.hdr_on ? 'on' : '');
  $('#play-quality').value = state.config.quality || (v22 ? '' : 'performance');
  $('#play-amd-profile').value = state.config.amd_profile || '';
  $('#play-vehicle-camera').value = state.config.vehicle_auto_center || '';
  $('#play-vehicle-camera-field').hidden = !state.vehicle_auto_center_supported;
  $('#play-ultrawide').value = state.config.ultrawide || '';
  $('#play-ultrawide-field').hidden = !state.ultrawide_supported;
  // Only a start that takes them (V1.8 on) hands the frame generator, HDR and picture quality to the
  // engine; an earlier one clears them, so the controls would do nothing.
  const switches = !!state.launcher_switches;
  $('#play-fg-field').hidden = !switches; $('#play-quality-field').hidden = !switches || (!!state.picture_modes && !!state.config.own_picture); $('#play-hdr-field').hidden = !switches;
  renderPlayNotes();
  renderF10();
  // Launcher 1.4.0: the AMD / NVIDIA choice and NVIDIA's panel (engine V2.0 on; else as 1.3.0).
  renderGpu();
  const hasUpscaling = ['#play-fg-field', '#play-quality-field', '#nv-panel'].some((id) => !$(id).hidden);
  $('#launch-upscaling').hidden = $('#play-fg-field').hidden && $('#play-quality-field').hidden;
  $('#upscaling-unavailable').hidden = hasUpscaling;
  // From beta23 the engine takes its FPS cap from the game's own menu: the launcher's select would do nothing.
  $('#cap-field').hidden = !!state.self_contained;
  $('#cap-own').hidden = !state.self_contained;
  // A version whose start never reads the settings file (V1.7, V1.8): every setting is in its F1 menu.
  const inGame = !!state.settings_in_game;
  // V1.8 takes the Play page's frame generator, HDR and image quality over the F1 menu: the note says so.
  $('#f1-own').dataset.i18n = switches ? 'f1.own.switches' : 'f1.own'; $('#f1-own').textContent = t($('#f1-own').dataset.i18n);
  // A profile changes nothing on V1.5-V1.7 (keys, texture room and ray tracing all unused there).
  const profiles = state.profiles_useful !== false;
  for (const id of ['#profile-apply', '#profile-save', '#profile-delete']) $(id).hidden = !profiles;
  $('#profile-own').hidden = profiles;
  $('#f1-own').hidden = !inGame; $('#input-panel').hidden = inGame; $('#settings-note').hidden = inGame;
  $('#texture-room-field').hidden = !!state.texture_room_unused;
  $('#texture-reserve-field').hidden = !!state.texture_reserve_unused;
  renderRtNotes();
  $('#texture-room').value = state.config.texture_room; $('#texture-room-v').textContent = `${state.config.texture_room} %`;
  $('#texture-reserve').value = state.config.texture_reserve_mb; $('#texture-reserve-v').textContent = `${state.config.texture_reserve_mb} MiB`;
  renderMemory();
  $('#profile-field').hidden = state.profiles_useful === false || !navigation.settings.some(([id]) => id === activeRoute) && !navigation.play.some(([id]) => id === activeRoute);
  $('#launcher-version').textContent = `Launcher v${state.launcher_version}`;
  $('#top-version').textContent = `v${state.launcher_version}`;
}

// The chosen version's comparison sets (its PLAY_AMD.ps1); ray tracing needs its 'rt-lite'.
let versionSets = null;

async function loadExperiments() {
  const sel = $('#experiment'); if (!sel || !state) return;
  const tag = $('#play-version').value;
  const names = tag ? await invoke('experiments', { tag }).catch(() => []) : [];
  versionSets = names;
  sel.replaceChildren(new Option(t('exp.none'), ''));
  for (const n of names) sel.append(new Option(n, n));
  sel.value = names.includes(state.config.experiment) ? state.config.experiment : '';
  renderRtNotes();
}

// The chosen version is known and has nothing the ray tracing box would turn on.
const noRtSwitch = () => !isV22($('#play-version').value) && !!(versionSets && $('#play-version').value && !versionSets.includes('rt-lite'));

// Ray tracing over the test mode, said where both are chosen; and a version without it.
function renderRtNotes() {
  if (!state) return;
  const rt = state.config.ray_tracing;
  const has = !!versionSets && versionSets.includes('rt-lite');
  const none = noRtSwitch();
  $('#rt-note').textContent = isV22($('#play-version').value)
    ? ('Until you use this switch the in-game menu (F10) decides; after that it applies at startup. Adjust quality in F10.')
    : t('settings.rtnote');
  $('#rt-switch').hidden = none; $('#rt-note').hidden = none;
  $('#play-rt-switch').hidden = none;
  $('#rt-missing').hidden = !none;
  $('#rt-wins').hidden = !(rt && has && state.config.experiment);
  renderProfiles();
  renderAnalysis();
}

// Keep the three-component install key for paths, version checks and cache identity.
function versionLabel(tag) {
  return tag === 'v2.2.0' || tag === 'v2.2.0-carreteras' ? 'v2.20' : tag;
}

function newerCore(installed, candidate) {
  const core = tag => /^v?(\d+)\.(\d+)\.(\d+)/.exec(tag || '')?.slice(1).map(Number);
  const a = core(installed), b = core(candidate);
  if (!a || !b) return false;
  for (let i = 0; i < 3; i++) if (a[i] !== b[i]) return a[i] > b[i];
  return false;
}
function showNewVersion() {
  const box = $('#new-version'); if (!box) return;
  if (!state || !releases.length || releasesStatus === 'error') { box.hidden = true; return; }
  // The newest release, never a beta (betas are offered on their own tab).
  const newest = latestRelease();
  if (!newest || !newest.installable || state.installed.some(tag => newerCore(tag, newest.tag)) || state.installed.includes(newest.tag)) { box.hidden = true; return; }
  box.hidden = false; box.replaceChildren(document.createTextNode(`${t('newVersion')}${newest.name} `));
  const b = document.createElement('button'); b.className = 'ghost'; b.textContent = t('installNew');
  b.onclick = () => { show('versions'); install(newest.tag); }; box.append(b);
}

// The values the chosen version takes for a key (its PLAY_AMD.ps1 table; the launcher's own without one).
const allowedOf = (key) => (state && state.allowed && state.allowed[key]) || [];
// A switch's "off": the first of its values (`0|`: "0", else unset) the version takes.
function offValue(el) {
  const all = el.dataset.off.split('|'); const takes = allowedOf(el.dataset.key);
  return all.find((v) => takes.includes(v)) ?? all[all.length - 1];
}
// `data-default="on"`, or `on:<value>`: on where the version takes that value as "off".
function defaultOn(el) {
  const d = el.dataset.default || '';
  return d === 'on' || (d.startsWith('on:') && allowedOf(el.dataset.key).includes(d.slice(3)));
}
const valueOf = (el) => (el.type === 'checkbox' ? (el.checked ? el.dataset.on : offValue(el)) : el.value);

// Saves these settings alone, over the file: what the F1 menu saved meanwhile stays.
async function saveSettings(changes) {
  try { state = await invoke('save_settings', { settings: changes }); renderSettings(); renderChecks(); }
  catch (e) { toast(String(e), 'err'); }
}

// Reads the settings file again: a change made in the F1 menu shows here without restarting the launcher.
let refreshing = false;
async function refreshState() {
  if (refreshing || !state) return;
  refreshing = true;
  try { state = await invoke('get_state'); renderSettings(); renderChecks(); loadCache(); loadPreplay(); }
  catch { /* the next focus tries again */ }
  finally { refreshing = false; }
}

// Returns whether it was saved, so a caller does not put its own toast over the error.
async function saveConfig(patch) {
  try { state = await invoke('save_config', { config: { ...state.config, ...patch } }); renderSettings(); renderChecks(); return true; }
  catch (e) { toast(errText(e), 'err'); return false; }
}

// The list comes newest first, betas included: the "latest" one is the first that is not a beta.
const latestRelease = () => releases.find((r) => !r.prerelease);

function renderReleases() {
  const list = $('#release-list'); if (!list) return;
  try { renderReleaseCards(list); }
  catch (e) {
    releasesStatus = 'error'; releaseError = String(e);
    list.replaceChildren(document.createTextNode('Could not display ReZ versions: ' + releaseError + '. Refresh to try again.'));
  }
}

function isInstalledRelease(r) {
  return state ? state.installed.includes(r.tag) : !!r.installed;
}

function renderReleaseCards(list) {
  list.replaceChildren();
  if (releasesStatus === 'error') {
    list.textContent = 'Could not load ReZ versions: ' + releaseError + '. Refresh to try again.';
    return;
  }
  const latest = latestRelease();
  const shown = releases.filter((r) => filter === 'all' || (filter === 'beta' && r.prerelease)
    || (filter === 'release' && !r.prerelease) || (filter === 'installed' && isInstalledRelease(r)));
  if (!shown.length) {
    const d = document.createElement('div'); d.className = 'muted';
    d.textContent = releasesStatus === 'loading' ? t('loading') : releasesStatus === 'idle'
      ? 'Refresh to check for available ReZ packages.'
      : releases.length ? t('none')
      : 'No installed ReZ version or local package found. Extract the complete ReZ launcher bundle, including its local-releases folder beside ReZ-Launcher.exe, then Refresh. A package ZIP needs its matching .sha256 file.';
    list.append(d); return;
  }
  for (const r of shown) {
    const card = document.createElement('div'); card.className = 'panel release';
    const left = document.createElement('div');
    const h = document.createElement('h4'); h.textContent = r.name;
    const meta = document.createElement('div'); meta.className = 'meta';
    const b = document.createElement('span'); b.className = `badge ${r.prerelease ? 'beta' : 'rel'}`; b.textContent = r.prerelease ? t('beta') : t('release');
    const inst = isInstalledRelease(r);
    const facts = [versionLabel(r.tag), r.published ? new Date(r.published).toLocaleDateString(lang) : '', r.zip_size ? `${(r.zip_size / 1048576).toFixed(1)} MB` : ''];
    meta.append(b, document.createTextNode(` ${facts.filter(Boolean).join(' · ')} `));
    if (latest && r.tag === latest.tag) { const n = document.createElement('span'); n.className = 'badge rel'; n.textContent = t('latest'); meta.append(n); }
    if (inst) { const i = document.createElement('span'); i.className = 'badge inst'; i.textContent = t('installed'); meta.append(i); }
    left.append(h, meta);
    const actions = document.createElement('div'); actions.className = 'actions';
    if (inst) {
      const rm = document.createElement('button'); rm.className = 'ghost'; rm.textContent = t('remove');
      rm.onclick = async () => { if (!await ask(t('removeAsk'))) return; try { state = await invoke('uninstall_release', { tag: r.tag }); renderChecks(); await loadReleases(); } catch (e) { toast(errText(e), 'err'); } };
      const pl = document.createElement('button'); pl.className = 'ghost'; pl.textContent = t('play.button');
      pl.onclick = () => { $('#play-version').value = r.tag; saveConfig({ selected: r.tag }); show('play'); };
      actions.append(rm, pl);
    } else {
      const ins = document.createElement('button'); ins.className = 'ghost'; ins.disabled = !r.installable || busy.has(r.tag);
      ins.textContent = r.installable ? t('install') : t('noZip');
      ins.onclick = () => install(r.tag, card);
      actions.append(ins);
    }
    const bar = document.createElement('div'); bar.className = 'bar'; bar.id = `bar-${r.tag.replaceAll('.', '_')}`; bar.hidden = !busy.has(r.tag); bar.append(document.createElement('div'));
    const det = document.createElement('details'); const sum = document.createElement('summary'); sum.textContent = t('notes');
    const pre = document.createElement('pre'); pre.textContent = r.notes; det.append(sum, pre);
    card.append(left, actions, bar, det);
    list.append(card);
  }
}

async function loadReleases() {
  if (releasesStatus === 'loading') return;
  releasesStatus = 'loading'; releaseError = '';
  renderReleases();
  try {
    const found = await invoke('list_releases');
    if (!Array.isArray(found)) throw new Error('Invalid release catalogue response');
    releases = found; releasesStatus = 'ready';
    renderReleases();
    showNewVersion();
  } catch (e) {
    releasesStatus = 'error'; releaseError = String(e);
    renderReleases();
    showNewVersion();
    toast('Could not load ReZ versions: ' + errText(e), 'err');
  }
}

async function install(tag) {
  busy.add(tag); renderReleases();
  try {
    state = await invoke('install_release', { tag });
    await saveConfig({ selected: tag });
    if (isV22(tag) && state.game_ok && !(await invoke('prepare_status', { tag })).prepared) {
      if (!(await ensureShell()) || preparing || starting) return;
      show('play');
      preparing = true;
      $('#btn-play').disabled = true;
      $('#prep-skip').hidden = true;
      $('#prep-cancel').hidden = false;
      $('#prep-tail').hidden = true;
      showPrep(t('prep.start'), null, tag);
      try {
        if (!(await ensureRuntime(tag))) { showPrep(t('pre.rtblock'), 0); return; }
        await invoke('prepare_version', { tag });
      } catch (e) {
        showPrep(String(e) === 'cancelled' ? t('prep.cancelled') : t('prep.fail') + errText(e), 0);
        return;
      } finally {
        preparing = false;
        $('#prep-cancel').hidden = true;
        renderChecks();
      }
    }
    toast(`${versionLabel(tag)} ✓`, 'ok');
  }
  catch (e) { toast(errText(e), 'err'); }
  finally { busy.delete(tag); renderReleases(); renderChecks(); showNewVersion(); loadExperiments(); }
}

T.event.listen('launcher-progress', ({ payload }) => {
  const b = $('#launcher-update button'); if (!b || !payload.total) return;
  b.textContent = `${t('updating')} ${Math.min(100, (payload.done / payload.total) * 100).toFixed(0)} %`;
});

T.event.listen('install-progress', ({ payload }) => {
  const bar = document.getElementById(`bar-${payload.tag.replaceAll('.', '_')}`); if (!bar) return;
  bar.hidden = false;
  const pct = payload.total ? Math.min(100, (payload.done / payload.total) * 100) : 0;
  bar.firstChild.style.width = `${payload.stage === 'download' ? pct : 100}%`;
  bar.title = payload.stage === 'download' ? `${t('downloading')} ${pct.toFixed(0)} %` : t('extracting');
});

async function loadNews() {
  const box = $('#news'); box.textContent = t('loading');
  try {
    const text = await invoke('latest_news', { lang });
    const [title, ...rest] = text.trim().split('\n');
    const h = document.createElement('h1'); h.textContent = title;
    const p = document.createElement('div'); p.textContent = rest.join('\n').trim();
    box.replaceChildren(h, p);
  } catch (e) { box.textContent = t('netErr') + e; }
}

async function checkUpdate() {
  try {
    const v = await invoke('launcher_update');
    $('#review-updates').textContent = v ? 'Update available' : 'Up to date';
    if (!v) return;
    const el = $('#launcher-update'); el.hidden = false; el.replaceChildren(document.createTextNode(t('updateAvail') + v + ' '));
    const now = document.createElement('button'); now.className = 'ghost'; now.textContent = t('updateNow');
    now.onclick = async () => {
      if (preparing) { toast(t('prep.start'), 'err'); return; }
      now.disabled = true; now.textContent = t('updating');
      try { await invoke('update_launcher'); }
      catch (e) { toast(errText(e), 'err'); now.disabled = false; now.textContent = t('updateNow'); }
    };
    const b = document.createElement('button'); b.className = 'ghost'; b.textContent = t('openReleases');
    b.onclick = () => invoke('open_link', { which: 'releases' }); el.append(now, document.createTextNode(' '), b);
  } catch { /* offline: nothing to say */ }
}

function wireArtwork() {
  const key = 'rez-launch-backdrop';
  const fileInput = $('#artwork-file');
  const reset = $('#artwork-reset');
  const apply = (data) => {
    // Only a supported raster data URI can become a CSS image.
    const image = /^data:image\/(?:png|jpeg|webp);base64,[a-z0-9+/=]+$/i.test(data || '') ? data : '';
    $('.launch-hero').style.setProperty('--launcher-artwork', image ? `url("${image}")` : '');
    reset.disabled = !image;
  };
  try { apply(localStorage.getItem(key)); } catch {}
  $('#artwork-choose').onclick = () => fileInput.click();
  reset.onclick = () => {
    try { localStorage.removeItem(key); } catch {}
    apply('');
  };
  fileInput.onchange = async () => {
    const file = fileInput.files[0];
    fileInput.value = '';
    if (!file) return;
    if (!['image/png', 'image/jpeg', 'image/webp'].includes(file.type) || file.size > 2_000_000) {
      toast('Choose a PNG, JPEG, or WebP up to 2 MB.', 'err');
      return;
    }
    try {
      const data = await new Promise((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(reader.result);
        reader.onerror = reject;
        reader.readAsDataURL(file);
      });
      const img = new Image();
      img.src = data;
      await img.decode();
      localStorage.setItem(key, data);
      apply(data);
    } catch {
      toast('Could not read or save that backdrop.', 'err');
    }
  };
}

function wire() {
  const win = T.window.getCurrentWindow();
  $('#btn-min').onclick = () => win.minimize();
  $('#btn-max').onclick = () => win.toggleMaximize();
  $('#btn-close').onclick = () => win.close();
  $$('.primary-tabs button').forEach((b) => { b.onclick = () => show(navigation[b.dataset.section][0][0]); });
  $$('[data-route]').forEach((b) => { b.onclick = () => show(b.dataset.route); });
  wireArtwork();
  $('#review-updates').onclick = () => { show('play'); checkUpdate(); };
  $$('[data-console]').forEach((button) => {
    button.onclick = async () => {
      button.disabled = true;
      try {
        state = await invoke('set_own_picture', { picture: button.dataset.console });
        renderSettings(); renderChecks();
      } catch (err) { toast(errText(err), 'err'); }
      finally { button.disabled = false; }
    };
  });
  $('#verify-readiness').onclick = async (event) => {
    const button = event.currentTarget;
    button.disabled = true;
    try {
      await refreshState();
      await loadPreplay();
      analysis = await invoke('analyse_pc');
      renderHeroHardware();
    } catch (e) { toast(errText(e), 'err'); }
    finally { button.disabled = false; }
  };
  $('#btn-discord').onclick = () => invoke('open_link', { which: 'discord' });
  $$('[data-link]').forEach((b) => { b.onclick = () => invoke('open_link', { which: b.dataset.link }); });
  $('#m-add').onclick = addToSunshine;
  $('#m-refresh').onclick = loadMobile;
  $$('.tab').forEach((b) => { b.onclick = () => { filter = b.dataset.filter; $$('.tab').forEach((x) => x.classList.toggle('active', x === b)); renderReleases(); }; });
  $('#btn-refresh').onclick = loadReleases;
  $('#play-picture').onchange = async (e) => {
    if (!state?.self_contained) return saveSettings({ REZ_MENU_PICTURE: e.target.value });
    try { state = await invoke('set_own_picture', { picture: e.target.value }); renderSettings(); renderChecks(); }
    catch (err) { toast(String(err), 'err'); }
  };
  $$('select[data-key], input[type=checkbox][data-key]').forEach((el) => { el.onchange = () => saveSettings({ [el.dataset.key]: valueOf(el) }); });
  $('#play-version').onchange = async (e) => { await saveConfig({ selected: e.target.value }); loadExperiments(); loadCache(); loadPreplay(); };
  window.addEventListener('focus', refreshState);
  document.addEventListener('visibilitychange', () => { if (!document.hidden) refreshState(); });
  $('#experiment').onchange = (e) => saveConfig({ experiment: e.target.value });
  $('#cpu-build').onchange = async (e) => { await saveConfig({ cpu_build: e.target.value }); toast(t('build.again'), 'ok'); loadReleases(); };
  $('#skip-prep').onchange = (e) => saveConfig({ skip_preparation: e.target.checked });
  $('#skip-intro').onchange = (e) => saveConfig({ skip_intro: e.target.checked });
  $('#owned-addons').onchange = async (e) => {
    if (!await saveConfig({ owned_addons: e.target.checked })) e.target.checked = !!state.config.owned_addons;
  };
  $('#ray-tracing').onchange = (e) => saveConfig({ ray_tracing: e.target.checked, rt_chosen: true });
  $('#play-rt').onchange = (e) => saveConfig({ ray_tracing: e.target.checked, rt_chosen: true });
  $('#play-fg').onchange = (e) => saveConfig({ frame_generator: e.target.value });
  $('#play-hdr').onchange = (e) => saveConfig({ hdr_off: e.target.value === 'off', hdr_on: e.target.value === 'on' });
  $('#f10-reset').onclick = () => {
    const groups = overrideRoutes[activeRoute];
    const keys = new Set((state.f10 || []).filter((row) => !groups || groups.includes(row.group)).map((row) => row.key));
    const f10 = Object.fromEntries(Object.entries(state.config.f10 || {}).filter(([key]) => !keys.has(key)));
    graphicsPreset = null;
    saveConfig({ f10 });
  };
  $('#play-quality').onchange = (e) => saveConfig({ quality: e.target.value });
  $('#play-amd-profile').onchange = (e) => saveConfig({ amd_profile: e.target.value });
  $('#play-vehicle-camera').onchange = (e) => saveConfig({ vehicle_auto_center: e.target.value });
  $('#play-ultrawide').onchange = (e) => saveConfig({ ultrawide: e.target.value });
  $('#texture-room').oninput = (e) => { $('#texture-room-v').textContent = `${e.target.value} %`; };
  $('#texture-room').onchange = (e) => saveConfig({ texture_room: Number(e.target.value) });
  $('#texture-reserve').oninput = (e) => { $('#texture-reserve-v').textContent = `${e.target.value} MiB`; };
  $('#texture-reserve').onchange = (e) => saveConfig({ texture_reserve_mb: Number(e.target.value) });
  // Manual starts from the recommendation for this card; Auto sends nothing (the game's own budget).
  $('#mem-vram-auto').onchange = (e) => saveConfig(e.target.checked ? { vram_manual: false } : { vram_manual: true, texture_room: memAdvice?.auto_pct ?? state.config.texture_room });
  $('#mem-vram').oninput = (e) => { $('#mem-vram-v').textContent = `${e.target.value} %`; $('#mem-vram-warn').hidden = Number(e.target.value) <= (memAdvice?.safe_pct ?? 88); };
  $('#mem-vram').onchange = (e) => saveConfig({ texture_room: Number(e.target.value), vram_manual: true });
  for (const [id, key, range] of [['#mem-kept', 'kept_mips_mb', 'kept_mips'], ['#mem-stream', 'stream_budget_mb', 'stream_budget'], ['#mem-inflate', 'inflate_cache_mb', 'inflate_cache']]) {
    $(id).onchange = (e) => {
      const v = Math.round(Number(e.target.value));
      const [min, max] = memAdvice?.[range] ?? [0, Infinity];
      if (!Number.isFinite(v) || (v !== 0 && (v < min || v > max))) {
        toast(t('mem.range').replace('{min}', min).replace('{max}', max), 'err'); e.target.value = state.config[key] ?? 0; return;
      }
      saveConfig({ [key]: v });
    };
  }
  $('#mem-reset').onclick = () => saveConfig({ vram_manual: false, texture_room: 80, kept_mips_mb: 0, stream_budget_mb: 0, inflate_cache_mb: 0 });
  $('#pick-game').onclick = async () => {
    const dir = await T.dialog.open({ directory: true, title: t('settings.game') });
    if (dir) { if (!await saveConfig({ game_dir: dir })) return; if (!state.game_ok) toast('game_scarlett_master.exe ✗', 'err'); else toast(t('saved'), 'ok'); }
  };
  $('#pick-tables').onclick = async () => {
    const f = await T.dialog.open({ title: t('settings.tables'), filters: [{ name: 'BCPack', extensions: ['bin'] }] });
    // The launcher keeps only a real table file: anything else comes back empty.
    if (f) { if (!await saveConfig({ tables_path: f })) return; if (state.config.tables_path !== f) toast(t('tables.invalid'), 'err'); else await findTables(true); }
  };
  $('#find-tables').onclick = () => findTables(true);
  $$('[data-folder]').forEach((b) => { b.onclick = () => invoke('open_folder', { which: b.dataset.folder }).catch((e) => toast(String(e), 'err')); });
  $('#btn-reset').onclick = async () => {
    // As the F1 menu's "RESET ALL TO RECOMMENDED": every setting the version takes, asked first.
    if (!await ask(t('reset.ask'))) return;
    try {
      const all = Object.fromEntries(Object.entries(RECOMMENDED).filter(([k, v]) => allowedOf(k).includes(v)));
      state = await invoke('save_settings', { settings: all });
      await saveConfig({ texture_room: 80, texture_reserve_mb: 3072, skip_preparation: false, ray_tracing: false, rt_chosen: false, frame_generator: '', hdr_off: false, hdr_on: false, f10: {}, ultrawide: '', quality: '' });
      renderSettings(); toast(t('saved'), 'ok');
    } catch (e) { toast(String(e), 'err'); }
  };
  $('#btn-play').onclick = sessionAction;
  $('#hero-play').onclick = sessionAction;
  $('#f10-search').addEventListener('input', filterF10);
  $('#f10-changed').addEventListener('change', filterF10);
  $('#apply-graphics-preset').onclick = async ({ currentTarget: button }) => {
    const selected = graphicsPreset;
    if (!selected) return;
    button.disabled = true;
    try {
      state = await invoke('apply_level', { level: selected.level });
      graphicsPreset = null;
      renderSettings();
      renderChecks();
      toast(t('saved'), 'ok');
    } catch (e) { toast(errText(e), 'err'); }
    finally { button.disabled = false; }
  };
  $('#profile-apply').onclick = async () => {
    try { state = await invoke('apply_profile', { id: $('#profile').value }); renderSettings(); renderChecks(); toast(t('profile.applied'), 'ok'); }
    catch (e) { toast(errText(e), 'err'); }
  };
  $('#profile-save').onclick = async () => {
    const name = (await askText(t('profile.ask')) || '').trim(); if (!name) return;
    try { state = await invoke('save_profile', { name }); renderProfiles(name); toast(t('saved'), 'ok'); } catch (e) { toast(String(e), 'err'); }
  };
  $('#profile-delete').onclick = async () => {
    const id = $('#profile').value;
    if (BUILTIN_PROFILES.includes(id)) { toast(t('profile.builtin'), 'err'); return; }
    try { state = await invoke('delete_profile', { name: id }); renderProfiles(); } catch (e) { toast(String(e), 'err'); }
  };
  $('#btn-analyse').onclick = analyse;
  $('#btn-apply-rec').onclick = applyRecommendation;
  $('#btn-report-view').onclick = async () => { await beforeReport(); const pre = $('#perf-report'); pre.textContent = await invoke('perf_report'); pre.hidden = false; };
  $('#btn-report-copy').onclick = copyReport;
  $('#btn-report-zip').onclick = createReport;
  $('#btn-report-issue').onclick = async () => { try { const played = await beforeReport(); if (!played) return; await invoke('open_issue'); toast(t('perf.issueNote'), 'ok'); } catch (e) { toast(String(e), 'err'); } };
  $('#clean-scan').onclick = scanClean;
  $('#clean-delete').onclick = deleteClean;
  $('#fps-close').onclick = () => $('#fps-dialog').close();
  $('#btn-last-run').onclick = () => showLastRun();
  $('#btn-last-run2').onclick = () => showLastRun();
  $('#size-scan').onclick = scanSizes;
}

// ---- 0.1.5 ----
const BUILTIN_PROFILES = ['quality', 'performance', 'rt-pretty'];
let preparing = false;
let analysis = null;
let perfRows = [];
let lastSession = null;
const fill = (text, vars) => text.replace(/\{(\w+)\}/g, (m, k) => (vars[k] ?? m));
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; };
const fps = (v) => (v == null ? '–' : v.toFixed(1));

function renderProfiles(keep) {
  const sel = $('#profile'); if (!sel || !state) return;
  const was = keep || sel.value;
  sel.replaceChildren(...BUILTIN_PROFILES.filter((id) => id !== 'rt-pretty' || !noRtSwitch()).map((id) => new Option(t(`prof.${id}`), id)),
    ...Object.keys(state.config.profiles || {}).map((n) => new Option(n, n)));
  if ([...sel.options].some((o) => o.value === was)) sel.value = was;
  renderLaunchProfiles();
}

let quickLaunching = false;

function renderLaunchProfiles() {
  if (!state) return;
  const section = $('#launch-profiles');
  section.hidden = state.profiles_useful === false;
  const list = $('#profile-cards');
  list.replaceChildren();
  if (section.hidden) return;
  const tag = $('#play-version').value;
  for (const option of [...$('#profile').options].slice(0, 6)) {
    const button = el('button', 'quick-profile');
    button.type = 'button';
    button.disabled = !tag || !launchReady || session.running || starting || preparing || quickLaunching || busy.size > 0 || !!launchAt;
    button.append(el('strong', '', option.label), el('span', '', 'Apply & play →'));
    button.onclick = async () => {
      if (quickLaunching || preparing || starting || busy.size || session.running || launchAt) return;
      quickLaunching = true;
      renderSession();
      renderLaunchProfiles();
      try {
        state = await invoke('apply_profile', { id: option.value });
        renderSettings();
        renderChecks();
        await startGame(tag);
      } catch (e) { toast(errText(e), 'err'); }
      finally { quickLaunching = false; renderChecks(); }
    };
    list.append(button);
  }
}

let launchReady = false;
let launchAt = null;
let session = { running: false, can_stop: false };
let sessionKnown = false;
let sessionPolling = false;
let stopping = false;
let capabilities = null;

function sessionTime(since) {
  const seconds = Math.max(0, Math.floor((Date.now() - since) / 1000));
  return [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60]
    .map((part) => String(part).padStart(2, '0')).join(':');
}

function renderSession() {
  const pending = preparing || starting || quickLaunching || busy.size > 0;
  const status = session.running ? `Running${launchAt ? ' · ' + sessionTime(launchAt) : ''}`
     : preparing ? 'Preparing shaders' : busy.size ? 'Managing versions…' : launchAt || pending ? 'Starting…'
      : !state || !sessionKnown ? 'Checking session…' : launchReady ? 'Ready' : 'Setup needed';
  if ($('#session-status').textContent !== status) $('#session-status').textContent = status;
  const badge = session.running ? 'Live' : status === 'Ready' ? 'Ready' : '';
  $('#top-status').hidden = !badge;
  if ($('#top-status').textContent !== badge) $('#top-status').textContent = badge;
  for (const button of [$('#btn-play'), $('#hero-play')]) {
    button.textContent = session.running ? (stopping ? 'Closing…' : 'Stop game') : t('play.button');
    button.disabled = session.running ? stopping || !session.can_stop : pending || !launchReady || !!launchAt;
    button.title = session.running && !session.can_stop ? 'Close the game from its own menu' : '';
  }
}

async function pollSession() {
  if (sessionPolling) return;
  sessionPolling = true;
  try {
    const next = await invoke('session_status');
    if (!next) return;
    const changed = session.running !== next.running;
    if (!next.running && (session.running || launchAt && Date.now() - launchAt > 30000)) {
      launchAt = null;
      stopping = false;
    }
    if (next.running && next.started_ms) {
      launchAt = next.started_ms;
      if (!next.memory && session.started_ms === next.started_ms) next.memory = session.memory;
    }
    session = next;
    renderVramTarget();
    sessionKnown = true;
    renderSession();
    if (changed) renderLaunchProfiles();
  } catch { /* Preflight remains the final authority when status is unavailable. */ }
  finally { sessionPolling = false; }
}

async function sessionAction() {
  if (!session.running) return startGame($('#play-version').value);
  if (!session.can_stop || stopping || !await ask('Close the running ReZ game? Save your progress first.')) return;
  stopping = true;
  renderSession();
  try { await invoke('stop_game'); await pollSession(); }
  catch (err) { toast(errText(err), 'err'); }
  finally { setTimeout(() => { stopping = false; pollSession(); }, 3000); }
}

function renderRecentSession() {
  const box = $('#recent-session');
  const summary = lastSession?.summary;
  box.hidden = !summary?.windows;
  if (box.hidden) return;
  box.replaceChildren(el('strong', '', 'Last session'), el('span', 'mono', versionLabel(lastSession.tag)),
    el('span', 'mono', `${fps(summary.all_fps)} median FPS`), el('span', 'mono', `${Math.round(summary.minutes)} min`));
}

function renderHeroHardware() {
  if (!state) return;
  const pills = $('#hero-hardware');
  const driver = preplay.find((entry) => entry.code === 'driver');
  const vendor = state.gpu?.vendor;
  const hardware = analysis?.pc;
  const adapters = state.gpu?.present || [];
  const gpu = adapters.length === 1 && adapters[0] === vendor && hardware?.gpu ? hardware.gpu : vendor;
  const version = $('#play-version').value;
  pills.replaceChildren();
  if (version) pills.append(el('span', 'hardware-pill mono', version));
  if (gpu) pills.append(el('span', 'hardware-pill', gpu));
  $('#graphics-hardware').hidden = !gpu;
  $('#graphics-hardware').textContent = gpu || '';
  if (capabilities?.avx2 != null) pills.append(el('span', `hardware-pill ${capabilities.avx2 ? 'ok' : 'warn'}`,
    capabilities.avx2 ? 'AVX2' : 'AVX2 unavailable'));
  if (capabilities?.dx12_sm66 != null) pills.append(el('span', `hardware-pill ${capabilities.dx12_sm66 ? 'ok' : 'warn'}`,
    capabilities.dx12_sm66 ? 'DX12 · SM 6.6' : 'DX12 · check SM 6.6'));
  if (driver) {
    const version = adapters.length === 1 && adapters[0] === vendor ? hardware?.driver : '';
    const label = driver.level === 'ok' ? (version ? `Driver ${version}` : 'Driver detected')
      : driver.level === 'warn' ? 'Driver needs attention' : 'Driver status unknown';
    pills.append(el('span', `hardware-pill driver-pill ${driver.level}`, label));
  }
}

// One click back to the installed version before the chosen one.
function renderRollback() {
  const b = $('#btn-rollback'); if (!b || !state) return;
  const tags = state.installed; const at = tags.indexOf($('#play-version').value);
  const prev = at > 0 ? tags[at - 1] : null;
  b.hidden = !prev || preparing;
  if (prev) { b.textContent = t('rollback') + versionLabel(prev); b.onclick = async () => { await saveConfig({ selected: prev }); $('#play-version').value = prev; loadExperiments(); startGame(prev); }; }
}

function showPrep(text, pct, tag = '') {
  const panel = $('#prep'), bar = $('#prep-bar');
  const pending = pct == null;
  const n = pending ? 0 : Math.max(0, Math.min(100, pct));
  const digits = n > 0 && n < 100 ? Math.min(99.9, Math.floor(n * 10) / 10) : n;
  panel.hidden = false;
  $('#prep-text').textContent = [versionLabel(tag), pending || !n ? '' : digits.toLocaleString(lang) + ' %', text].filter(Boolean).join(' · ');
  bar.classList.toggle('busy', pending);
  bar.style.width = (pending ? 30 : n) + '%';
  if (pending) bar.parentElement.removeAttribute('aria-valuenow');
  else bar.parentElement.setAttribute('aria-valuenow', String(digits));
}
function etaText(s) {
  if (s == null) return '';
  return t('prep.eta') + (s >= 90 ? `${Math.round(s / 60)} min` : `${s} s`);
}

function preparationProgress(p) {
  const label = (message, percent = null) => showPrep(message, percent, p.tag);
  if (p.stage === 'start') return label(t('prep.start'));
  if (p.stage === 'scanning') return label(('Scanning shaders · files checked ') + p.done);
  if (p.stage === 'shaders') return label(t('prep.shaders') + p.done);
  if (p.stage === 'done') return label('Preparation complete', 100);
  if (!['compiling', 'pipelines', 'translating', 'making'].includes(p.stage)) return;
  if (!p.total) return label(t('prep.start'));
  const fraction = Math.min(1, p.done / p.total);
  const percent = p.stage === 'compiling' ? 10 + 80 * fraction : p.stage === 'pipelines' ? 90 + 10 * fraction : 100 * fraction;
  const count = p.done.toLocaleString(lang) + t('prep.of') + p.total.toLocaleString(lang);
  label(t('prep.' + p.stage) + count + (p.done < p.total ? etaText(p.eta_s) : ''), Math.min(99.9, percent));
}
T.event.listen('prepare-progress', ({ payload }) => preparationProgress(payload));

// A version's own preparation failed: the end of what it wrote, under the reason.
T.event.listen('prepare-failed', ({ payload: f }) => {
  const lines = [];
  for (const part of f.parts || []) lines.push(`— ${t(`fail.src.${part.source}`)} —`, ...part.lines);
  const pre = $('#prep-tail'); pre.textContent = lines.join('\n'); pre.hidden = !lines.length;
});

// Prepares the version for this mode the first time (with progress), then starts it.
// "Play without waiting" stops the preparation and starts without it.
// What the preflight found: the libraries that can be fetched are offered, the rest is asked about.
// "No" to those starts without them, as before; false stops the start.
async function settle(tag, why) {
  if (why === 'fsr' || why === 'd3d12') {
    if (!await ask(t(`pre.${why}`))) return why === 'fsr' || await ask(t('pre.d3d12.no'));
    toast(t('pre.fetching'), 'ok');
    try { await invoke('install_provider', { tag, which: why }); toast(t('pre.fetched'), 'ok'); return true; }
    catch (e) { return await ask(t('pre.fetchfail') + errText(e)); }
  }
  if (why === 'fgpic') {
    if (await ask(t('pre.fgpic'))) {
      await saveSettings({ REZ_MENU_PICTURE: 'series-s-fsr' });
      for (const next of await invoke('preflight', { tag })) if (next === 'fsr' && !(await settle(tag, next))) return false;
    }
    return true;
  }
  return await ask(t(`pre.${why}`));
}

async function ensureRuntime(tag) {
  for (;;) {
    const slow = setTimeout(() => toast(t('pre.fetching'), 'ok'), 1500);
    try {
      if (await invoke('repair_runtime', { tag })) toast(t('pre.fetched'), 'ok');
      return true;
    } catch (e) {
      clearTimeout(slow);
      if (!(await ask(t('pre.rtretry') + errText(e)))) { toast(t('pre.rtblock'), 'err'); return false; }
    } finally { clearTimeout(slow); }
  }
}

let skipPrep = false;
// The unsupported-GPU question is asked once per launcher session; the answer lets the player go on.
let gpuAccepted = false;
async function startGame(tag, skip = false) {
  if (!tag || preparing || starting || busy.size || session.running || launchAt) return;
  starting = true;
  if (isV22(tag)) skip = false;
  $('#prep-skip').hidden = isV22(tag);
  renderSession();
  try {
    // A preparation the launcher started after a download never holds a start.
    await invoke('stop_background_prepare').catch(() => {});
    // The file as it is now (the F1 menu may have saved since this page was drawn): nothing is written here.
    await refreshState();
    if (!(await ensureShell())) return;
    // The checks before a start: all warnings (shown above the button), except a game already running.
    let checks = await loadPreplay();
    if (checks.some((c) => c.level === 'block')) { toast(t('pp.running.block'), 'err'); return; }
    if (checks.some((c) => c.code === 'gpu' && c.level === 'warn') && !gpuAccepted) {
      if (!(await ask(t('pp.gpu.ask')))) return;
      gpuAccepted = true;
    }
    let dlls = checks.find((c) => c.code === 'dlls' && c.level === 'warn');
    if (isV22(tag)) {
      if (!(await ensureRuntime(tag))) return;
      checks = await loadPreplay();
      dlls = checks.find((c) => c.code === 'dlls' && c.level === 'warn');
    }
    if (dlls && tag === 'v2.0.0') {
      toast(t('pre.fetching'), 'ok');
      try { if (await invoke('repair_runtime', { tag })) toast(t('pre.fetched'), 'ok'); }
      catch (e) { toast(t('pre.rtfail') + errText(e), 'err'); }
      checks = await loadPreplay();
      dlls = checks.find((c) => c.code === 'dlls' && c.level === 'warn');
    }
    if (dlls && !(await ask(fill(t('pp.dlls.ask'), { files: dlls.files.join(', ') })))) return;
    for (const why of await invoke('preflight', { tag })) {
      if (dlls && why === 'fsr') continue; // already named and answered above
      if (!(await settle(tag, why))) return;
    }
    let prepared = skip;
    if (!skip && !(await invoke('prepare_status', { tag })).prepared) {
      preparing = true; skipPrep = false; renderRollback(); $('#prep-cancel').hidden = false; $('#prep-tail').hidden = true; showPrep(t('prep.start'), null, tag);
      try { await invoke('prepare_version', { tag }); prepared = true; }
      catch (e) {
        if (!skipPrep) {
          const stopped = String(e) === 'cancelled';
          // The panel stays, with the reason and the way to play anyway.
          $('#prep-cancel').hidden = true;
          showPrep(`${stopped ? t('prep.cancelled') : t('prep.fail') + errText(e)} ${isV22(tag) ? '' : t('prep.anyway')}`, 0);
          return;
        }
        prepared = true;
      }
      finally { preparing = false; }
    }
    $('#prep').hidden = true; $('#prep-tail').hidden = true;
    // The last run crashed: offer gentler settings for this run only. Asked once per crash.
    let safe = false;
    const crashed = await invoke('crash_offer', { tag }).catch(() => null);
    let declined = null; try { declined = localStorage.getItem('safeDeclined'); } catch {}
    if (crashed && crashed !== declined) {
      safe = await ask(t('safe.ask'));
      if (!safe) { try { localStorage.setItem('safeDeclined', crashed); } catch {} }
    }
    const rtPrep = await invoke('play', { tag, prepared, safe });
    launchAt = Date.now();
    pollSession();
    renderSession();
    toast(rtPrep ? t('rtPreparing') : t('started'), 'ok');
  } catch (e) { toast(errText(e), 'err'); }
  finally { renderRollback(); setTimeout(() => { starting = false; renderChecks(); }, 4000); }
}

$('#prep-cancel').onclick = () => invoke('cancel_prepare');
$('#prep-skip').onclick = () => {
  if (preparing) { skipPrep = true; invoke('cancel_prepare'); } else startGame($('#play-version').value, true);
};

let saves = null;
const when = (s) => new Date(s * 1000).toLocaleString(lang);

async function loadSaves() {
  try { saves = await invoke('list_saves'); renderSaves(); } catch (e) { toast(errText(e), 'err'); }
}

async function changeSaves(action, id, question) {
  if (question && !await ask(t(question))) return;
  try { saves = await invoke('change_saves', { action, id }); toast(t('saves.done'), 'ok'); } catch (e) { toast(errText(e), 'err'); }
  renderSaves();
}

function saveRow(title, facts, buttons) {
  const row = el('div', 'saverow'); const left = el('div');
  left.append(el('div', '', title), el('div', 'muted small', facts));
  const actions = el('div', 'row-buttons');
  for (const [key, run] of buttons) { const b = el('button', 'ghost', t(key)); b.onclick = run; actions.append(b); }
  row.append(left, actions);
  return row;
}

function renderSaves() {
  if (!saves) return;
  $('#saves-name').placeholder = t('saves.name');
  const slots = $('#saves-slots'); slots.replaceChildren();
  if (!saves.slots.length) slots.append(el('div', 'muted', t('saves.none')));
  for (const s of saves.slots) slots.append(saveRow(`${t('saves.slot')}${Number(s.name.slice(4))} (${s.name})`, `${when(s.modified)} · ${Math.ceil(s.bytes / 1024)} KB`, [['saves.delete', () => changeSaves('delete-slot', s.id, 'saves.askSlot')]]));
  const copies = $('#saves-copies'); copies.replaceChildren();
  if (!saves.copies.length) copies.append(el('div', 'muted', t('saves.nocopies')));
  for (const c of saves.copies) {
    copies.append(saveRow(c.automatic ? t('saves.auto') : c.name.replace(/^Imported: /, t('saves.importedName')), `${when(c.created)} · ${c.slots}${t('saves.slots')}`,
      [['saves.play', () => playCopy(c.id, 'saves.askPlay')], ['saves.use', () => changeSaves('restore', c.id, 'saves.askUse')], ['saves.delete', () => changeSaves('delete-copy', c.id, 'saves.askCopy')]]));
  }
}

// Puts a copy in the game and starts the chosen version with it.
async function playCopy(id, question) {
  if (!await ask(t(question))) return;
  try { saves = await invoke('change_saves', { action: 'restore', id }); renderSaves(); }
  catch (e) { toast(errText(e), 'err'); return; }
  const tag = $('#play-version').value;
  show('play');
  startGame(tag);
}

async function importSaves(directory) {
  const path = await T.dialog.open(directory ? { directory: true, title: t('saves.importDir') }
    : { title: t('saves.importZip'), filters: [{ name: 'ZIP', extensions: ['zip'] }] });
  if (!path) return;
  try {
    const [list, id] = await invoke('import_saves', { path });
    saves = list; renderSaves(); toast(t('saves.imported'), 'ok');
    await playCopy(id, 'saves.askImportPlay');
  } catch (e) { toast(errText(e), 'err'); }
}
$('#saves-import-dir').onclick = () => importSaves(true);
$('#saves-import-zip').onclick = () => importSaves(false);
$('#saves-over').onclick = () => changeSaves('start-over', '', 'saves.askOver');
$('#saves-keep').onclick = () => { changeSaves('keep', $('#saves-name').value.trim() || t('saves.name')); $('#saves-name').value = ''; };

T.event.listen('game-closed', ({ payload }) => {
  launchAt = null; stopping = false; pollSession();
  lastSession = payload;
  renderRecentSession();
  // The last run's screen, read from the runtime's own log (and the run before it, to compare).
  showLastRun(payload);
  loadPerf();
  // What the F1 menu saved in that game, and the pipelines it recorded.
  refreshState();
});

// A start that ended with an error before the game was played: its console closed with it, so
// the reason and the end of what it wrote are shown here.
T.event.listen('game-failed', ({ payload }) => {
  launchAt = null; stopping = false; pollSession();
  const f = payload;
  const body = $('#fps-body'); body.replaceChildren();
  const code = f.code == null ? '?' : `${f.code} (0x${(f.code >>> 0).toString(16).toUpperCase().padStart(8, '0')})`;
  const head = el('div', 'item warn');
  head.append(el('b', '', `⚠ ${fill(t('fail.title'), { tag: f.tag })}`), el('p', '', `${t(`fail.${f.why}`)} ${fill(t('fail.code'), { code })}`));
  body.append(head);
  if (!f.parts.length) body.append(el('p', 'muted small', t('fail.nothing')));
  for (const part of f.parts) {
    body.append(el('b', 'small', t(`fail.src.${part.source}`)));
    const pre = el('pre', 'fail-tail', part.lines.join('\n'));
    body.append(pre);
  }
  body.append(el('p', 'muted small', t('fail.help')));
  const report = el('button', 'ghost', t('report.zip')); report.onclick = createReport; body.append(report);
  try { $('#fps-dialog').showModal(); } catch { /* already open */ }
  refreshState();
});

// One ZIP on this PC (logs, settings, PC facts; personal data removed). Never sent anywhere.
async function createReport() {
  if (!await ask(t('report.ask'))) return;
  toast(t('report.making'), 'ok');
  try { const path = await invoke('create_report'); toast(fill(t('report.done'), { path }), 'ok'); }
  catch (e) { toast(errText(e), 'err'); }
}

async function analyse() {
  $('#pc-rec').replaceChildren(el('div', 'muted', t('pc.analysing')));
  try { analysis = await invoke('analyse_pc'); renderAnalysis(); renderHeroHardware(); }
  catch (e) { toast(String(e), 'err'); }
}

function pcVars() {
  const p = analysis.pc;
  return { vram: Math.round(p.vram_mb / 1024), cores: p.cores, ram: Math.round(p.ram_mb / 1024) };
}

function pickValue(item, v) {
  const pics = { 'series-s-fsr': 'pic.fsr', '1080p-fsr': 'pic.1080fsr' };
  if (item === 'picture') return t(pics[v] || v);
  if (item === 'fsr') return t(`q.${v}`);
  if (item === 'framegen') return v === '2' ? '2X' : t('off');
  if (item === 'rt') return t('rt.off');
  return `${v} %`;
}

function renderAnalysis() {
  if (!analysis) return;
  const p = analysis.pc; const vars = pcVars();
  const yn = (b) => (b == null ? t('unknown') : b ? t('yes') : t('no'));
  const facts = $('#pc-facts'); facts.replaceChildren();
  for (const [k, v] of [['f.cpu', `${p.cpu || t('unknown')} (${p.cores}/${p.threads})`], ['f.gpu', `${p.gpu || t('unknown')} · ${vars.vram} GB VRAM`],
    ['f.driver', p.driver || t('unknown')], ['f.ram', `${vars.ram} GB`], ['f.screen', p.width ? `${p.width}×${p.height} @ ${p.refresh} Hz` : t('unknown')],
    ['f.rebar', yn(p.rebar)], ['f.hags', yn(p.hags)], ['f.gamemode', yn(p.game_mode)], ['f.disk', p.free_disk_gb == null ? t('unknown') : `${p.free_disk_gb} GB`],
    ['f.win', p.windows_build || t('unknown')]]) facts.append(el('dt', '', t(k)), el('dd', '', v));
  const rec = $('#pc-rec'); rec.replaceChildren();
  // V2.4 on: Low / Medium / High, put only when pressed.
  const levels = !!state?.f10?.length;
  $('#btn-apply-rec').hidden = levels; $('#pc-unmeasured').textContent = t(levels ? 'lvl.note' : 'pc.unmeasured');
  if (levels) { $('#pc-tier').hidden = true; renderLevels(rec); }
  else
  // V1.7/V1.8 take none of the preset (F1 keys or texture room): the F1 menu note instead of picks.
  if (state && state.settings_in_game) {
    $('#pc-tier').hidden = true; $('#btn-apply-rec').disabled = true;
    rec.append(el('div', 'muted', t(state.launcher_switches ? 'f1.own.switches' : 'f1.own')));
  } else {
  const tier = $('#pc-tier'); tier.hidden = false; tier.textContent = fill(t(`tier.${analysis.recommendation.tier}`), vars);
  for (const pick of analysis.recommendation.picks.filter((p) => p.item !== 'rt' || !noRtSwitch())) {
    const d = el('div', 'item'); d.append(el('b', '', `${t(`item.${pick.item}`)}: ${pickValue(pick.item, pick.value)}`), el('p', '', fill(t(pick.why), vars)));
    rec.append(d);
  }
  for (const n of analysis.recommendation.notes) { const d = el('div', 'item warn'); d.append(el('b', '', '⚠'), el('p', '', fill(t(n), vars))); rec.append(d); }
  $('#btn-apply-rec').disabled = false;
  }
  const checks = $('#pc-checks'); checks.replaceChildren();
  for (const c of analysis.checks) {
    const d = el('div', `item ${c.ok ? 'ok' : 'warn'}`);
    d.append(el('b', '', `${c.ok ? (c.known ? '✓' : '?') : '⚠'} ${t(`chk2.${c.code}`)}`));
    if (!c.ok) d.append(el('p', '', t(c.fix))); else if (!c.known) d.append(el('p', '', t('unknown')));
    checks.append(d);
  }
}

async function renderLevels(box) {
  let list = [];
  try { list = await invoke('preset_levels'); } catch (e) { toast(errText(e), 'err'); }
  box.replaceChildren();
  for (const l of list) {
    const d = el('div', 'item');
    const changes = [`${t('play.picture')}: ${t(PICTURE_KEYS[l.picture])}`, `${t('s.rt')}: ${t(`f10.v.${l.ray_tracing ? 'on' : 'off'}`)}`,
      ...l.options.map(([k, v]) => `${t(`f10.k.${k}`)}: ${f10Value(k, v)}`)].join(' · ');
    const button = el('button', l.recommended ? 'primary-lvl ghost' : 'ghost', t(`lvl.${l.level}`));
    button.onclick = async () => {
      if (!await ask(fill(t('lvl.ask'), { level: t(`lvl.${l.level}`), changes }))) return;
      try { state = await invoke('apply_level', { level: l.level }); renderSettings(); renderChecks(); toast(t('saved'), 'ok'); }
      catch (e) { toast(errText(e), 'err'); }
    };
    d.append(button);
    if (l.recommended) d.append(el('b', 'small', ` ${t('lvl.recommended')}`));
    d.append(el('p', '', changes));
    box.append(d);
  }
}

const PICTURE_KEYS = { 'series-s-fsr': 'pic.fsr', '1080p-to-1440p': 'pic.1440', 'native-1440p': 'pic.native', '1080p-fsr': 'pic.1080fsr', 'series-s': 'pic.s', 'series-x': 'pic.x' };

async function applyRecommendation() {
  if (!analysis) return;
  try {
    // One click: the preset's F1 menu keys the chosen version takes, and the texture room; nothing else.
    state = await invoke('apply_recommendation');
    renderSettings(); renderChecks(); toast(t('pc.applied'), 'ok');
  } catch (e) { toast(errText(e), 'err'); }
}

async function loadPerf() {
  try {
    perfRows = await invoke('compare_versions');
    const h = await invoke('history'); lastSession = h.length ? h[h.length - 1] : lastSession;
  } catch { perfRows = []; }
  renderPerf();
}

function renderPerf() {
  const last = $('#perf-last'); if (!last) return; last.replaceChildren(el('h3', '', t('perf.last')));
  if (lastSession && lastSession.summary.windows) {
    const s = lastSession.summary; const dl = el('dl', 'facts');
    for (const [k, v] of [['col.version', `${versionLabel(lastSession.tag)} · ${lastSession.mode}`], ['fps.light', fps(s.light_fps)], ['fps.world', fps(s.world_fps)],
      ['fps.all', fps(s.all_fps)], ['fps.long', s.long_frames], ['fps.errors', s.errors], ['fps.minutes', s.minutes]]) dl.append(el('dt', '', t(k)), el('dd', '', String(v)));
    last.append(dl);
  } else last.append(el('div', 'muted', t('perf.none')));
  const table = $('#perf-table'); table.replaceChildren();
  if (!perfRows.length) return;
  const head = el('tr');
  for (const k of ['col.version', 'col.mode', 'col.sessions', 'col.light', 'col.world', 'col.all', 'col.long', 'col.errors', '']) head.append(el('th', '', k ? t(k) : ''));
  table.append(head);
  for (const r of perfRows) {
    const tr = el('tr');
    for (const v of [versionLabel(r.tag), r.mode, r.sessions, fps(r.light_fps), fps(r.world_fps), fps(r.all_fps), r.long_frames, r.errors]) tr.append(el('td', '', String(v)));
    const td = el('td');
    if (state?.installed.includes(r.tag)) {
      const b = el('button', 'ghost', t('play.button'));
      b.onclick = async () => { await saveConfig({ selected: r.tag }); show('play'); loadExperiments(); startGame(r.tag); };
      td.append(b);
    }
    tr.append(td); table.append(tr);
  }
}

// The PC's facts go into every report; a report without a played session says little: the first
// try says so, a second one goes on (a game that does not start has no session).
let toldNoSession = false;
async function beforeReport() {
  try { await invoke('analyse_pc'); } catch { /* the report says it is missing */ }
  const played = (await invoke('history')).length > 0;
  if (played || toldNoSession) return true;
  toldNoSession = true; toast(t('perf.noSession'), 'err');
  return false;
}

async function copyReport() {
  await beforeReport();
  const text = await invoke('perf_report');
  try { await navigator.clipboard.writeText(text); }
  catch {
    const area = el('textarea'); area.value = text; document.body.append(area); area.select();
    document.execCommand('copy'); area.remove();
  }
  toast(t('copied'), 'ok');
}

const mb = (b) => (b >= 1073741824 ? `${(b / 1073741824).toFixed(1)} GB` : `${(b / 1048576).toFixed(0)} MB`);

async function scanClean() {
  const list = $('#clean-list'); list.replaceChildren();
  let items = [];
  try { items = await invoke('cleanup_scan'); } catch (e) { toast(String(e), 'err'); }
  if (!items.length) list.append(el('div', 'muted', t('clean.empty')));
  for (const it of items) {
    const row = el('label', 'pickrow'); const box = el('input'); box.type = 'checkbox'; box.value = it.id;
    // Unfinished downloads and old logs ticked; versions only when the player ticks them.
    box.checked = it.kind !== 'version';
    const name = it.kind === 'logs' || it.kind === 'marks' ? `${it.label} ${t(`kind.${it.kind}`)}` : `${t(`kind.${it.kind}`)}: ${it.label}`;
    row.append(box, document.createTextNode(it.kind === 'marks' ? name : `${name} · ${mb(it.bytes)}`)); list.append(row);
  }
  $('#clean-delete').disabled = !items.length;
}

async function deleteClean() {
  const ids = $$('#clean-list input:checked').map((b) => b.value);
  if (!ids.length || !await ask(t('clean.ask'))) return;
  try { const freed = await invoke('cleanup_delete', { ids }); toast(t('clean.freed') + mb(freed), 'ok'); state = await invoke('get_state'); renderChecks(); }
  catch (e) { toast(errText(e), 'err'); }
  scanClean();
}

// Puts the player's own BCPack tables in place if they are anywhere usual; `loud`: say so even when all is fine.
async function findTables(loud) {
  try {
    const r = await invoke('detect_tables');
    state = r.state; renderSettings(); renderChecks();
    if (r.status === 'copied') toast(t('tables.copied') + r.path, 'ok');
    else if (r.status === 'invalid') toast(t('tables.invalid'), 'err');
    else if (r.status === 'missing') toast(t('tables.missing'), 'err');
    else if (loud) toast(t('tables.ok'), 'ok');
  } catch (e) { toast(String(e), 'err'); }
}

(async () => {
  // Local package discovery is independent of prerequisites and initial settings.
  // Even if startup state fails, Versions can show actual packages or a useful error.
  loadReleases();
  const gave = await invoke('give_default_picture').catch(() => false);
  wire();
  try {
    state = await invoke('get_state');
  } catch (err) {
    show('versions');
    toast(errText(err), 'err');
    return;
  } finally {
    $('#startup-splash').hidden = true;
  }
  show('play');
  pollSession();
  setInterval(() => { if (!document.hidden) pollSession(); }, 4500);
  setInterval(renderSession, 1000);
  invoke('launch_capabilities').then((value) => { capabilities = value; renderHeroHardware(); }).catch(() => {});
  invoke('analyse_pc').then((value) => { analysis = value; renderHeroHardware(); renderVramTarget(); }).catch(() => {});
  invoke('history').then((history) => { if (!lastSession) lastSession = history.at(-1) || null; renderRecentSession(); }).catch(() => {});
  if (state.tables_needed && !state.tables_ok) await findTables(false);
  renderSettings(); applyLang();
  if (gave) toast(t('defaults.given'), 'ok');
  ensureShell();
  checkUpdate();
  loadExperiments();
  showNewVersion();
  loadCache();
  loadPreplay();
})();

// Launcher 0.2.0: play from the phone (Sunshine + Moonlight).
Object.assign(STRINGS.en, {
  "nav.mobile": "Phone",
  "m.title": "Play on your phone",
  "m.check": "Check",
  "m.intro": "The game keeps running on this PC while you see and control it from your phone. Set it up once with these steps; the ones already done turn green.",
  "m.sun.h": "Install Sunshine on this PC",
  "m.sun.p": "It is free and sends the picture to the phone. The first time you open it, it asks you to create a user name and password: note them down, step 3 needs them.",
  "m.sun.b": "Download Sunshine",
  "m.pad.h": "Turn on the virtual gamepad",
  "m.pad.p": "For the phone’s buttons to reach the game, Sunshine needs a gamepad driver: ViGEmBus (free) or Sunshine’s own. It is a Windows driver, so installing it is your choice. Without it you see the picture, but the game gets no gamepad.",
  "m.pad.b": "How to install it",
  "m.add.h": "Add the game to Sunshine",
  "m.add.p": "Type your Sunshine user name and password and press “Add”. They are not saved anywhere.",
  "m.add.b": "Add",
  "m.user": "Sunshine user name",
  "m.pass": "Sunshine password",
  "m.moon.h": "Install Moonlight on the phone",
  "m.moon.p": "On Android or iPhone, search the store for “Moonlight Game Streaming”. It is free.",
  "m.moon.b": "See Moonlight",
  "m.pin.h": "Pair the phone",
  "m.pin.p": "With the phone on the same Wi-Fi, open Moonlight and tap your PC: it shows a 4-digit PIN. Press “Enter the PIN” and type it in the “PIN” tab of Sunshine’s page (a certificate warning in the browser is normal: it is your own PC).",
  "m.pin.b": "Enter the PIN",
  "m.go.h": "Play!",
  "m.go.p": "In Moonlight, tap “BY REZ AMD PORT PC EDITION”. The game opens on the PC by itself, with the version and settings of “Play”. Closing the game ends the connection. Play that version once on the PC first, so it prepares its shaders.",
  "m.fps.h": "Does it cost FPS?",
  "m.fps.p": "Only while you play on the phone: sending the video costs something. When you do not use it, the game runs exactly the same.",
  "m.touch.h": "Touch screen",
  "m.touch.p": "Moonlight can show buttons on the screen. They work for walking around and menus; for driving or aiming, a Bluetooth gamepad is better.",
  "m.away.h": "Away from home",
  "m.away.p": "Start on your own Wi-Fi. Playing from elsewhere needs a VPN such as Tailscale; do not open router ports.",
  "m.added": "Done: “BY REZ AMD PORT PC EDITION” is now in Sunshine.",
  "mobile.badLogin": "Wrong Sunshine user name or password.",
  "mobile.noLogin": "Type your Sunshine user name and password.",
  "mobile.notRunning": "Sunshine is not open on this PC (step 1).",
});
let mobileAdded = false;
async function loadMobile() {
  let s;
  try { s = await invoke('mobile_state'); } catch (e) { toast(String(e), 'err'); return; }
  const done = { 1: s.installed && s.running, 2: s.vigem, 3: mobileAdded };
  for (const [n, ok] of Object.entries(done)) $(`#mstep-${n}`).classList.toggle('done', !!ok);
}
async function addToSunshine() {
  const user = $('#m-user').value, pass = $('#m-pass');
  try {
    await invoke('mobile_add', { user, pass: pass.value });
    mobileAdded = true; toast(t('m.added'), 'ok');
  } catch (e) { toast(t(String(e)), 'err'); }
  pass.value = '';
  loadMobile();
}

// Launcher 0.2.1: the F1 menu's settings, all of them and the same file; what is kept of the preparation.
const RECOMMENDED = {
  REZ_MENU_PICTURE: 'series-s-fsr', REZ_MENU_FSR_QUALITY: 'quality', REZ_FSR_VERSION: '',REZ_MENU_FRAMEGEN: '2', REZ_ANISOTROPY: '16',
  REZ_FPS_LINE: '1', REZ_PANEL: '0', REZ_AMBIENT_FLOOR: '0',REZ_FULLSCREEN: '', REZ_MOUSE_CAPTURE: '', REZ_IME_ENGLISH: '',
  REZ_MOUSE_SENSITIVITY: '1', REZ_MOUSE_INVERT_Y: '0', REZ_FPS_CAP: '', REZ_DISCORD_PRESENCE: '',
  REZ_KEY_A: '', REZ_KEY_B: '', REZ_KEY_X: '', REZ_KEY_Y: '', REZ_PAD_A: '', REZ_PAD_B: '', REZ_PAD_X: '', REZ_PAD_Y: '',
};
Object.assign(STRINGS.en, {
  'g.picture': 'Picture', 'g.perf': 'Performance', 'g.input': 'Mouse, keyboard and gamepad', 'g.other': 'Other',
  's.cap': 'FPS limit (real frames; frame generation shows twice as many)', 'cap.none': 'No limit',
  's.interior': 'Interior light (the least light of a room no lamp or sun lights; nothing changes out of doors)',
  'interior.game': "The game's", 'interior.low': 'Low', 'interior.medium': 'Medium', 'interior.high': 'High',
  's.fsrver': 'AMD FSR version (3.1 is faster on RX 6000/7000 and a little softer)',
  'fsrver.auto': 'Automatic', 'fsrver.31': '3.1 (faster, softer)', 'fsrver.4': '4 (sharper)',
  's.sens': 'Mouse camera speed', 'sens.05': 'Low', 'sens.1': 'Normal', 'sens.15': 'High', 'sens.2': 'Very high', 'sens.3': 'Fastest',
  's.invert': 'Invert mouse camera Y',
  'key.a': 'Keyboard: A / confirm', 'key.b': 'Keyboard: B / back', 'key.x': 'Keyboard: X', 'key.y': 'Keyboard: Y',
  'key.enter': 'Enter (default)', 'key.space': 'Space', 'key.back': 'Backspace (default)', 'key.xdef': 'X (default)', 'key.ydef': 'Y (default)',
  'pad.a': 'Gamepad: A button', 'pad.b': 'Gamepad: B button', 'pad.x': 'Gamepad: X button', 'pad.y': 'Gamepad: Y button',
  'pad.adef': 'A (default)', 'pad.bdef': 'B (default)', 'pad.xdef': 'X (default)', 'pad.ydef': 'Y (default)',
  's.skipnote': 'Unticked, every start goes over the preparation before the game opens: with everything already kept it takes seconds.',
  'settings.note': "These are the game's F1 menu settings and the same file: what you change here shows in F1 and what you change in F1 shows here. Most apply at the next start.",
  'settings.version': 'Showing the settings the chosen version takes: ',
  'reset.ask': 'Set ALL settings to the recommended ones? Also the mouse, key and gamepad choices made in the F1 menu.',
  'cache.title': 'Kept shaders and pipelines',
  'cache.shaders': 'Shaders: {n} kept', 'cache.pipes': 'Pipelines: {ready} of {known} made', 'cache.lib': '{n} in the library',
  'cache.last': 'last preparation: {when}', 'cache.rt': ' (ray tracing)',
  'cache.kept': 'They are kept on your PC and used again at every start and between versions; the launcher never deletes them.',
  'cache.first': "No preparation has finished yet. The first one prepares all the game's shaders and takes several minutes: it is done once and kept. Pipelines are noted while you play and prepared at the next start.",
  'cache.nopipes': 'No pipelines noted yet: they are noted while you play, and the next start prepares them (that start takes longer).',
  'cache.new': "This version has not been prepared in this mode yet: its first start goes over the pipelines already noted. Translated shaders are used again if the version's translator has not changed.",
});

// What is kept of the shaders and pipelines (read from the newest finished preparation; nothing is written).
let cacheState = null;
async function loadCache() {
  try { cacheState = await invoke('cache_state', { tag: $('#play-version').value || '' }); } catch { cacheState = null; }
  renderCache();
}

function renderCache() {
  const box = $('#cache-state'); if (!box) return;
  box.hidden = !cacheState; if (!cacheState) return;
  const n = (v) => Number(v).toLocaleString(lang);
  const c = cacheState; const p = c.last;
  box.replaceChildren(el('b', '', t('cache.title')));
  // Versions that make their pipelines in the game: that cache's file, or what the first start does.
  if (c.in_game) {
    if (c.library_bytes) box.append(el('p', 'small', fill(t('cache.ingame'), { mb: mb(c.library_bytes), when: when(c.library_when) })));
    box.append(el('p', 'muted small', `${c.library_bytes ? '' : `${t('cache.ingame.first')} `}${t('cache.kept')}`));
    return;
  }
  if (!p) { box.append(el('p', 'muted small', t('cache.first'))); return; }
  const parts = [fill(t('cache.shaders'), { n: n(p.shaders) })];
  if (p.pipelines_known) parts.push(`${fill(t('cache.pipes'), { ready: n(p.pipelines_ready), known: n(p.pipelines_known) })}${p.library ? ` (${fill(t('cache.lib'), { n: n(p.library) })})` : ''}`);
  parts.push(fill(t('cache.last'), { when: when(c.last_when) }) + (p.kind === 'rt' ? t('cache.rt') : ''));
  box.append(el('p', 'small', parts.join(' · ')));
  const notes = [t('cache.kept')];
  if (!p.pipelines_known) notes.unshift(t('cache.nopipes'));
  else if (c.mode && !c.prepared) notes.unshift(t('cache.new'));
  box.append(el('p', 'muted small', notes.join(' ')));
}
// Launcher 0.3.0: the checks before PLAY, the last run's FPS screen, the preset by VRAM and RAM, sizes of the caches.
Object.assign(STRINGS.en, {
  'pp.title': 'Before you play', 'pp.allok': 'Everything is ready to play.',
  'pp.running': 'The game is not open', 'pp.running.block': 'The game (or a preparation) is already running: close it before starting it again.',
  'pp.folder': 'Game folder', 'pp.folder.warn': 'The game folder no longer has game_scarlett_master.exe: choose it again in Settings.',
  'pp.ttpf': 'Game graphics table (ttdb_graphics.ttpf)', 'pp.ttpf.warn': 'data\\ttdb\\graphics\\ttdb_graphics.ttpf is missing or is not 34,411,776 bytes (bytes: {n}): not version 1.0.2.1 of the game, or incomplete; the game may close or look wrong.',
  'pp.appdata0': 'appdata0.rpf beside the game', 'pp.appdata0.warn': 'appdata0.rpf is missing beside game_scarlett_master.exe: the game folder is incomplete and the game may close at its start.',
  'pp.disk': "Free space on the caches' drive: {n} GB", 'pp.disk.warn': "{n} GB are free on the caches' drive (under 10): the shader preparation and Windows' virtual memory need room. Free some space.",
  'pp.ram': 'Free RAM: {n} GB', 'pp.ram.warn': 'Only {n} GB of RAM are free (under 6): the game commits 9 to 12 GB. Close the browser and other programs before playing.',
  'pp.commit': 'Memory Windows can still commit: {n} GB', 'pp.commit.warn': 'Windows can commit only {n} GB more (under 8) and the game commits 9 to 12 GB: it may close for lack of memory. Close programs or let Windows manage the page file.',
  'pp.prepared': 'Version prepared', 'pp.prepared.info': 'This version is not prepared in this mode yet: the start prepares the shaders first and takes a few minutes (done once and kept).',
  'pp.driver': 'Graphics driver', 'pp.driver.warn': "Windows finds no graphics card with a driver of its own (only the basic adapter): install your card's driver (AMD Software: Adrenalin Edition, or NVIDIA's or Intel's).",
  'pp.unknown': 'could not be checked',
  'last.button': 'Last session: FPS', 'last.title': 'Last session', 'last.loading': "Reading the session's log…",
  'last.none': 'There is no session log yet: play and, when the game closes, it shows here.',
  'last.when': 'Ended', 'last.length': 'Length', 'last.min': ' min', 'last.setup': 'Picture and mode',
  'last.all': 'Real FPS (median of all that was played)', 'last.world': 'In the open world', 'last.light': 'In light scenes (cutscenes, interiors)',
  'last.low': 'Slow moments (9 windows of 10 are above)', 'last.long': 'Frames over 100 ms (stutters)', 'last.errors': 'ERROR lines in the log', 'last.warnings': 'Warnings (WARN)',
  'last.share': '{n} % of the time', 'last.breakdown': 'Breakdown', 'last.compare': 'Compared with the session before ({when})',
  'last.better': 'Better than the one before', 'last.worse': 'Worse than the one before', 'last.same': 'The same as the one before (under 3 % apart)',
  'last.noprev': 'There is no earlier played session to compare with.',
  'last.differs': 'Mind: the session before used another picture or mode ({what}), so the comparison is not a fair one.',
  'last.live': 'The game is open: these numbers are of the session in progress and may be incomplete.',
  'last.real': 'Real FPS: the frames the game draws. Frame generation shows twice as many on screen.',
  'last.before': 'before {v}',
  'tier.16': "Recommended profile: a card of 16 GB or more ({vram} GB). The test PC's class: the default settings.",
  'tier.12': 'Recommended profile: a 12 GB card ({vram} GB). The same picture as the defaults.',
  'tier.8': 'Recommended profile: an 8 GB card ({vram} GB). The same picture, with more VRAM left free against stutters.',
  'tier.low': 'Recommended profile: a card under 8 GB ({vram} GB). A lighter FSR and less room for textures; the port is not made for this size.',
  'pc.apply': 'Apply this profile',
  'pc.unmeasured': 'A recommendation, not a measurement: the port has only been tested on a Ryzen 5 3600X with an RX 9060 XT 16 GB and 48 GB of RAM. There are no numbers for other cards yet; if something runs worse, go back to "Recommended" in Settings. It changes only the picture, FSR, frame generation, filtering and the room for textures.',
  'note.ram.16': 'You have {ram} GB of RAM: the game commits 9 to 12 GB. With 16 GB or less close the browser and other programs before playing, and let Windows manage the page file; there can be stutters and crashes.',
  'note.ram.32': 'You have {ram} GB of RAM: enough, but the game commits 9 to 12 GB. Close a browser with many tabs or other big programs. (The test PC has 48 GB.)',
  'note.try.x': 'You have {cores} cores and {vram} GB of VRAM, more than the test PC: you can try the picture "1440p (1080p scene) + AMD FSR" in Play. It is not measured on your PC; if it runs worse, go back to Series S + FSR.',
  'why.room.full': '80 % of the VRAM for textures, the default (measured with 16 GB).',
  'clean.note': 'Only what is safe to delete: versions not chosen, unfinished downloads, logs older than 30 days and preparation marks of versions that are gone. Never the saved games, the settings or the shader caches. Nothing can be deleted while the game is open.',
  'kind.marks': 'preparation marks of versions no longer installed',
  'size.title': 'What takes how much', 'size.scan': 'Measure', 'size.measuring': 'Measuring… (with many shaders it takes a while)',
  'size.note': "The shader and pipeline caches are shared by every version and do not carry a version's name: the launcher cannot tell for certain which belong to a version you no longer have, so it shows them and does not delete them.",
  'size.shaders': 'Translated shaders', 'size.pipelines': 'Pipelines', 'size.images': "The game's program, prepared", 'size.logs': 'Logs', 'size.versions': 'Installed versions',
  'size.saves': 'Saved games', 'size.copies': 'Copies of saved games',
  'size.shared': 'kept', 'size.list': 'see the list above', 'size.never': 'never deleted', 'size.files': '{n} files', 'size.total': 'Total',
});

// The checks before PLAY (read on this PC; only "block" stops a start).
let preplay = [];
let preplayRequest = 0;
async function loadPreplay() {
  const tag = $('#play-version').value || '';
  const request = ++preplayRequest;
  let entries = [];
  try { entries = await invoke('preplay_checks', { tag }); } catch {}
  if (request === preplayRequest && tag === $('#play-version').value) {
    preplay = entries;
    renderPreplay();
    renderHeroHardware();
    renderReadiness();
  }
  return entries;
}

function renderPreplay() {
  const box = $('#preplay'); if (!box) return;
  box.hidden = !preplay.length; if (!preplay.length) return;
  box.replaceChildren(el('b', '', t('pp.title')));
  const bad = preplay.filter((c) => c.level !== 'ok');
  const list = el('div', 'rec');
  for (const c of bad) {
    const vars = { n: c.value ?? '?', files: (c.files || []).join(', ') };
    const d = el('div', `item ${c.level === 'warn' || c.level === 'block' ? 'warn' : ''}`);
    if (c.level === 'unknown') d.append(el('b', '', `? ${fill(t(`pp.${c.code}`), vars)}`), el('p', '', t('pp.unknown')));
    else d.append(el('b', '', `${c.level === 'info' ? 'ℹ' : '⚠'} ${fill(t(`pp.${c.code}.${c.level}`), vars)}`));
    const routes = { disk: 'storage', driver: 'pc', gpu: 'pc', ram: 'pc', commit: 'pc', dlls: 'versions' };
    if (c.code === 'folder' || routes[c.code]) {
      const action = el('button', 'ghost', c.code === 'folder' ? 'Choose folder' : 'Open diagnostics');
      action.type = 'button';
      action.onclick = () => c.code === 'folder' ? $('#pick-game').click() : show(routes[c.code]);
      d.append(action);
    }
    list.append(d);
  }
  const fine = preplay.filter((c) => c.level === 'ok').map((c) => `✓ ${fill(t(`pp.${c.code}`), { n: c.value ?? '?' })}`);
  if (!bad.length) { const d = el('div', 'item ok'); d.append(el('b', '', `✓ ${t('pp.allok')}`)); list.append(d); }
  box.append(list, el('p', 'muted small', fine.join(' · ')));
}

// The last run's FPS screen. `session`: the start that just ended (its version, when the launcher started it).
let lastRunBusy = false;
async function showLastRun(session) {
  if (lastRunBusy) return;
  lastRunBusy = true;
  const body = $('#fps-body'); body.replaceChildren(el('div', 'muted', t('last.loading')));
  try { $('#fps-dialog').showModal(); } catch { /* already open */ }
  let run = null; let live = false;
  try { run = await invoke('last_run'); live = (await loadPreplay()).some((c) => c.code === 'running' && c.level === 'block'); } catch (e) { toast(String(e), 'err'); }
  finally { lastRunBusy = false; }
  renderLastRun(run, session, live);
}

function renderLastRun(run, session, live) {
  const body = $('#fps-body'); body.replaceChildren();
  const last = run && run.last;
  if (!last) { body.append(el('div', 'muted', t('last.none'))); return; }
  const s = last.summary; const p = run.previous; const d = run.delta;
  const setup = (r) => [r.picture, r.mode].filter(Boolean).join(' · ') || '–';
  // A number with what it was the run before, when there is one.
  const withBefore = (now, before) => (p && before != null ? `${now}  (${fill(t('last.before'), { v: before })})` : String(now));
  const share = (n) => (s.windows ? ` · ${fill(t('last.share'), { n: Math.round((100 * n) / s.windows) })}` : '');
  if (live) body.append(el('div', 'item warn', t('last.live')));
  if (session && session.tag) body.append(el('div', '', session.tag));
  const head = el('dl', 'facts');
  for (const [k, v] of [['last.when', when(last.when)], ['last.length', `${s.minutes}${t('last.min')}`], ['last.setup', setup(last)]]) head.append(el('dt', '', t(k)), el('dd', '', v));
  body.append(head);
  if (!s.windows) { body.append(el('div', 'muted', t('fps.nodata'))); }
  else {
    const dl = el('dl', 'facts');
    const ps = p ? p.summary : {};
    for (const [k, v] of [
      ['last.all', withBefore(fps(s.all_fps), p && fps(ps.all_fps))],
      ['last.world', withBefore(fps(s.world_fps), p && fps(ps.world_fps)) + share(s.world_windows)],
      ['last.light', withBefore(fps(s.light_fps), p && fps(ps.light_fps)) + share(s.light_windows)],
      ['last.low', withBefore(fps(s.low_fps), p && fps(ps.low_fps))],
      ['last.long', withBefore(s.long_frames, p && ps.long_frames)],
    ]) dl.append(el('dt', '', t(k)), el('dd', '', v));
    body.append(el('b', '', t('last.breakdown')), dl, el('p', 'muted small', t('last.real')));
  }
  const errs = el('dl', 'facts');
  for (const [k, v] of [['last.errors', withBefore(s.errors, p && p.summary.errors)], ['last.warnings', withBefore(s.warnings, p && p.summary.warnings)]]) errs.append(el('dt', '', t(k)), el('dd', '', v));
  body.append(errs);
  if (!p) { body.append(el('p', 'muted small', t('last.noprev'))); return; }
  const cmp = el('div', 'rec');
  cmp.append(el('b', '', fill(t('last.compare'), { when: when(p.when) })));
  if (d && d.verdict) {
    const sign = (v) => (v == null ? '–' : `${v > 0 ? '+' : ''}${v.toFixed(1)}`);
    const line = el('div', `item ${d.verdict === 'better' ? 'ok' : d.verdict === 'worse' ? 'warn' : ''}`);
    line.append(el('b', '', `${t(`last.${d.verdict}`)}: ${sign(d.all_fps)} FPS`));
    cmp.append(line);
  }
  if (!run.same_settings) cmp.append(el('p', 'muted small', fill(t('last.differs'), { what: setup(p) })));
  body.append(cmp);
}

// How much each folder takes (measured only when asked: hundreds of thousands of shader files).
let sizes = null; let measuring = false;
async function scanSizes() {
  if (measuring) return;
  measuring = true; renderSizes();
  try { sizes = await invoke('cache_sizes'); } catch (e) { toast(String(e), 'err'); }
  finally { measuring = false; }
  renderSizes();
}

function renderSizes() {
  const list = $('#size-list'); if (!list) return; list.replaceChildren();
  if (measuring) { list.append(el('dd', 'muted', t('size.measuring'))); return; }
  if (!sizes) return;
  for (const p of sizes) {
    list.append(el('dt', '', t(`size.${p.id}`)),
      el('dd', '', `${mb(p.bytes)} · ${fill(t('size.files'), { n: Number(p.files).toLocaleString(lang) })} · ${t(`size.${p.rule}`)}`));
  }
  list.append(el('dt', '', t('size.total')), el('dd', '', mb(sizes.reduce((a, p) => a + p.bytes, 0))));
}
// Launcher 0.4.0: versions from beta.23 (their program carries the BCPack tables and makes its
// pipelines in the game at the first start) and the screen of a start that failed early.
Object.assign(STRINGS.en, {
  'own.note': "This version carries the texture tables inside it and makes its pipelines in the game. The picture options (FSR, DLSS, frame generation, FPS cap) are in the game's own menu and are kept beside your saved games; here the console (Series S or X) of the chosen picture is what counts.",
  'cache.ingame': 'Pipelines made and kept by the game: {mb} (last time: {when})',
  'cache.ingame.first': 'No pipelines kept yet: the first session makes them all before the game takes input (wait for the count at the top to finish; it takes a few minutes and is done once).',
  'size.engine': 'Shaders and pipelines (beta23 on)',
  'pp.firststart': 'Pipelines made', 'pp.firststart.info': 'The first session with this version makes every pipeline before the game takes input: wait for the count at the top to finish (a few minutes, once).',
  'pp.dlls': "The version's DLLs are all there", 'pp.dlls.warn': 'DLLs of this version are missing: {files}. The game may not start: uninstall it and install it again (and check whether the antivirus took them).',
  'pp.dlls.ask': 'Missing DLLs: {files}. The game will most likely not start; install the version again. Try to play anyway?',
  'fail.title': 'The session with {tag} closed with an error before it began',
  'fail.code': '(code {code})',
  'fail.dll': 'A DLL is missing: install Microsoft Visual C++ 2015-2022 x64 and try again.',
  'fail.olddll': 'A system DLL is too old: update Windows and the graphics driver.',
  'fail.cpu': 'This processor lacks an instruction this version uses: choose the build for your processor.',
  'fail.crash': 'The program closed suddenly (often the graphics driver): update the driver and try again.',
  'fail.memory': 'Windows ran out of memory: close programs or enlarge the page file.',
  'fail.internal': 'The program stopped itself after an internal error.',
  'fail.error': 'The start reported an error: the lines below say which.',
  'fail.other': 'The start ended with an error: the lines below say which.',
  'fail.nothing': 'The start left nothing written.',
  'fail.src.script': 'Start', 'fail.src.log': "Game log (end)", 'fail.src.console': "Game console (end)",
  'fail.help': 'If you do not know what to do, copy these lines and share them on Discord.',
  'cap.own': "FPS cap: in this version it is set in the game's own menu (F1).",
  's.intro': 'Skip intro', 's.intronote': 'From beta23: the game starts without the intro. Off by default.',
  'f1.own': "In this version the picture, AMD FSR, frame generation, texture filtering, mouse, keyboard, gamepad and Discord are chosen in the game's own menu (F1) and kept beside your saved games.",
  'f1.own.switches': "In this version the picture, AMD FSR, texture filtering, mouse, keyboard, gamepad and Discord are chosen in the game's own menu (F1) and kept beside your saved games, except the Play page's frame generation, HDR and image quality, which override the F1 menu.",
  'profile.own': "In this version profiles change nothing: everything is chosen in the game's own menu (F1).",
});

Object.assign(STRINGS.en, {
  'pp.gpu': 'Supported graphics card (mesh shaders)',
  'pp.gpu.warn': 'Your GPU is not supported: RX 6000 (RDNA2) minimum. RX 5000 (RDNA1) and cards without mesh shaders cannot run this engine; the game may not start or may close.',
  'pp.gpu.ask': 'Your GPU is not supported: RX 6000 (RDNA2) minimum. The game may not start or may close. Play anyway?',
});
Object.assign(STRINGS.en, {
  'nav.mods': 'Mods', 'mods.title': 'Mods', 'mods.menu': 'Mod menu (story mode)',
  'mods.intro': "Optional and off by default. ReZ Menu (with the ReZ look, keys that don't clash with the engine). Car and NPC spawners, bodyguards, player powers, weapons, vehicle workshop, teleport, world controls, sandbox powers and a camera studio. Search all options or pin favourites with Tab. The launcher verifies the bundled menu and installs it when enabled. Opens with F2.",
  'mods.warn': 'Warning: story mode only, at your own risk, never online. A trainer can affect your saved games: back them up (Saves page) before using it.',
  'mods.choice': 'Menu in the game', 'mods.off.name': 'Off',
  'mods.install': 'Install / update', 'mods.uninstall': 'Uninstall',
  'mods.none': 'Not installed.', 'mods.state': '{tag} installed (SHA-256 {sha}…).',
  'mods.on': 'In the game: {name}, opens with {key}.', 'mods.offnow': 'Off: the game starts without a mod menu.',
  'mods.local': 'Local test: ReZ Menu installs from the zip in REZ_REZ_MENU_ZIP.',
  'mods.ready': 'Ready to install: {ver} came with your game version (works offline).',
  'mods.update_available': 'Update available: {ver}.',
  'mods.working': 'Downloading and checking…', 'mods.done': '{name} installed, checked and chosen.',
  'mods.needinstall': 'Install {name} first.',
  'mods.bogdy.by': 'by ReZ (MIT)',
  'mods.credits': 'Credits and licences',
  'mods.credits.p': 'Third-party credits and licences are in the NOTICE.md file beside the launcher and in \u201cView licences\u201d.',
  'mods.lic.bogdy': 'View licences (ReZ Menu)',
});
let modsState = null;
function renderMods(s) {
  modsState = s;
  const byId = Object.fromEntries((s.menus || []).map((m) => [m.id, m]));
  for (const r of document.querySelectorAll('input[name="mods-choice"]')) {
    r.checked = r.value === s.choice;
    r.disabled = r.value !== 'off' && !(byId[r.value] && byId[r.value].installed);
  }
  for (const id of ['bogdy']) {
    const m = byId[id] || {};
    let text = m.installed ? t('mods.state').replace('{tag}', m.tag).replace('{sha}', (m.sha256 || '').slice(0, 12)) : (m.bundled ? t('mods.ready').replace('{ver}', m.bundled) : t('mods.none'));
    if (m.update_available) text += ' ' + t('mods.update_available').replace('{ver}', m.bundled);
    $(`#mods-${id}`).textContent = text;
    $(`#mods-uninstall-${id}`).disabled = !m.installed;
    $(`#mods-lic-${id}`).disabled = !m.installed;
  }
  const on = byId[s.choice];
  let status = on ? t('mods.on').replace('{name}', on.name).replace('{key}', on.menu_key) : t('mods.offnow');
  if (s.local_test) status += ' ' + t('mods.local');
  $('#mods-status').textContent = status;
}
async function loadMods() {
  try { renderMods(await invoke('mods_state')); } catch (e) { toast(String(e), 'err'); }
  loadWebMods();
}
// Local entries from the retired community catalog.
Object.assign(STRINGS.en, { 'wm.title': 'Community mods', 'wm.intro': "The community catalog is no longer available.", 'wm.warn': 'These are third-party programs, not mine: read their code before using them. Not tested on ReZ-AMD unless it says so.', 'wm.refresh': 'Refresh list', 'wm.site': 'Open the site', 'wm.download': 'Download', 'wm.update': 'Update', 'wm.open': 'Open folder', 'wm.remove': 'Remove', 'wm.source': 'Source', 'wm.installed': 'Downloaded: {tag}', 'wm.works': 'Works on: {list}', 'wm.offline': 'offline: saved copy', 'wm.updated': 'updated {when}', 'wm.empty': 'No mods in the list.', 'wm.done': '{name} downloaded.' });
async function loadWebMods() {
  const box = $('#wm-list'); if (!box) return;
  let list, have;
  try { [list, have] = await Promise.all([invoke('webmods_list'), invoke('webmods_installed')]); }
  catch (err) { box.textContent = String(err); return; }
  const tags = Object.fromEntries(have.map((h) => [h.id, h.tag]));
  $('#wm-updated').textContent = [list.offline ? t('wm.offline') : '', list.updated ? t('wm.updated').replace('{when}', new Date(list.updated).toLocaleString()) : ''].filter(Boolean).join(' · ');
  box.replaceChildren();
  if (!list.mods.length) { box.textContent = t('wm.empty'); return; }
  for (const m of [...list.mods].sort((a, b) => b.likes - a.likes)) {
    const row = document.createElement('div'); row.className = 'item';
    const title = document.createElement('b'); title.textContent = m.name;
    const meta = document.createElement('span'); meta.className = 'muted small'; meta.textContent = ` ${m.category} · ♥ ${m.likes} · ${m.repo}`;
    const desc = document.createElement('p'); desc.className = 'small'; desc.textContent = m.description;
    const works = document.createElement('p'); works.className = 'muted small'; works.textContent = (m.works.length ? t('wm.works').replace('{list}', m.works.join(', ')) : '') + (tags[m.id] ? ' · ' + t('wm.installed').replace('{tag}', tags[m.id]) : '');
    const btns = document.createElement('div'); btns.className = 'row-buttons';
    const mk = (label, fn, cls = 'ghost') => { const b = document.createElement('button'); b.className = cls; b.textContent = label; b.onclick = fn; btns.append(b); return b; };
    mk(tags[m.id] ? t('wm.update') : t('wm.download'), async (ev) => {
      const b = ev.currentTarget; b.disabled = true;
      try { await invoke('webmods_install', { id: m.id }); toast(t('wm.done').replace('{name}', m.name), 'ok'); } catch (err) { toast(String(err), 'err'); }
      loadWebMods();
    });
    if (tags[m.id]) { mk(t('wm.open'), () => invoke('webmods_open', { id: m.id }).catch((err) => toast(String(err), 'err'))); mk(t('wm.remove'), async () => { try { await invoke('webmods_remove', { id: m.id }); } catch (err) { toast(String(err), 'err'); } loadWebMods(); }); }
    mk(t('wm.source'), () => invoke('open_link', { which: 'repo:' + m.repo }).catch(() => {}));
    row.append(title, meta, desc, works, btns); box.append(row);
  }
}
$('#wm-refresh') && ($('#wm-refresh').onclick = loadWebMods);
for (const id of ['bogdy']) {
  $(`#mods-install-${id}`).onclick = async () => {
    const b = $(`#mods-install-${id}`); b.disabled = true; $(`#mods-${id}`).textContent = t('mods.working');
    try {
      const s = await invoke('mods_install', { id }); renderMods(s);
      toast(t('mods.done').replace('{name}', (s.menus.find((m) => m.id === id) || {}).name || id), 'ok');
    } catch (e) { toast(String(e), 'err'); loadMods(); }
    b.disabled = false;
  };
  $(`#mods-uninstall-${id}`).onclick = async () => {
    try { renderMods(await invoke('mods_uninstall', { id })); } catch (e) { toast(String(e), 'err'); }
  };
  $(`#mods-lic-${id}`).onclick = async () => {
    try { await invoke('mods_licences', { id }); } catch (e) { toast(String(e), 'err'); }
  };
}
for (const r of document.querySelectorAll('input[name="mods-choice"]')) {
  r.onchange = async () => {
    try { renderMods(await invoke('mods_choose', { choice: r.value })); }
    catch (e) { toast(String(e), 'err'); loadMods(); }
  };
}
// After a download: the new version's pipelines made in the background (Play stops it).
Object.assign(STRINGS.en, { 'bg.translating': 'Shaders for {tag} in the background: {done} of {total}', 'bg.making': 'Pipelines for {tag} in the background: {done} of {total}', 'bg.done': "The new version's pipelines are ready." });
let backgroundPrep = false;
T.event.listen('bg-prepare-progress', ({ payload }) => {
  if (preparing) return;
  backgroundPrep = true;
  $('#prep-tail').hidden = true;
  $('#prep-cancel').hidden = false;
  $('#prep-skip').hidden = true;
  preparationProgress(payload);
});
T.event.listen('bg-prepare-end', ({ payload: why }) => {
  if (!backgroundPrep) return;
  backgroundPrep = false;
  if (preparing) return;
  $('#prep').hidden = true;
  if (why !== 'cancelled') toast(why || t('bg.done'), why ? 'err' : 'ok');
});

// Launcher 1.1.0: Storage. Where the game keeps its caches, saved games and F1 settings, how much
// each takes (measured in the background) and the safe things to do with them.
Object.assign(STRINGS.en, {
  'nav.storage': 'Storage', 'st.title': 'Storage', 'st.measure': 'Measure again',
  'st.note': 'Everything is on your PC, in %LOCALAPPDATA%\\ReZ. Sizes are measured in the background.',
  'st.move': 'Change cache folder…',
  'st.usual': 'Use the usual folder',
  'st.purge': 'Delete all shaders and pipelines',
  'st.driver': 'Also delete the graphics driver cache (AMD / DirectX): every game uses it',
  'st.moved': 'Cache folder saved. The old one stays where it was; the next start prepares again (about an hour or more).',
  'st.askpurge': 'Delete ALL shaders and pipelines? The next start has to prepare them again (about an hour or more). Saves and settings are not touched.',
  'st.purged': 'Deleted: {size} freed',
  'st.caches': 'Game cache',
  'st.cachenote': 'Translated shaders, pipelines and decoded textures. Deleting it frees space or fixes a damaged cache; your saved games and settings are not touched. The next start prepares the shaders again and takes much longer (once).',
  'st.c.engine': 'Shaders, pipelines and textures (V1 and beta23 on)', 'st.c.preload': 'Shaders and pipelines of the betas before beta23', 'st.c.old': 'Cache of the first betas',
  'st.saves': 'Saved games',
  'st.savesnote': "The saves and the game's local storage. The launcher never deletes them: a restore first backs up the current ones and moves them aside.",
  'st.settings': 'Settings file (F1 menu)',
  'st.backupdir': 'Backup folder', 'st.default': 'Default',
  'st.open': 'Open folder', 'st.delete': 'Delete', 'st.backup': 'Back up now', 'st.restore': 'Restore from backup…', 'st.openbackups': 'Open backups',
  'st.measuring': 'measuring…', 'st.missing': 'not there (yet)', 'st.files': '{n} files', 'st.modified': 'last modified: {when}',
  'st.askDelete': 'Delete "{what}" ({size})?\n\nThe game must be closed. Your saved games and settings are not touched. The next start prepares the shaders again and takes much longer (once).',
  'st.deleted': 'Cache deleted: {size} freed. The next start prepares the shaders again.',
  'st.backedup': 'Backup saved: {path}',
  'st.askRestore': 'Restore the saved games from "{file}"?\n\nThe game must be closed. Your current saved games are backed up to the backup folder first and moved aside (not deleted).',
  'st.restored': 'Saved games restored. Backup of the previous ones: {path}', 'st.restoredNone': 'Saved games restored.',
  'st.pickzip': 'Choose a saved games backup (.zip)',
  'pre.cpu3': 'This version is built for x86-64-v3 (AVX2, BMI2, FMA: Ryzen and Intel from Haswell on) and your processor lacks some of those instructions: it will most likely close at start. Continue anyway?',
});
var storageState = null; var storageMeasuring = false;
const backupDir = () => { try { return localStorage.getItem('backupDir') || ''; } catch { return ''; } };
const size = (b) => (b == null ? '' : b >= 1073741824 ? `${(b / 1073741824).toFixed(2)} GB` : b >= 1048576 ? `${(b / 1048576).toFixed(1)} MB` : `${Math.ceil(b / 1024)} KB`);

async function loadStorage() {
  try { storageState = await invoke('storage_state', { measure: false, backups: backupDir() || null }); } catch (e) { toast(errText(e), 'err'); }
  storageMeasuring = true; renderStorage();
  try { storageState = await invoke('storage_state', { measure: true, backups: backupDir() || null }); } catch (e) { toast(errText(e), 'err'); }
  finally { storageMeasuring = false; }
  renderStorage();
}

function storageFacts(p, extra) {
  if (!p.exists) return t('st.missing');
  if (p.bytes == null) return storageMeasuring ? t('st.measuring') : '';
  const bits = [size(p.bytes)];
  if (p.files != null && p.files !== 1) bits.push(fill(t('st.files'), { n: Number(p.files).toLocaleString(lang) }));
  if (p.modified) bits.push(fill(t('st.modified'), { when: when(p.modified) }));
  if (extra) bits.push(extra);
  return bits.join(' · ');
}

function storageRow(title, p, buttons, extra) {
  const row = el('div', 'saverow st-row'); const left = el('div', 'st-left');
  left.append(el('div', '', title), el('div', 'st-path', p.path), el('div', 'muted small', storageFacts(p, extra)));
  const actions = el('div', 'row-buttons');
  for (const [key, run, off] of buttons) { const b = el('button', 'ghost', t(key)); b.onclick = run; b.disabled = !!off; actions.append(b); }
  row.append(left, actions);
  return row;
}

function renderStorage() {
  const box = $('#st-caches'); if (!box || !storageState) return;
  box.replaceChildren();
  for (const c of storageState.caches) {
    const parts = (c.parts || []).filter(([, b]) => b > 0).slice(0, 5).map(([n, b]) => `${n} ${size(b)}`).join(', ');
    // The older caches are shown only when they are there.
    if (!c.exists && c.id !== 'engine') continue;
    box.append(storageRow(t(`st.c.${c.id}`), c, [['st.open', () => openFolder(`cache-${c.id}`)], ['st.delete', () => deleteCache(c), !c.exists]], parts));
  }
  box.append(cacheTools());
  const s = $('#st-saves'); s.replaceChildren();
  s.append(storageRow(t('st.saves'), storageState.saves, [['st.open', () => openFolder('saves')], ['st.backup', backupNow, !storageState.saves.exists], ['st.restore', restoreBackup], ['st.openbackups', openBackups]]));
  $('#st-backup-dir').value = backupDir() || storageState.backups;
  const f = $('#st-settings'); f.replaceChildren();
  f.append(storageRow('settings.ini', storageState.settings, [['st.open', () => openFolder('settings')]]));
}

// Move the engine's cache, or delete every shader and pipeline cache.
function cacheTools() {
  const box = el('div', 'st-left');
  const buttons = el('div', 'row-buttons');
  const driver = el('input'); driver.type = 'checkbox';
  const label = el('label', 'muted small'); label.append(driver, ' ' + t('st.driver'));
  for (const [key, run] of [['st.move', moveCache], ['st.usual', () => setCacheDir(null)], ['st.purge', () => purgeCaches(driver.checked)]]) {
    const b = el('button', 'ghost', t(key)); b.onclick = run; buttons.append(b);
  }
  box.append(buttons, label);
  return box;
}

async function moveCache() {
  const dir = await T.dialog.open({ directory: true, title: t('st.move') });
  if (dir) await setCacheDir(dir);
}

async function setCacheDir(folder) {
  try { await invoke('storage_set_cache_dir', { folder }); toast(t('st.moved')); } catch (e) { toast(errText(e), 'err'); }
  loadStorage(); loadCache(); loadPreplay();
}

async function purgeCaches(driver) {
  if (!(await ask(t('st.askpurge')))) return;
  try { const freed = await invoke('storage_purge', { driver }); toast(fill(t('st.purged'), { size: size(freed) })); } catch (e) { toast(errText(e), 'err'); }
  loadStorage(); loadCache(); loadPreplay();
}

async function openFolder(which) {
  try { await invoke('open_folder', { which }); } catch (e) { toast(errText(e), 'err'); }
}
async function openBackups() {
  try { await invoke('open_folder', { which: 'backups', path: backupDir() || null }); } catch (e) { toast(errText(e), 'err'); }
}

async function deleteCache(c) {
  if (!await ask(fill(t('st.askDelete'), { what: t(`st.c.${c.id}`), size: c.bytes == null ? '?' : size(c.bytes) }))) return;
  try {
    const freed = await invoke('storage_delete_cache', { id: c.id });
    toast(fill(t('st.deleted'), { size: size(freed) }), 'ok');
    refreshState();
  } catch (e) { toast(errText(e), 'err'); }
  loadStorage();
}

async function backupNow() {
  try { const path = await invoke('storage_backup', { folder: backupDir() || null }); toast(fill(t('st.backedup'), { path }), 'ok'); }
  catch (e) { toast(errText(e), 'err'); }
}

async function restoreBackup() {
  const path = await T.dialog.open({ title: t('st.pickzip'), defaultPath: backupDir() || storageState?.backups || undefined, filters: [{ name: 'ZIP', extensions: ['zip'] }] });
  if (!path) return;
  if (!await ask(fill(t('st.askRestore'), { file: String(path).split(/[\\/]/).pop() }))) return;
  try {
    const auto = await invoke('storage_restore', { path, folder: backupDir() || null });
    toast(auto ? fill(t('st.restored'), { path: auto }) : t('st.restoredNone'), 'ok');
    saves = null;
  } catch (e) { toast(errText(e), 'err'); }
  loadStorage();
}

$('#st-measure').onclick = loadStorage;
$('#st-backup-pick').onclick = async () => {
  const dir = await T.dialog.open({ directory: true, title: t('st.backupdir') });
  if (!dir) return;
  try { localStorage.setItem('backupDir', String(dir)); } catch {}
  renderStorage();
};
$('#st-backup-default').onclick = () => { try { localStorage.removeItem('backupDir'); } catch {} renderStorage(); };

// Launcher 1.4.0: AMD / NVIDIA beside PLAY and NVIDIA's panel. Only for a version whose start takes
// GPU_VENDOR (engine V2.0 on): with an earlier one nothing here shows and the page is 1.3.0's.
Object.assign(STRINGS.en, {
  'gpu.label': 'Graphics', 'gpu.none': 'no AMD or NVIDIA card',
  'gpu.warn': 'No {vendor} graphics card was found in this PC (found: {found}). You can play like this, but the game may not start or may use another card.',
  'pic.fsr.nv': 'Series S + DLSS/FSR · recommended', 'pic.1080fsr.nv': '1440p (1080p scene) + DLSS/FSR (+FG)', 'q.perf.nv': 'Performance (DLSS/FSR)',
  'nv.upscaler': 'Upscaler: DLSS / FSR',
  'nv.upscaler.note': 'With the DLSS files the game upscales with DLSS ("Quality" = native DLAA); without them, with FSR. The mode (DLAA, Quality… Ultra performance) and NIS sharpening are chosen in the F1 menu.',
  'nv.upscaler.nodlss': 'Your card has no DLSS (it needs an RTX): the game upscales with FSR.',
  'nv.dlss.ok': 'DLSS {v} installed and checked.', 'nv.dlss.partial': 'DLSS is incomplete (frame generation or Streamline missing): press “Install DLSS” (or PLAY and it downloads by itself).',
  'nv.dlss.missing': 'DLSS is not installed: the game will use FSR.', 'nv.dlss.get': 'Install DLSS', 'nv.dlss.again': 'Reinstall DLSS', 'nv.license': 'NVIDIA licence',
  'nv.dlss.ask': 'The launcher will download DLSS and Streamline {v} (official files signed by NVIDIA, about 58 MB) from GTAHub and check every file with SHA-256. Do you accept the NVIDIA licence and want to install them?',
  'nv.dlss.down': 'Downloading and checking NVIDIA DLSS…', 'nv.dlss.install': 'Checked; putting the files in place…', 'nv.dlss.done': 'DLSS installed and checked.', 'nv.dlss.fail': 'DLSS could not be installed: ',
  'nv.fg.': 'The F1 menu’s (recommended)', 'nv.fg.off': 'Off', 'nv.fg.dlss': 'DLSS Frame Generation 2X', 'nv.fg.mfg': 'DLSS multi-frame 4X (RTX 50)', 'nv.fg.fsr': 'AMD FSR Frame Generation 2X',
  'nv.fg.note.': 'The game uses what its F1 menu says.',
  'nv.fg.note.off': 'No frame generation: lower latency.',
  'nv.fg.note.dlss': 'Needs DLSS upscaling and about 40 real FPS to look right.',
  'nv.fg.note.mfg': 'Up to 3 generated pictures per real one (RTX 50 series). Needs DLSS; below 50 real FPS it can show artefacts.',
  'nv.fg.note.fsr': "Your card has no DLSS Frame Generation (RTX 40 and newer): AMD FSR's is used, which works on RTX 20/30.",
  'nv.fg.note.nogen': ' This version does not let the launcher pick the generator: if F1 has another one, that one is used.',
  'nv.unlock': 'RTX 30 FG unlock (experimental)',
  'nv.unlock.note': 'Experimental and unsupported. It uses a third-party file (winmm.dll) that you must get and place yourself in this version\'s "mfg" folder ("Open versions" in Settings). The launcher neither downloads nor links it: use it at your own risk.',
  'nv.unlock.missing': 'mfg\\winmm.dll is not in this version\'s folder: the switch stays disabled.', 'nv.unlock.ready': 'mfg\\winmm.dll found.',
  'nv.reflex': 'Reflex', 'nv.reflex.note': 'NVIDIA Reflex (On / On + Boost) is chosen in the game\'s F1 menu: it lowers mouse and pad latency.',
  'nv.heap': 'NVIDIA driver', 'nv.heap.note': "Raises the driver's shader heap to 2048 MiB for this game only (avoids \"device lost\" crashes). Windows asks for administrator permission.",
  'nv.heap.on': 'Optimise NVIDIA driver (recommended)', 'nv.heap.off': 'Remove', 'nv.heap.done': 'NVIDIA driver optimised: 2048 MiB shader heap for this game.',
  'nv.heap.removed': 'NVIDIA driver profile removed.', 'nv.heap.cancelled': 'Cancelled: Windows did not get administrator permission.', 'nv.heap.fail': 'The driver could not be changed: ',
});

let dlssBusy = false;
// A version the page shows whose start takes GPU_VENDOR, started on NVIDIA.
const onNvidia = () => !!(state?.gpu?.supported && state.gpu.vendor === 'NVIDIA');

function renderGpu() {
  if (!state || !state.gpu) return;
  const g = state.gpu; const nv = onNvidia();
  $('#play-amd-profile-field').hidden = !state.amd_nitidez_supported || g.vendor !== 'AMD';
  $('#gpu-field').hidden = !g.supported;
  $$('.gpu-pick button').forEach((b) => {
    const on = b.dataset.gpu === g.vendor;
    b.setAttribute('aria-checked', String(on)); b.tabIndex = on ? 0 : -1;
  });
  // The choice differs from every card found: said, but allowed.
  const warn = $('#gpu-warn');
  warn.hidden = !g.supported || g.present.includes(g.vendor);
  if (!warn.hidden) warn.textContent = fill(t('gpu.warn'), { vendor: g.vendor, found: g.present.length ? g.present.join(', ') : t('gpu.none') });
  // AMD keeps the page as it was; NVIDIA has its own frame generation (in its panel) and its
  // upscaler named where AMD FSR was.
  if (state.launcher_switches) $('#play-fg-field').hidden = nv;
  for (const [sel, key] of [['#play-picture option[value="series-s-fsr"]', 'pic.fsr'], ['#play-picture option[value="1080p-fsr"]', 'pic.1080fsr'], ['#play-quality option[value="performance"]', 'q.perf']]) {
    const o = $(sel); if (o) o.textContent = t(nv ? `${key}.nv` : key);
  }
  $('#nv-panel').hidden = !nv;
  if (!nv) return;
  const rtx = g.nv_generation !== 'other';
  $('#nv-card').textContent = g.nvidia_name || '';
  $('#nv-upscaler-note').textContent = t(rtx ? 'nv.upscaler.note' : 'nv.upscaler.nodlss');
  if (!dlssBusy) {
    const st = $('#nv-dlss-status');
    st.textContent = fill(t(`nv.dlss.${g.dlss}`), { v: g.dlss_version }); st.className = `nv-status ${g.dlss === 'ok' ? 'ok' : 'bad'}`;
    $('#nv-dlss-get').textContent = t(g.dlss === 'ok' ? 'nv.dlss.again' : 'nv.dlss.get');
  }
  $('#nv-dlss-get').hidden = !rtx || !isV22(state.config.selected);
  $('#nv-dlss-get').disabled = dlssBusy;
  // Frame generation: what this card offers.
  const fg = $('#nv-fg'); const choices = g.nv_fg_choices || [''];
  fg.replaceChildren(...choices.map((c) => new Option(t(`nv.fg.${c}`), c)));
  const chosen = choices.includes(state.config.nv_frame_generation) ? state.config.nv_frame_generation : '';
  fg.value = chosen;
  $('#nv-fg-note').textContent = t(`nv.fg.note.${chosen}`) + (chosen === 'fsr' && !g.frame_generator_key ? t('nv.fg.note.nogen') : '');
  // The RTX 20/30 unlock: only where the start takes it; usable only with the player's own file.
  const unlock = g.mfg_unlocker_supported && ['rtx20', 'rtx30'].includes(g.nv_generation);
  $('#nv-unlock').hidden = !unlock;
  if (unlock) {
    const box = $('#nv-unlock-on');
    box.disabled = !g.mfg_unlocker_file; box.checked = !!state.config.mfg_unlocker && g.mfg_unlocker_file;
    $('#nv-unlock-note').textContent = `${t('nv.unlock.note')} ${t(g.mfg_unlocker_file ? 'nv.unlock.ready' : 'nv.unlock.missing')}`;
  }
  $('#nv-heap').hidden = !g.nv_profile;
}

async function pickGpu(vendor) {
  if (!state?.gpu || state.gpu.vendor === vendor) return;
  await saveConfig({ gpu_vendor: vendor });
}
$$('.gpu-pick button').forEach((b) => {
  b.onclick = () => pickGpu(b.dataset.gpu);
  // A radio group: the arrows move the choice.
  b.onkeydown = (e) => {
    if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(e.key)) return;
    e.preventDefault();
    const other = $$('.gpu-pick button').find((x) => x !== b);
    pickGpu(other.dataset.gpu).then(() => other.focus());
  };
});
$('#nv-fg').onchange = (e) => saveConfig({ nv_frame_generation: e.target.value });
$('#nv-unlock-on').onchange = (e) => saveConfig({ mfg_unlocker: e.target.checked });

$('#nv-dlss-get').onclick = async () => {
  const tag = $('#play-version').value; if (!tag || dlssBusy) return;
  // NVIDIA's licence first: nothing is fetched without a yes.
  if (!await ask(fill(t('nv.dlss.ask'), { v: state.gpu.dlss_version }))) return;
  dlssBusy = true; renderGpu();
  const bar = $('#nv-dlss-bar'); bar.hidden = false; bar.firstChild.style.width = '0%';
  $('#nv-dlss-status').textContent = fill(t('nv.dlss.down'), { pct: 0 });
  try { state = await invoke('install_dlss', { tag }); toast(t('nv.dlss.done'), 'ok'); }
  catch (e) { toast(t('nv.dlss.fail') + errText(e), 'err'); }
  finally { dlssBusy = false; bar.hidden = true; renderSettings(); renderChecks(); }
};
T.event.listen('dlss-progress', ({ payload: p }) => {
  if (!dlssBusy) return;
  const pct = p.total ? Math.min(100, (p.done / p.total) * 100) : 0;
  $('#nv-dlss-bar').firstChild.style.width = `${p.stage === 'verify' ? pct : 100}%`;
  $('#nv-dlss-status').textContent = p.stage === 'verify' ? t('nv.dlss.down') : t('nv.dlss.install');
});

async function nvProfile(action, btn) {
  const tag = $('#play-version').value; if (!tag) return;
  btn.disabled = true;
  try { await invoke('nv_profile', { tag, action }); toast(t(action === 'install' ? 'nv.heap.done' : 'nv.heap.removed'), 'ok'); }
  catch (e) { toast(String(e) === 'cancelled' ? t('nv.heap.cancelled') : t('nv.heap.fail') + errText(e), 'err'); }
  finally { btn.disabled = false; }
}
$('#nv-heap-on').onclick = (e) => nvProfile('install', e.currentTarget);
$('#nv-heap-off').onclick = (e) => nvProfile('remove', e.currentTarget);


// V2.2 on: the card memory (VRAM) and RAM choices; the facts of the chosen card come from the launcher.
let memAdvice = null;
let memAdviceTag = null;
let memAsked = false;
let memTag = null;
function memoryVersion() {
  const installed = state?.installed || [];
  return installed.includes(state?.config?.selected) ? state.config.selected : (installed[installed.length - 1] || '');
}
async function loadMemoryAdvice() {
  memAsked = true;
  const tag = memoryVersion();
  let result = null;
  try { result = await invoke('memory_advice'); } catch { /* keep controls visible with status */ }
  if (memoryVersion() !== tag) return;
  memAdvice = result;
  memAdviceTag = tag;
  renderMemory();
  renderVramTarget();
}
function isV22(tag) {
  const m = /^v?(\d+)\.(\d+)\.(\d+)/.exec(tag || '');
  if (!m) return false;
  const [maj, min] = [Number(m[1]), Number(m[2])];
  return maj > 2 || (maj === 2 && min >= 2);
}
// V2.2 on: the engine ignores the start picture (V2.3 takes it again), the VRAM reserve and the REZ_MENU_* picture
// settings (its own F1 menu decides), so they are hidden instead of looking like they work.
function hideDeadV22Settings() {
  const v22 = isV22(memoryVersion());
  const picture = $('#play-picture')?.closest('.field');
  if (picture) picture.hidden = v22 && !state?.picture_modes;
  const reserve = $('#texture-reserve-field');
  if (reserve) reserve.hidden = v22;
  const f1Picture = document.querySelector('select[data-key="REZ_MENU_FSR_QUALITY"]')?.closest('.panel');
  if (f1Picture) f1Picture.hidden = v22;
  // V2.2 sends the 1/1.5 render scale for quality, not native: the option says so.
  const q = document.querySelector('#play-quality option[value="quality"]');
  if (q) { q.dataset.i18n = v22 ? 'q.native22' : 'q.native'; q.textContent = t(q.dataset.i18n); }
}
function renderMemory() {
  hideDeadV22Settings();
  const panel = $('#mem-panel'); if (!panel) return;
  const tag = memoryVersion();
  panel.hidden = !isV22(tag);
  if (panel.hidden) return;
  if (memTag !== tag) { memTag = tag; memAdvice = null; memAsked = false; }
  if (!memAdvice) {
    $('#mem-card').textContent = memAsked ? 'Memory controls are loading or unavailable. Select an installed version to retry.' : 'Reading memory capabilities…';
    for (const id of ['#mem-vram', '#mem-kept', '#mem-stream', '#mem-inflate', '#mem-vram-auto']) $(id).disabled = true;
    if (!memAsked) loadMemoryAdvice();
    return;
  }
  // Only what this version's start hands on to the engine is shown.
  const r = memAdvice.reach || {};
  for (const [id, on] of [['#mem-vram', (r.card_target || (r.card_budget && memAdvice.vram_mb > 0))], ['#mem-kept', r.kept_mips], ['#mem-stream', r.stream_budget], ['#mem-inflate', r.inflate_cache]]) { $(id).closest('.field').hidden = false; $(id).disabled = !on; }
  $('#mem-vram-auto').closest('.switch').hidden = false;
  $('#mem-vram-auto').disabled = !((r.card_target || (r.card_budget && memAdvice.vram_mb > 0)));
  const c = state.config, auto = !c.vram_manual;
  const pct = auto ? memAdvice.auto_pct : Math.min(Math.max(c.texture_room, memAdvice.min_pct), memAdvice.max_pct);
  $('#mem-card').textContent = (memAdvice.vram_mb ? t('mem.card').replace('{mb}', memAdvice.vram_mb) : t('mem.cardunknown')).replace('{pct}', memAdvice.auto_pct);
  $('#mem-vram-auto').checked = auto;
  $('#mem-vram').disabled = auto || !((r.card_target || (r.card_budget && memAdvice.vram_mb > 0))); $('#mem-vram').value = pct; $('#mem-vram-v').textContent = `${pct} %`;
  $('#mem-vram-warn').hidden = pct <= memAdvice.safe_pct;
  $('#mem-kept').value = c.kept_mips_mb ?? 0; $('#mem-stream').value = c.stream_budget_mb ?? 0; $('#mem-inflate').value = c.inflate_cache_mb ?? 0;
}
const EXPERIMENT_KEYS = ["REZ_CPU_RESOURCE_SET", "REZ_CPU_REFRESH_CACHE", "REZ_CPU_OWNER_INDEX", "REZ_CPU_FLIGHT_FILTER", "REZ_FLIGHT_METADATA", "REZ_JOURNAL_PRUNE", "REZ_DESCRIPTOR_BLOCKS", "REZ_FINALS_PRUNE", "REZ_GEOMETRY_INDEX", "REZ_PLANNER_INDEX", "REZ_RELAY_SPARSE", "REZ_GEOMETRY_OVERLAP", "REZ_FLIGHT_SNAPSHOTS", "REZ_DEPENDENCY_REVERSE", "REZ_BRACKET_SUBSET", "REZ_PLANNER_EARLY_EXIT", "REZ_JOURNAL_CLEAN_SUMMARY", "REZ_JOURNAL_MARKER_BATCH", "REZ_USER_DATA_PLAN", "REZ_ROOT_BIND_OPS", "REZ_UPLOAD_INDEX", "REZ_GEOMETRY_IDLE", "REZ_RESOURCE_METADATA", "REZ_COMMAND_PACK", "REZ_PAGER_WORDS", "REZ_RT_LOG_CACHE", "REZ_BOOKKEEPING_MATH"];
const EXPERIMENT_GROUPS = [["All current", ["REZ_FLIGHT_METADATA", "REZ_JOURNAL_PRUNE", "REZ_DESCRIPTOR_BLOCKS", "REZ_FINALS_PRUNE", "REZ_GEOMETRY_INDEX", "REZ_PLANNER_INDEX", "REZ_RELAY_SPARSE", "REZ_GEOMETRY_OVERLAP", "REZ_FLIGHT_SNAPSHOTS", "REZ_DEPENDENCY_REVERSE", "REZ_BRACKET_SUBSET", "REZ_PLANNER_EARLY_EXIT", "REZ_JOURNAL_CLEAN_SUMMARY", "REZ_JOURNAL_MARKER_BATCH", "REZ_USER_DATA_PLAN", "REZ_ROOT_BIND_OPS", "REZ_UPLOAD_INDEX", "REZ_GEOMETRY_IDLE", "REZ_RESOURCE_METADATA", "REZ_COMMAND_PACK", "REZ_PAGER_WORDS", "REZ_RT_LOG_CACHE", "REZ_BOOKKEEPING_MATH"]], ["Flight metadata", ["REZ_FLIGHT_METADATA"]], ["Structural four", ["REZ_JOURNAL_PRUNE", "REZ_DESCRIPTOR_BLOCKS", "REZ_FINALS_PRUNE", "REZ_GEOMETRY_INDEX"]], ["Indexed four", ["REZ_PLANNER_INDEX", "REZ_RELAY_SPARSE", "REZ_GEOMETRY_OVERLAP", "REZ_FLIGHT_SNAPSHOTS"]], ["Dependency four", ["REZ_DEPENDENCY_REVERSE", "REZ_BRACKET_SUBSET", "REZ_PLANNER_EARLY_EXIT", "REZ_JOURNAL_CLEAN_SUMMARY"]], ["Binding four", ["REZ_JOURNAL_MARKER_BATCH", "REZ_USER_DATA_PLAN", "REZ_ROOT_BIND_OPS", "REZ_UPLOAD_INDEX"]], ["Remaining six", ["REZ_GEOMETRY_IDLE", "REZ_RESOURCE_METADATA", "REZ_COMMAND_PACK", "REZ_PAGER_WORDS", "REZ_RT_LOG_CACHE", "REZ_BOOKKEEPING_MATH"]], ["Legacy CPU bundle", ["REZ_CPU_RESOURCE_SET", "REZ_CPU_REFRESH_CACHE", "REZ_CPU_OWNER_INDEX", "REZ_CPU_FLIGHT_FILTER"]], ["All including legacy", ["REZ_CPU_RESOURCE_SET", "REZ_CPU_REFRESH_CACHE", "REZ_CPU_OWNER_INDEX", "REZ_CPU_FLIGHT_FILTER", "REZ_FLIGHT_METADATA", "REZ_JOURNAL_PRUNE", "REZ_DESCRIPTOR_BLOCKS", "REZ_FINALS_PRUNE", "REZ_GEOMETRY_INDEX", "REZ_PLANNER_INDEX", "REZ_RELAY_SPARSE", "REZ_GEOMETRY_OVERLAP", "REZ_FLIGHT_SNAPSHOTS", "REZ_DEPENDENCY_REVERSE", "REZ_BRACKET_SUBSET", "REZ_PLANNER_EARLY_EXIT", "REZ_JOURNAL_CLEAN_SUMMARY", "REZ_JOURNAL_MARKER_BATCH", "REZ_USER_DATA_PLAN", "REZ_ROOT_BIND_OPS", "REZ_UPLOAD_INDEX", "REZ_GEOMETRY_IDLE", "REZ_RESOURCE_METADATA", "REZ_COMMAND_PACK", "REZ_PAGER_WORDS", "REZ_RT_LOG_CACHE", "REZ_BOOKKEEPING_MATH"]]];

function renderExperiments() {
  const list = document.getElementById('experiment-switches');
  if (!list || !state) return;
  const selected = state.config.experimental || {};
  const enabled = EXPERIMENT_KEYS.filter(k => selected[k]).length;
  document.getElementById('experiment-summary').textContent = `${enabled} of ${EXPERIMENT_KEYS.length} switches enabled. ${enabled ? 'Experimental mode' : 'Baseline mode'}. Restart the game to apply changes.`;
  list.replaceChildren();
  const update = async next => {
    document.getElementById('view-experimental').querySelectorAll('button,input').forEach(el => el.disabled = true);
    await saveConfig({ experimental: next });
    renderExperiments();
  };
  for (const key of EXPERIMENT_KEYS) {
    const label = document.createElement('label'); label.className = 'switch experiment-option';
    const input = document.createElement('input'); input.type = 'checkbox'; input.checked = !!selected[key];
    input.onchange = () => update({ ...selected, [key]: input.checked });
    const track = document.createElement('span');
    const text = document.createElement('b');
    text.textContent = key.replace(/^REZ_(CPU_)?/, '').toLowerCase().replaceAll('_', ' ').replace(/^./, c => c.toUpperCase());
    text.title = key;
    label.append(input, track, text); list.append(label);
  }
  const presets = document.getElementById('experiment-presets'); presets.replaceChildren();
  for (const [name, keys] of [['Reset to baseline', []], ...EXPERIMENT_GROUPS]) {
    const button = document.createElement('button'); button.className = 'ghost'; button.textContent = name;
    button.onclick = () => update(Object.fromEntries(keys.map(k => [k, true])));
    presets.append(button);
  }
}
