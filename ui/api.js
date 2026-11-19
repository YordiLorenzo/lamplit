// @ts-check
// The page's side of the contract with Lamplit's Rust core: every command it calls (src-tauri/src/commands.rs) and
// every event it listens to (events.rs), with the shapes of their payloads. Nothing else in ui/ names a command or
// an event.

const tauri = /** @type {any} */ (window).__TAURI__;

/**
 * A screenshot already on the PC, with its file modification time as an ISO timestamp.
 * @typedef {{ path: string, taken: string, source: 'steam' | 'gamebar' | 'nvidia' }} Capture
 */

/**
 * @typedef {'steam' | 'epic' | 'ea' | 'ubisoft' | 'rockstar' | 'battlenet' | 'gog' | 'amazon' | 'itch' | 'xbox'} StoreKey
 */

/**
 * Local paths of a game's art files.
 * @typedef {object} Art
 * @property {string | null} portrait
 * @property {string | null} hero
 * @property {string | null} logo
 */

/**
 * The art the player chose for a game: a Steam app's, or none (the cover shows the name).
 * @typedef {{ steam: number } | 'none'} ArtChoice
 */

/** A kind of art the player can give a game from a file. @typedef {'portrait' | 'hero' | 'logo' | 'trailer'} ArtKind */

/**
 * The player's own files for a game, copied into Lamplit's data folder: local paths. Each shows in place of the art
 * of its kind, so `art` has the pictures already; the trailer plays in place of Steam's.
 * @typedef {object} OwnArt
 * @property {string | null} portrait
 * @property {string | null} hero
 * @property {string | null} logo
 * @property {string | null} trailer
 */

/**
 * Windows HDR while a game runs, from its menu: left as it is, on, or off, and back to how it was when it closes.
 * @typedef {'as_it_was' | 'on' | 'off'} Hdr
 */

/**
 * @typedef {object} Game
 * @property {string} id
 * @property {string} name
 * @property {StoreKey | null} store  null for a game outside any store
 * @property {string} dir  the install folder
 * @property {string | null} note  "Installing" or "Update pending", from the store
 * @property {number} last_played  Unix seconds, 0 for never
 * @property {number} play_minutes  Steam's count for a Steam game when it is more, else Lamplit's
 * @property {boolean} favourite  comes first in the row
 * @property {boolean} hidden  left out of the row; Settings lists it
 * @property {Art} art
 * @property {ArtChoice | null} art_choice  null: Lamplit's own match
 * @property {OwnArt} own_art
 * @property {boolean} manual  added by hand, so it can be removed again
 * @property {StoreKey[]} requires  store apps that must run and be signed in for the game
 * @property {Emulator | null} emulator  the emulator that starts it; its `dir` is then the game's file
 * @property {Hdr} hdr  Windows HDR while it runs
 */

/**
 * The emulator that starts a game, and the game's platform when Lamplit knows it.
 * @typedef {object} Emulator
 * @property {string} key  e.g. "retroarch", or "user-1a2b3c4d" for one added by hand
 * @property {string} name  e.g. "PCSX2"
 * @property {string | null} platform  e.g. "PlayStation 2"
 */

/**
 * An emulator Lamplit found on the PC, for Settings > Emulators.
 * @typedef {object} FoundEmulator
 * @property {string} key
 * @property {string} name
 * @property {string} exe
 * @property {number} games  the games it keeps, also while it is off
 * @property {boolean} on  its games are in the library
 */

/**
 * An emulator the player added by hand (Add an emulator).
 * @typedef {object} AddedEmulator
 * @property {string} id
 * @property {string} name
 * @property {string} exe
 * @property {string} folder  its folder of games, read with the folders inside it
 * @property {string[]} extensions  the file types it lists, lower case without the dot
 * @property {string} args  with {rom} for the game; empty for the game's file alone
 * @property {number} games
 */

/** What Settings > Emulators shows. @typedef {{ found: FoundEmulator[], added: AddedEmulator[] }} EmulatorsState */

/** A type of file in a folder of games, and how many files of it there are. @typedef {{ extension: string, files: number }} Extension */

