# Emulators

How Lamplit finds emulators and the games they keep, and how it starts one game. This file is the project state of
the emulator work: the decisions with their reasons, what is done, what is in progress and what is left. Each part
updates it when it lands.

The request: [discussion #27](https://github.com/YordiLorenzo/lamplit/discussions/27) (2026-11-24). The maintainer
decided to build it on 2026-11-28.

## Decisions

1. **Emulators are sources, like stores.** Lamplit finds each known emulator that is installed, reads the game
   folders or game lists the emulator already keeps, and lists each game. The player sets nothing up. Reason: a player
   who uses an emulator has told it where the games are already. Asking again is the setup step Playnite and LaunchBox
   make the player do.
2. **The code is in `src-tauri/src/stores/emulators/`, one file per emulator.** `mod.rs` holds the model and the
   profile table, `installs.rs` finds installs, `names.rs` cleans names, `discs.rs` groups discs, `args.rs` builds
   command lines, `custom.rs` keeps the emulators added by hand. Reason: one emulator's file format and command line
   changes without the others, as with the stores.
3. **Each fact about an emulator comes from its official docs or source code, cited in a comment.** That is where its
   config is (portable and installed), which keys hold its game folders or game list, and the command line that starts
   one game full screen and exits when the game's window closes. An emulator whose start can't be verified is left out.
   Reason: a wrong guess starts the emulator's menu instead of the game, which is the bug the request is about.
4. **A game's id is `emu:<emulator>:<rom key>`**, the key being the path in `folder_key` spelling. Reason: favourites,
   hidden games, play time and chosen art are kept by id in games.json, and the path is what stays when the emulator's
   list is rebuilt.
5. **An emulated game's `dir` is its file (or the game's folder for a folder game).** Reason: the library keys games by
   `dir`, the loose scan treats a game's `dir` as claimed, and Add a game refuses an exe inside a claimed folder. A
   ROM folder as `dir` would merge every game in it into one, and would keep the player from adding a PC game next to
   their ROMs.
6. **The name** is the emulator's own title where it keeps one (RetroArch's label, RPCS3's and Vita3K's PARAM.SFO
   title), else the file name. Region and dump tags at the end ("(USA)", "[!]", "(Rev 1)") are removed from both, and
   ", The" at the end of a title moves to its front. Reason: the cover row is read from the couch; the tags say nothing
   the player needs there.
7. **A game on several discs shows once.** A .m3u in the folder is the game, and the files it lists go. Without one,
   files that differ only in "(Disc N)" are one game that starts from disc 1. A .cue or .gdi hides the files it
   names. Reason: the player picks a game, not a disc.
8. **Starting** is the emulator's exe with its arguments, in the emulator's folder. Each profile passes the emulator's
   own full-screen argument, so the game's window covers the screen and the handover takes it, and its "exit when the
   game closes" argument (batch mode), so Close game and the game's own quit bring Lamplit back.
9. **The watch counts the exe Lamplit started and the processes that came from it**, as for any game outside a store,
   never the emulator's folder. Reason: the other games of that emulator run from the same folder, and a second
   emulator window (the emulator's own menu, opened by the player) is not this game.
10. **Art:** RetroArch's own downloaded thumbnails first (`thumbnails\<playlist>\Named_Boxarts`, `Named_Titles`,
    `Named_Snaps`), then libretro's thumbnail server (`https://thumbnails.libretro.com/<System>/Named_Boxarts/<name>.png`,
    with libretro's rule that `&*/:` + "`" + `"<>?\|` become `_`) while Find art online is on. A file the server
    doesn't have is asked of libretro's own copy of the same files on GitHub
    (`https://raw.githubusercontent.com/libretro-thumbnails/<System with _>/master/...`): on 2026-11-28 the server
    answered 404 for every file, also for titles its repositories hold. An emulated game's name is never sent to
    Steam's store search: retro titles match the wrong Steam app. Change art still offers Steam's search. Downloads go
    to `art\libretro\<System>\<kind>\<name>.png` in the data folder, laid out as on the server; a file neither host
    has is noted in `art-libretro.json` and asked about again after 7 days.
11. **Settings > Emulators** lists the emulators found, each with its number of games and an on/off switch, and the
    emulators added by hand, with Remove. Every screen works with the d-pad, Cross and Circle alone.
12. **Add an emulator** (Settings > Add a game > Add an emulator): the player picks the emulator's exe with the drive
    browser Add a game uses, then a folder of games, then which file types to list (a checklist of the extensions in
    that folder). Lamplit starts `"<exe>" "<rom>"`, or the arguments line the player typed with `{rom}` in it. An exe
    of a known emulator uses that emulator's profile. Reason: the request asks for "a user-defined emulator".