/**
 * A match on Steam's store for Change art, with its cover when Steam has one.
 * @typedef {object} ArtCandidate
 * @property {number} appid
 * @property {string} name
 * @property {string | null} portrait
 */

/**
 * Steam's About data. Images are asset URLs of files in Lamplit's art folder; trailer.url is an H.264 DASH manifest.
 * @typedef {object} GameDetails
 * @property {number} appid
 * @property {string} description
 * @property {string[]} developers
 * @property {string[]} publishers
 * @property {string} released
 * @property {string[]} genres
 * @property {{ thumb: string, full: string }[]} screenshots
 * @property {{ url: string, poster: string } | null} trailer
 */

/**
 * An installed program that isn't in the library, for Add a game.
 * @typedef {object} Program
 * @property {string} name
 * @property {string} exe
 * @property {string} folder
 */

/**
 * A folder of the PC, for Add a game or Change art. With no path, it lists the drives.
 * @typedef {object} Folder
 * @property {string | null} path
 * @property {string | null} parent  null at a drive's root: back goes to the drives
 * @property {FolderEntry[]} entries  folders first, then exes and scripts, or the pictures or videos asked for
 */

/**
 * @typedef {object} FolderEntry
 * @property {string} name
 * @property {string} path
 * @property {'drive' | 'folder' | 'exe' | 'script' | 'picture' | 'video'} kind  a script is a .bat or .cmd file
 * @property {string | null} title  for an exe or a script, the name its game would get
 * @property {string} [emulator]  for the exe of an emulator Lamplit knows, its name
 */

/**
 * A store app, installed or not.
 * @typedef {object} StoreStatus
 * @property {StoreKey} store
 * @property {string} name  e.g. "EA app"
 * @property {boolean} installed
 * @property {boolean} running
 * @property {'signed-in' | 'remembered' | 'signed-out' | 'unknown'} account
 */

/**
 * @typedef {object} Overlays
 * @property {boolean} nvidia_overlay  the NVIDIA overlay is installed
 * @property {boolean | null} nvidia_stats  null when the overlay isn't installed or its log doesn't say
 */

/**
 * @typedef {object} Quiet
 * @property {'on' | 'off' | 'partly'} state
 * @property {boolean} active  the player has quiet mode on, so switching it off restores what it replaced
 * @property {string[]} notes  what couldn't be changed right now, for the player
 */

/**
 * @typedef {object} Startup
 * @property {boolean} enabled
 */

/**
 * @typedef {object} RestoreStep
 * @property {string} name
 * @property {boolean} restored
 * @property {string} message
 */

/**
 * @typedef {object} Device
 * @property {string} id
 * @property {string} windows_name
 * @property {string} name  the short name Lamplit shows
 * @property {'tv' | 'headset' | 'controller' | 'other'} kind
 * @property {boolean} default
 */

/**
 * @typedef {object} Sound
 * @property {Device[]} outputs
 * @property {Device[]} inputs
 * @property {number | null} volume  of the default output, 0 to 100
 * @property {boolean | null} muted
 * @property {boolean | null} mic_muted
 */

/** @typedef {'battery' | 'charging' | 'full' | 'not-charging'} Charge */

/**
 * @typedef {object} Headset
 * @property {boolean} receiver  the receiver is plugged in
 * @property {boolean | null} on  null until Lamplit knows
 * @property {number | null} battery
 * @property {Charge | null} charge
 * @property {number | null} sidetone  0 to 100, null when the headset doesn't offer it
 * @property {number | null} auto_off  minutes, 0 for never, null when it can't be changed here
 */

/**
 * What kind of controller: a DualSense (read over HID, with its headphone jack and touchpad), another PlayStation
 * controller, an Xbox controller or one that works like one, or any other.
 * @typedef {'dualsense' | 'playstation' | 'xbox' | 'other'} PadKind
 */

/** @typedef {'empty' | 'low' | 'medium' | 'full'} BatteryLevel */

/**
 * A controller's battery: the percent and charge state, or only a rough level (Xbox-style controllers).
 * @typedef {object} PadBattery
 * @property {number | null} percent
 * @property {BatteryLevel | null} level
 * @property {Charge | null} charge
 */

/**
 * @typedef {object} Controller
 * @property {string} id
 * @property {PadKind} kind
 * @property {string} name  e.g. "DualSense", "Xbox controller", or the name Windows gives it
 * @property {'usb' | 'bluetooth' | 'wireless'} connection  wireless: Bluetooth or Microsoft's adapter
 * @property {PadBattery | null} battery  null while the controller reports none over this link
 * @property {boolean | null} headphones  a DualSense's jack, once a full report came; null for other controllers
 * @property {boolean} edge_buttons  a DualSense Edge, whose back and Fn buttons can be given a Lamplit button
 */

/**
 * @typedef {object} Accessories
 * @property {Headset} headset
 * @property {Controller[]} controllers
 */

/** @typedef {'off' | 'quiet' | 'normal'} InterfaceSounds */
/** @typedef {'off' | 'muted' | 'with_sound'} Trailers */
/** @typedef {'game_menu' | 'return_home'} FirstHint */
/** A DualSense Edge's back and Fn buttons. @typedef {'left_back' | 'right_back' | 'left_fn' | 'right_fn'} EdgeButton */
/** What one of them acts as in Lamplit. @typedef {'nothing' | 'cross' | 'circle' | 'triangle' | 'square' | 'l1' | 'r1' | 'options'} EdgeTarget */
/** @typedef {{ starts: number, done: boolean }} HintProgress */

/**
 * The player's choices on the Settings screen.
 * @typedef {object} Prefs
 * @property {boolean} sound_follows  sound follows the headset and controller headphones
 * @property {InterfaceSounds} interface_sounds
 * @property {Trailers} trailers
 * @property {Record<FirstHint, HintProgress>} hints
 * @property {boolean} touchpad_mouse
 * @property {Record<EdgeButton, EdgeTarget>} edge_buttons  the same for every DualSense Edge
 * @property {boolean} steam_devtools  Lamplit opens Steam's DevTools port (the PS button guard and Steam's pop-ups)
 * @property {boolean} steam_guide  Lamplit keeps Steam's Guide Button Focuses Steam setting off
 * @property {boolean} online_art  art comes from Steam's store too
 * @property {number} screensaver_minutes  minutes without input before the screensaver, 0 for never
 * @property {boolean} dock  holding PS over a game opens the dock rather than the home screen
 * @property {boolean} check_updates  checks GitHub automatically at most once a day after start
 * @property {number} update_checked_at  Unix seconds of the last check attempt
 * @property {string} last_version_seen  empty on a fresh install
 */

/**
 * @typedef {object} Update
 * @property {'idle' | 'checking' | 'current' | 'available' | 'downloading' | 'ready' | 'installing' | 'error'} phase
 * @property {string | null} version
 * @property {string | null} error
 */
/** @typedef {{ version: string, highlights: string[] }} News */

/**
 * What became of a launched game. `up`: its window is up, and gets the screen once the starting screen has faded to
 * black; `running` follows once it has it. `starting`: it closed within 20 s of starting (a launcher handing over to
 * the game, or a crash at start), and Lamplit waits for it to come back.
 * @typedef {{ state: 'up' | 'running' | 'starting' | 'ended', id: string } | { state: 'failed', id: string, message: string }} Play
 */

/**
 * One line of the starting screen. A newer step with the same key replaces the line.
 * @typedef {object} LaunchStep
 * @property {string} id  the game being launched
 * @property {string} key
 * @property {'busy' | 'ok' | 'warn' | 'block' | 'error'} state  block: the player has to act
 * @property {string} label
 * @property {StoreKey | null} store  the store app the line is about
 */

/**
 * The game the dock is over.
 * @typedef {object} DockGame
 * @property {string} id
 * @property {string} name
 * @property {Art} art  its cover, background and logo
 * @property {number} started  when this session started, Unix seconds; 0 when Lamplit doesn't know
 * @property {number} session  this launch of the game, which a close names
 * @property {boolean} responding  its window answers Windows
 * @property {boolean} closable  Lamplit knows which processes are the game's, so the dock can close it
 * @property {boolean} force_close  the dock offers to end it: not responding, no window, or asked to close a while ago
 */