13. **emulators.json** in the data folder keeps the switches and the emulators added by hand, through `data.rs`.
14. **Lamplit never downloads emulators, BIOS files, cores or games, and never says where to get them.**
15. **The emulator itself is not a game tile.** A known emulator's install folder counts as claimed in the scan for
    games outside any store, as a store app's folder does. Reason: Windows' game list names an emulator's exe once it
    has run full screen, and its tile would only open the emulator's menu. A tile the player added by hand stays.

## How an emulator is found

`installs.rs` looks in these places, in this order, for each profile's exe names, and keeps one install per real exe
(a Scoop shim or a WinGet link counts as the exe it starts):

- Windows' installed-programs list (the Uninstall keys): `InstallLocation`, else `DisplayIcon` (its `,<index>` is
  optional, as Inno Setup writes it).
- App Paths (`HKLM` and `HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\<exe>`), with `%...%` values
  expanded.
- Windows' game list (Game Bar's `GameConfigStore`), which names an emulator's exe once it has run full screen.
- Start menu shortcuts (`%APPDATA%` and `%ProgramData%\Microsoft\Windows\Start Menu\Programs`), read from the .lnk's
  LinkInfo local path ([MS-SHLLINK]), Unicode when it has one (`shortcut.rs`).
- Scoop: `%SCOOP%`, else `root_path` in Scoop's config, else `%USERPROFILE%\scoop`; and `%SCOOP_GLOBAL%`, else
  `global_path`, else `%ProgramData%\scoop`; `apps\<app>\current\`.
- WinGet's portable packages in `%LOCALAPPDATA%\Microsoft\WinGet\Packages\<id>_<source>\`, `%ProgramFiles%\WinGet\Packages`
  and the x86 one, and the exes its `Links` folders point to.
- Common folders: `Program Files`, `Program Files (x86)`, `%LOCALAPPDATA%\Programs`, and on each fixed drive
  `Emulators`, `Games` and `Games\Emulators`, one folder down.
- The emulators the player added by hand.

A found exe is portable when the emulator's portable sign is next to it (each profile names it). Its config is then
read from beside the exe, else from the emulator's place in the user's profile.

## The emulators

Each row is filled in from the cited source when that emulator's part lands. "Start" is the command line Lamplit runs.

| Emulator | Platforms | Config, installed / portable | Game list | Start | Status |
| --- | --- | --- | --- | --- | --- |
| RetroArch | many | `%APPDATA%\retroarch.cfg` / `retroarch.cfg` beside the exe ([configuration.c](https://github.com/libretro/RetroArch/blob/master/configuration.c), `open_default_config_file`) | `playlist_directory` (default `:\playlists`), its `*.lpl` but `content_*.lpl`; the item's `core_path`, else the playlist's `default_core_path` ([playlist.c](https://github.com/libretro/RetroArch/blob/master/playlist.c)) | `retroarch.exe -f -L "<core>" "<rom>"` ([retroarch.c](https://github.com/libretro/RetroArch/blob/master/retroarch.c)) | done |
| Dolphin | GameCube, Wii | `<user>\Config\Dolphin.ini`: the user folder is `UserConfigPath` in `HKCU\Software\Dolphin Emulator`, else `Documents\Dolphin Emulator` if it exists, else `%APPDATA%\Dolphin Emulator` / `User\Config\Dolphin.ini` beside the exe (`portable.txt`) | `[General]` `ISOPath<n>` (`ISOPaths` of them), `RecursiveISOPaths`; gcm tgc bin iso ciso gcz wbfs wia rvz nfs wad dol elf json; GameCube or Wii from the file's header | `Dolphin.exe -b -C Dolphin.Display.Fullscreen=True -C Dolphin.Interface.ConfirmStop=False -e "<rom>"` | done |
| PCSX2 | PlayStation 2 | `Documents\PCSX2\inis\PCSX2.ini` / `inis\PCSX2.ini` beside the exe (`portable.ini` or `portable.txt`) | `[GameList]` `Paths`, `RecursivePaths`, without `ExcludedPaths`; iso bin img mdf gz cso zso chd elf | `pcsx2-qt.exe -batch -nogui -fullscreen -- "<rom>"` | done; Close game shows its confirm dialog when `UI.ConfirmShutdown` is on (the default) |
| DuckStation | PlayStation | `Documents\DuckStation\settings.ini` if that folder exists, else `%LOCALAPPDATA%\DuckStation\settings.ini` / `settings.ini` beside the exe (`portable.txt`) | `[GameList]` `Paths`, `RecursivePaths`, without `ExcludedPaths`; cue iso chd ecm mds pbp ccd m3u, and PS-EXE files with a valid header | `duckstation-qt-x64-ReleaseLTCG.exe -batch -nogui -fullscreen -- "<rom>"` | done; Close game shows its confirm dialog when `Main.ConfirmPowerOff` is on (the default) |
| PPSSPP | PSP | `<memstick>\PSP\SYSTEM\ppsspp.ini`: the memory stick is the first line of `installed.txt` beside the exe, else `Documents\PPSSPP` / `memstick\` beside the exe (no `installed.txt`) | `[Recent]` `FileName<n>`, `[General]` `CurrentDirectory`, `[PinnedPaths]`, and `PSP\GAME`; iso cso chd pbp elf prx, and folders holding EBOOT.PBP | `PPSSPPWindows64.exe --fullscreen --pause-menu-exit "<rom>"` | done; in 1.20.4 a game that quits goes back to PPSSPP's menu |
| Cemu | Wii U | `%APPDATA%\Cemu\settings.xml` / `portable\settings.xml` beside the exe (before 2.0-89: `settings.xml` beside it) | `content` > `GamePaths` > `Entry` and the folders in them: .wud .wux .iso .wua .wuhb, `title.tmd`, title folders; installed titles in `mlc01\usr\title`; names from `title_list_cache.xml`, else `meta\meta.xml`; updates and DLC left out | `Cemu.exe -f -g "<game>"` | done |
| Ryujinx, Ryubing | Switch | `%APPDATA%\Ryujinx\Config.json` / `Config.json` beside the exe, else in `portable\` | `game_dirs` and the folders in them, the types `shown_file_types` leaves on (nsp pfs0 xci nca nro nso) | `Ryujinx.exe --fullscreen "<game>"` | done; no flag quits it when the game ends, and closing it asks to confirm by default |
| RPCS3 | PlayStation 3 | `%RPCS3_CONFIG_DIR%`, else beside the exe (no %APPDATA% place) | `config\games.yml` (older: `games.yml`) and `<dev_hdd0>\game\*` (`config\vfs.yml`); titles from PARAM.SFO, only the categories HG and DG | `rpcs3.exe --no-gui --fullscreen "<game>"` | done |
| Xenia Canary | Xbox 360 | `Documents\Xenia\` / beside the exe (`portable.txt`) | no game folder: `recent.toml` (the last 10 played); the rest through Add an emulator | `xenia_canary.exe --fullscreen "<game>"` | done |
| xemu | Xbox | `%APPDATA%\xemu\xemu\xemu.toml` / `xemu.toml` beside the exe | `general.games_dir` (.iso .xiso, and the folders in it) and `sys.files.dvd_path` | `xemu.exe -full-screen -dvd_path "<game>"` | done |
| mGBA | Game Boy, Game Boy Color, Game Boy Advance | `%APPDATA%\mGBA\library.sqlite3` / `library.sqlite3` beside `mGBA.exe` with `portable.ini` (or its `[portable] path`) | `library.sqlite3`: `roots`, `paths`, `roms` (platform from mGBA's own record, else the file type) | `mGBA.exe -f "<rom>"` | done; quits only when its window closes |
| melonDS | Nintendo DS | none read: it keeps the last folder and ten recent files only | none: Add an emulator | `melonDS.exe -f "<rom>"` | done; quits only when its window closes |
| Flycast | Dreamcast | `emu.cfg` beside `flycast.exe` (Windows keeps it there in both layouts) | `[config] Dreamcast.ContentPath` and the folders in it: .cdi .cue .chd .gdi | `flycast.exe -config window:fullscreen=yes "<rom>"` | done |
| Azahar, Lime3DS | Nintendo 3DS | `%APPDATA%\Azahar\config\qt-config.ini` (`Lime3DS`) / `user\config\qt-config.ini` beside the exe | `[UI] Paths\gamedirs\<n>\path`, `deep_scan`; the two built-in entries for titles inside the emulator are left out | `azahar.exe -f "<rom>"`, `lime3ds.exe` the same (2119 and newer: 2118 took `-g` before the game) | done; quits only when its window closes |
| Vita3K | PS Vita | `config.yml` beside the exe, apps in `%APPDATA%\Vita3K\Vita3K` or its `pref-path` / `portable\config.yml`, apps in `portable\fs` | `ux0\app\<title id>`, TITLE from `sce_sys\param.sfo` | `Vita3K.exe --frontend=sdl -F -r <title id>` | done |
| shadPS4 | PlayStation 4 | `%APPDATA%\shadPS4\config.json` / `user\config.json` beside the exe (0.15.1 and newer) | `General.install_dirs` (on): folders with `sce_sys\param.sfo` and `eboot.bin`, not `-UPDATE` or `-patch` | `shadPS4.exe -f true -g "<game folder>"`; its launcher `shadPS4QtLauncher.exe -d -g "<game folder>" -- -f true` | done |

## State

Done:

- This file.
- The model (`stores/emulators/mod.rs`): `Profile`, `Install`, `Rom`, the game ids, `files_in`, and the wiring into
  discovery (read side by side with the stores), the launch (`ExeArgs`, the game's file checked first), the watch
  (the started exe and what came from it) and art (no Steam search for emulated games).
- Names (`names.rs`), discs (`discs.rs`), arguments (`args.rs`), emulators added by hand and the switches
  (`custom.rs`, `emulators.json`), the five commands for Settings > Emulators.
- RetroArch (`retroarch.rs`). A game whose playlist names no installed core is left out, with a log line.
- `installs.rs` and `shortcut.rs`: every place above, each cited, each testable without the registry.
- Cemu, Ryujinx and Ryubing, RPCS3, Xenia Canary, xemu: their sources are in each file's top comment.
- Dolphin, PCSX2, DuckStation, PPSSPP, with `ini.rs` (the INI reader and the `[GameList]` scan PCSX2 and DuckStation
  share). Documents is Windows' known folder, which OneDrive may have moved.
- The page: Settings > Emulators (found ones with their counts and switches, ones added by hand with a held Remove),
  Add an emulator (exe, folder, a checklist of file types, an arguments line typed with a `{rom}` key), the
  platform on the home screen's pill and in the menu line, an Emulators choice in Find. A box wider than 0.8:1 shows
  whole on its cover, over a fill made from its own top and bottom colours: a gradient rather than a blur, since the
  page's content security policy lets no canvas read an image, and a CSS blur would cost every frame the row moves.
- Fixes from the second review: paths on a server are dropped where configs are read; libretro's pass runs on its own
  thread and stops asking a host that answers 429.
- Fixes from the later reviews and the proof on TOASTER: a game in a folder that also holds an emulator or a ROM
  stays on the row, and an emulator unpacked a folder deeper doesn't; folder walks stop at 10,000 folders; Add an
  emulator refuses a whole drive and doesn't offer one; the Arguments row says when a known emulator's own command
  line starts the games; xemu lists only Xbox discs from its games folder (it sets that folder itself); names keep
  one-word titles such as EarthBound; a long platform takes a line of its own in the game's menu; after Close game in
  the dock, Lamplit comes forward instead of the desktop.
- Left as they are (minor): Flycast lists arcade GD-ROM images as Dreamcast games, and Ryujinx's folder scan lists
  every .nca file, where Ryujinx shows only program ones.
- mGBA (its library through `stores/sqlite.rs`), melonDS (no game list: Add an emulator), Flycast, Azahar and Lime3DS,
  Vita3K, shadPS4. No emulator was left out.
- Docs: architecture.md (folders, Emulators, data files, commands), CHANGELOG, ROADMAP.
- Art (`library/retro_art.rs`): RetroArch's thumbnails, then libretro's server, then libretro's GitHub copies, and both
  hosts in security-and-privacy.md. The page crops a cover to 2:3, so a landscape box (SNES, N64) loses its sides: the
  page lane fits an emulated game's box inside the cover.
- Fixes from the first review: an emulator open before Play isn't the game; disc tags without a lower-case panic; the
  player's arguments win for a known emulator added by hand; RetroArch's folders and cores on a server aren't read.
- **Behind Lamplit** (reproduced with 0.5.1 on TOASTER with PPSSPP in a window, 2026-11-28): the handover gave a
  game's window the screen at once only when it covered the screen. A smaller window waited 12 s (`SETTLE`) behind the
  starting screen, which took the keyboard back from it at 5 s and after each Alt+Tab. Now, for a game added by hand
  or an emulator's, any window of the game's that answers for half a second gets the screen (`Handover::windowed`),
  and one that doesn't answer in time still gets it after 12 s; a store's game and a PC game found outside any store
  keep the wait for their splash.

- Proof on TOASTER (2026-11-29): portable RetroArch in its own folder with the 240p Test Suite for NES and Game Boy,
  and mGBA added by hand. Both start full screen, come in front of Lamplit in about 1.2 s, and close from the dock
  with Lamplit back in front. The screenshots and the video are on the branch `pr-shots-emulators`. The 240p Test
  Suite has no libretro art, so its covers come from RetroArch's thumbnails folder, made from the games' own screens.

Left:

- Reductions the reduction pass found that were not made, as each needs a new page or TOASTER test for a few lines:
  one parser for the file names in CUE and GDI sheets (`discs.rs`); DuckStation's `data_root` without its `Option`
  and its `LOADABLE` list as `EXTENSIONS` plus bin and img; on the page, Add an emulator without `folderAt`, one
  place for the panel cleanup in `backFromAdd`, and one shared sound and render for Back.