/** @typedef {'headset' | 'controller'} DockIcon */

/** Cross let go after a press: the dock's Close game, and the home screen's actions that can't be taken back, ask for Cross to be held. @typedef {'ok-up'} DockRelease */

/**
 * What the dock shows: open over the game, folded away, or news for a moment in the folded pill.
 * @typedef {{ mode: 'open' } | { mode: 'closed' } | { mode: 'status', icon: DockIcon, text: string, warn: boolean }} DockShow
 */

/** @typedef {'left' | 'right' | 'up' | 'down' | 'l1' | 'r1' | 'ok' | 'back' | 'menu' | 'triangle' | 'square'} Action */

/**
 * How a failed command reaches the page.
 * @typedef {object} CommandError
 * @property {string} kind  "player" for a message written for the player, "internal" for one written for the log, else
 *   the part that failed
 * @property {string} message  what the player reads
 */

/**
 * Lines for lamplit.log, through tauri-plugin-log.
 * @type {{ info(message: string): Promise<void>, warn(message: string): Promise<void>, error(message: string): Promise<void> }}
 */
export const log = tauri.log;

/**
 * Lamplit's commands fail with a CommandError. Tauri's own failures (an unknown command, arguments that don't fit)
 * arrive as a plain string and get the same shape. Every failure is logged, since the page shows at most a toast.
 * @param {string} cmd
 * @param {Record<string, unknown>} [args]
 * @returns {Promise<any>}
 */
async function call(cmd, args) {
  try {
    return await tauri.core.invoke(cmd, args);
  } catch (e) {
    const error = typeof e === 'string' ? { kind: 'tauri', message: e } : e;
    log.warn(`${cmd} failed: ${error.message}`);
    throw error;
  }
}

/** The URL the page loads a local file from, through Tauri's asset protocol. @param {string} path */
export const assetUrl = (path) => /** @type {string} */ (tauri.core.convertFileSrc(path));

// ---------- commands ----------

/** @returns {Promise<Game[] | null>} null until the first scan has finished */
export const libraryGames = () => call('library_games');
/** @returns {Promise<void>} */
export const libraryRescan = () => call('library_rescan');
/** @param {string} id @param {boolean} on @returns {Promise<Game[]>} every game, with the change */
export const librarySetFavourite = (id, on) => call('library_set_favourite', { id, on });
/** @param {string} id @param {boolean} on @returns {Promise<Game[]>} every game, with the change */
export const librarySetHidden = (id, on) => call('library_set_hidden', { id, on });
/** @param {string} id @param {Hdr} choice @returns {Promise<Game[]>} every game, with the change */
export const librarySetHdr = (id, choice) => call('library_set_hdr', { id, choice });
/** Whether the screen Lamplit is on can show HDR. @returns {Promise<boolean>} */
export const displayHdrSupported = () => call('display_hdr_supported');
/** What Steam's store has for `query`. @param {string} query @returns {Promise<ArtCandidate[]>} */
export const libraryArtSearch = (query) => call('library_art_search', { query });
/** @param {string} id @returns {Promise<Capture[]>} newest first, with asset URLs ready to display */
export const libraryCaptures = (id) => call('library_captures', { id });
/** @param {string} id @returns {Promise<GameDetails | null>} */
export const libraryDetails = (id) => call('library_details', { id });
/**
 * The art the player chose, null for Lamplit's own match.
 * @param {string} id @param {ArtChoice | null} choice @returns {Promise<Game[]>} every game, with the change
 */
export const librarySetArt = (id, choice) => call('library_set_art', { id, choice });
/**
 * Gives a game a kind of art from a file, which Lamplit copies; null takes the player's file of that kind away.
 * @param {string} id @param {ArtKind} kind @param {string | null} file @returns {Promise<Game[]>} every game, with the change
 */
export const librarySetOwnArt = (id, kind, file) => call('library_set_own_art', { id, kind, file });
/** @returns {Promise<Program[]>} the installed programs that aren't in the library, A to Z */
export const libraryPrograms = () => call('library_programs');
/**
 * A folder's exes and scripts, or with `art` the files that can be that kind of art.
 * @param {string | null} path  null for the drives @param {ArtKind | null} art @returns {Promise<Folder>}
 */
export const libraryBrowse = (path, art) => call('library_browse', { path, art });
/** @param {string} exe @param {string} name @returns {Promise<{ id: string, games: Game[] }>} its id, and every game */
export const libraryAddGame = (exe, name) => call('library_add_game', { exe, name });
/** A game added by hand leaves the library. @param {string} id @returns {Promise<Game[]>} every game */
export const libraryRemoveGame = (id) => call('library_remove_game', { id });
// The three emulator commands that change something answer with Settings > Emulators at once; a rescan follows, and
// its games event brings the games and their counts.
/** @returns {Promise<EmulatorsState>} */
export const emulatorsState = () => call('emulators_state');
/** Lists a found emulator's games, or leaves them out. @param {string} key @param {boolean} on @returns {Promise<EmulatorsState>} */
export const emulatorsSet = (key, on) => call('emulators_set', { key, on });
/** The types of file in a folder of games and below it. @param {string} folder @returns {Promise<Extension[]>} most files first */
export const emulatorsExtensions = (folder) => call('emulators_extensions', { folder });
/**
 * Adds an emulator by hand.
 * @param {string} exe @param {string} folder @param {string[]} extensions  without the dot
 * @param {string} args  with {rom} for the game, or empty @returns {Promise<EmulatorsState>}
 */
export const emulatorsAdd = (exe, folder, extensions, args) => call('emulators_add', { exe, folder, extensions, args });
/** An emulator added by hand leaves Lamplit, with its games. @param {string} id @returns {Promise<EmulatorsState>} */
export const emulatorsRemove = (id) => call('emulators_remove', { id });
/** Starts the launch checks, which report through onLaunchStep and onPlay. @param {string} id @returns {Promise<void>} */
export const launchStart = (id) => call('launch_start', { id });
/** @returns {Promise<void>} */
export const launchAnyway = () => call('launch_anyway');
/** @returns {Promise<void>} */
export const launchCancel = () => call('launch_cancel');
/**
 * Shows the player what the launch may be waiting for: the window a "window" step points at, else the store app's
 * window. Lamplit stops holding the screen meanwhile.
 * @param {StoreKey | null} store @returns {Promise<void>}
 */
export const launchShow = (store) => call('launch_show', { store });
/** Brings the running game back to the front. @returns {Promise<void>} */
export const launchResume = () => call('launch_resume');
/** @returns {Promise<string | null>} the id of the game Lamplit waits on to close */
export const launchRunning = () => call('launch_running');
/** The game the dock is over. @returns {Promise<DockGame | null>} */
export const dockState = () => call('dock_state');
/**
 * Where the dock's island rests in its window, in pixels, and the radius of its corners.
 * @typedef {{ x: number, y: number, width: number, height: number, radius: number }} DockIsland
 */
/** Real glass under the island where it rests, or with null none. @param {DockIsland | null} island @returns {Promise<boolean>} true when it shows */
export const dockGlass = (island) => call('dock_glass', { island });
/** The home screen has drawn after coming forward: the dock over it goes. @returns {Promise<void>} */
export const dockHomeDrawn = () => call('dock_home_drawn');
/**
 * Squeezes the real glass under the island into the pill as the page folds it: `to` where the pill is, over `ms` on
 * `curve` (the spring's way from 0 to 1), then it drops by `drop` pixels and fades over `fade` ms, `after` ms in.
 * @param {{ to: DockIsland, ms: number, curve: number[], after: number, fade: number, drop: number }} fold
 * @returns {Promise<void>}
 */
export const dockGlassFold = (fold) => call('dock_glass_fold', { fold });
/** Folds the dock away, back to the game. @returns {Promise<void>} */
export const dockResume = () => call('dock_resume');
/** The home screen, in place of the dock. @returns {Promise<void>} */
export const dockHome = () => call('dock_home');
/**
 * Asks the game the dock shows to close, or ends it; Rust refuses when another game or session runs now.
 * @param {boolean} force @param {string} id @param {number} session @returns {Promise<void>}
 */
export const dockCloseGame = (force, id, session) => call('dock_close_game', { force, id, session });
/** @returns {Promise<StoreStatus[]>} */
export const storesStatus = () => call('stores_status');
/** Shows a store app so the player can sign in or deal with an update. @param {StoreKey} store @returns {Promise<void>} */
export const storesOpen = (store) => call('stores_open', { store });
/** @returns {Promise<Overlays>} */
export const overlayState = () => call('overlay_state');
/** @returns {Promise<boolean | null>} whether the stats show now */
export const overlayToggleStats = () => call('overlay_toggle_stats');
/** @returns {Promise<Quiet>} */
export const quietState = () => call('quiet_state');
/** @param {boolean} on @returns {Promise<Quiet>} */
export const quietSet = (on) => call('quiet_set', { on });
/** @returns {Promise<Startup>} */
export const startupState = () => call('startup_state');
/** @param {boolean} on @returns {Promise<Startup>} */
export const startupSet = (on) => call('startup_set', { on });
/** @returns {Promise<RestoreStep[]>} */
export const restoreChanges = () => call('restore_changes');
/**
 * Asks Windows for admin rights to repair Steam's background service.
 * @returns {Promise<void>}
 */
export const setupStart = () => call('setup_start');
/** @returns {Promise<Sound>} */
export const soundState = () => call('sound_state');
/** Makes a device the default output or microphone. @param {string} id @returns {Promise<Sound>} */
export const soundSetDefault = (id) => call('sound_set_default', { id });
/** @param {number} delta @returns {Promise<number>} the new volume */
export const soundChangeVolume = (delta) => call('sound_change_volume', { delta });
/** @param {boolean} mic @param {boolean} muted @returns {Promise<void>} */
export const soundSetMute = (mic, muted) => call('sound_set_mute', { mic, muted });
/** @returns {Promise<Accessories>} */
export const accessoriesState = () => call('accessories_state');
/**
 * Waits for the headset to take the setting.
 * @param {'sidetone' | 'auto-off'} setting
 * @param {number} value
 * @returns {Promise<Headset>} what the headset reads back
 */
export const headsetSet = (setting, value) => call('headset_set', { setting, value });
/** @param {string} id @returns {Promise<void>} */
export const controllerTurnOff = (id) => call('controller_turn_off', { id });
/** @returns {Promise<PadKind | null>} the kind of controller used last, null before any was */
export const controllerKind = () => call('controller_kind');
/** @returns {Promise<Prefs>} */
export const prefsState = () => call('prefs_state');
/** Offline update state. @returns {Promise<Update>} */
export const updatesState = () => call('updates_state');
/** Manual check, also when automatic checks are off. @returns {Promise<string | null>} */
export const updatesCheck = () => call('updates_check');
/** Downloads, then installs once no game runs and Lamplit is in front. @returns {Promise<Update>} */
export const updatesInstall = () => call('updates_install');
/** Built-in highlights on the first start of a new version. @returns {Promise<News | null>} */
export const updatesWhatsNew = () => call('updates_whats_new');
/** @param {boolean} on @returns {Promise<Prefs>} */
export const prefsSetCheckUpdates = (on) => call('prefs_set_check_updates', { on });
/** @param {boolean} on @returns {Promise<Prefs>} */
export const prefsSetSoundFollows = (on) => call('prefs_set_sound_follows', { on });
/** @param {InterfaceSounds} level @returns {Promise<Prefs>} */
export const prefsSetInterfaceSounds = (level) => call('prefs_set_interface_sounds', { level });
/** @param {Trailers} level @returns {Promise<Prefs>} */
export const prefsSetTrailers = (level) => call('prefs_set_trailers', { level });
/** Counts this start once; false after three starts or completing the hint. @param {FirstHint} name @returns {Promise<boolean>} */
export const prefsHintShown = (name) => call('prefs_hint_shown', { name });
/** @param {FirstHint} name @returns {Promise<void>} */
export const prefsHintDone = (name) => call('prefs_hint_done', { name });
/** @param {boolean} on @returns {Promise<Prefs>} */
export const prefsSetTouchpadMouse = (on) => call('prefs_set_touchpad_mouse', { on });
/** @param {EdgeButton} button @param {EdgeTarget} target @returns {Promise<Prefs>} */
export const prefsSetEdgeButton = (button, target) => call('prefs_set_edge_button', { button, target });
/** Steam opens its DevTools port from its next start, or doesn't. @param {boolean} on @returns {Promise<Prefs>} */
export const prefsSetSteamDevtools = (on) => call('prefs_set_steam_devtools', { on });
/** @param {boolean} on @returns {Promise<Prefs>} */
export const prefsSetSteamGuide = (on) => call('prefs_set_steam_guide', { on });
/** @param {boolean} on @returns {Promise<Prefs>} */
export const prefsSetOnlineArt = (on) => call('prefs_set_online_art', { on });
/** @param {number} minutes 0 for never @returns {Promise<Prefs>} */
export const prefsSetScreensaverMinutes = (minutes) => call('prefs_set_screensaver_minutes', { minutes });
/** @param {boolean} on @returns {Promise<Prefs>} */
export const prefsSetDock = (on) => call('prefs_set_dock', { on });
/** @returns {Promise<void>} once the PC has woken up again */
export const powerSleep = () => call('power_sleep');
/** @returns {Promise<void>} once Windows has started to restart */
export const powerRestart = () => call('power_restart');
/** @returns {Promise<void>} once Windows has started to shut down */
export const powerShutDown = () => call('power_shut_down');
/** Closes Lamplit and its supervisor. @returns {Promise<void>} */
export const appExit = () => call('app_exit');
/** @returns {Promise<string | null>} e.g. "3840 × 2160 at 120 Hz" */
export const displayMode = () => call('display_mode');
/** The report, with names and folders removed, for the preview. @returns {Promise<string>} */
export const reportPreview = () => call('report_preview');
/** Saves the preview in Downloads and returns its file name. @param {string} text @returns {Promise<string>} */
export const reportSave = (text) => call('report_save', { text });

// ---------- events ----------

/**
 * @template T
 * @param {string} name
 * @param {(payload: T) => void} handle
 * @returns {Promise<unknown>}
 */
const on = (name, handle) => tauri.event.listen(name, (/** @type {{ payload: T }} */ e) => handle(e.payload));

/** The library changed. @param {(games: Game[]) => void} handle */
export const onGames = (handle) => on('games', handle);
/** @param {(update: Update) => void} handle */
export const onUpdate = (handle) => on('update', handle);
/** Art for one game came in. @param {(update: { id: string, art: Art }) => void} handle */
export const onArt = (handle) => on('art', handle);
/** A controller press while Lamplit is in front, or Cross let go. @param {(action: Action | DockRelease) => void} handle */
export const onPad = (handle) => on('pad', handle);
/** Another kind of controller than before was used: the hints show its buttons. @param {(kind: PadKind) => void} handle */
export const onPadKind = (handle) => on('pad-kind', handle);
/** @param {(play: Play) => void} handle */
export const onPlay = (handle) => on('play', handle);
/** A controller brought Lamplit forward. @param {(runningId: string | null) => void} handle */
export const onSummoned = (handle) => on('summoned', handle);
/** The dock opens, folds away, or shows news. @param {(show: DockShow) => void} handle */
export const onDock = (handle) => on('dock', handle);
/** A controller press while the dock is open, or Cross let go. @param {(action: Action | DockRelease) => void} handle */
export const onDockPad = (handle) => on('dock-pad', handle);
/** @param {(step: LaunchStep) => void} handle */
export const onLaunchStep = (handle) => on('launch-step', handle);
/** @param {(stores: StoreStatus[]) => void} handle */
export const onStores = (handle) => on('stores', handle);
/** The headset, a controller or the sound device changed; accessoriesState and soundState have the news. @param {() => void} handle */
export const onAccessories = (handle) => on('accessories', handle);
/** @param {(level: InterfaceSounds) => void} handle */
export const onInterfaceSounds = (handle) => on('interface-sounds', handle);
/** A short message for the player. @param {(text: string) => void} handle */
export const onNotice = (handle) => on('notice', handle);
/** A completed restore step, also returned by restoreChanges. @param {(step: RestoreStep) => void} handle */
export const onRestoreStep = (handle) => on('restore-step', handle);
