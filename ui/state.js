// @ts-check
// The page's one state object, the elements it draws into, and the questions every part asks of the state.

/**
 * @typedef {import('./api.js').Game} Game
 * @typedef {import('./api.js').StoreKey} StoreKey
 * @typedef {import('./api.js').LaunchStep} LaunchStep
 */

/** @typedef {Game & { el: HTMLElement }} Shown  a game in the cover row, with its cover */

/**
 * One line of the Settings screen: a heading, or a label with a value. Rows with a kind can be focused (✕ acts on
 * them); `adjust` rows change with ← and →.
 * @typedef {object} Row
 * @property {string} [heading]
 * @property {string} [kind]
 * @property {string} [key]  the section a section row opens, or the DualSense Edge button an edgebutton row sets
 * @property {string} [id]  the device or controller the row is about
 * @property {StoreKey} [store]
 * @property {string} [label]
 * @property {string} [value]
 * @property {string} [tone]  good or warn
 * @property {boolean} [adjust]
 * @property {import('./icons.js').IconId} [icon]
 * @property {string} [hold]  can't be taken back: Cross is held for it (hold.js), as this hint says
 * @property {string} [note]  what a held row does, shown before the press
 */

/** @param {string} id */
const $ = (id) => /** @type {HTMLElement} */ (document.getElementById(id));

export const els = {
  heroes: [$('heroA'), $('heroB')],
  info: $('info'),
  logo: /** @type {HTMLImageElement} */ ($('logo')),
  title: $('title'),
  store: $('store'),
  note: $('note'),
  played: $('played'),
  playtime: $('playtime'),
  status: $('status'),
  chips: $('chips'),
  clock: $('clock'),
  empty: $('empty'),
  noMatch: $('noMatch'),
  filters: $('filters'),
  row: $('row'),
  track: $('track'),
  overlay: $('overlay'),
  overlayTitle: $('overlayTitle'),
  overlaySub: $('overlaySub'),
  lift: $('lift'),
  veil: /** @type {HTMLCanvasElement} */ ($('veil')),
  stage: $('stage'),
  stageCopy: /** @type {HTMLCanvasElement} */ ($('stageCopy')),
  card: $('card'),
  face: $('face'),
  sheet: $('sheet'),
  details: $('details'),
  dName: $('dName'),
  dMeta: $('dMeta'),
  dStore: $('dStore'),
  dPlayed: $('dPlayed'),
  dTime: $('dTime'),
  dDir: $('dDir'),
  dChoices: $('dChoices'),
  artPick: $('artPick'),
  artTitle: $('artTitle'),
  artQuery: $('artQuery'),
  artStatus: $('artStatus'),
  artTiles: $('artTiles'),
  artChoices: $('artChoices'),
  artFiles: $('artFiles'),
  artPath: $('artPath'),
  artList: $('artList'),
  artKeys: $('artKeys'),
  capturesFace: $('capturesFace'),
  captureGrid: $('captureGrid'),
  captureMeta: $('captureMeta'),
  viewer: $('viewer'),
  viewerImage: /** @type {HTMLImageElement} */ ($('viewerImage')),
  viewerCaption: $('viewerCaption'),
  viewerError: $('viewerError'),
  about: $('about'),
  aboutStatus: $('aboutStatus'),
  aboutText: $('aboutText'),
  aboutDescription: $('aboutDescription'),
  aboutMeta: $('aboutMeta'),
  aboutGenres: $('aboutGenres'),
  aboutScreens: $('aboutScreens'),
  add: $('add'),
  addTitle: $('addTitle'),
  addPath: $('addPath'),
  addList: $('addList'),
  addName: $('addName'),
  addKeys: $('addKeys'),
  emuArgs: $('emuArgs'),
  emuKeys: $('emuKeys'),
  report: $('report'),
  reportText: $('reportText'),
  reportSave: /** @type {HTMLButtonElement} */ ($('reportSave')),
  reportBack: $('reportBack'),
  settings: $('settings'),
  settingsFace: $('settingsFace'),
  settingsTitle: $('settingsTitle'),
  settingsList: $('settingsList'),
  news: $('news'),
  newsVersion: $('newsVersion'),
  newsList: $('newsList'),
  newsClose: $('newsClose'),
  find: $('find'),
  findPlate: $('findPlate'),
  findKeys: $('findKeys'),
  findLine: $('findLine'),
  findField: $('findField'),
  findQuery: $('findQuery'),
  findStore: $('findStore'),
  findSort: $('findSort'),
  findCount: $('findCount'),
  findStores: $('findStores'),
  steps: $('steps'),
  toast: $('toast'),
  gameNews: $('gameNews'),
  hint: $('hint'),
  firstHint: $('firstHint'),
};

export const state = {
  /** @type {Shown[]} every game, hidden ones too, in the order Rust sends */
  all: [],
  /** @type {Shown[]} the cover row: favourites first, hidden games left out, and what `find` lets through (logic.js rowOf) */
  games: [],
  idx: 0,
  /** @type {import('./logic.js').Find} */
  find: { query: '', store: null, sort: 'played' },
  /** @type {string} the focused key, chip or store in Find (its data-id) */
  findFocus: 'a',
  /** Find's store list is open, grown up out of its chip */
  findList: false,
  /** @type {'browse' | 'starting' | 'details' | 'settings' | 'find' | 'add' | 'report' | 'news'} details: a game's menu (library.js) */
  mode: 'browse',
  report: { text: '', saving: false },
  /** whether the library has come in yet, so an empty row means no games found */
  loaded: false,
  /** the focused choice in a game's menu (logic.js detailChoices) */
  detailsIdx: 0,
  /** ✕ was pressed once on Remove from Lamplit */
  /** @type {import('./api.js').DockGame | null} the running game as the dock reads it, for the game menu's Close game */
  closer: null,
  /** Lamplit's screen can show HDR, as last read when a game's menu opened: the menu then has HDR */
  hdrScreen: false,
  /** @type {string | null} the game whose cover is lifted (lift.js); its cover in the row hides meanwhile */
  lifted: null,
  captures: {
    id: '',
    /** @type {import('./api.js').Capture[]} */
    items: [],
    open: false,
    fullscreen: false,
    idx: 0,
  },
  /** About (details.js), and the screenshot in focus or shown full screen. */
  about: {
    open: false,
    /** @type {import('./api.js').GameDetails | null} */
    data: null,
    idx: 0,
    fullscreen: false,
  },
  /**
   * Change art (art.js), over a game's menu. `found` is null while Steam's store is searched; `focus` is the data-id
   * of the focused cover or choice. While the player looks for a file, `browsing` is its kind, `folder` the folder
   * shown, `rows` its rows and `idx` the focused one.
   */
  art: {
    open: false,
    id: '',
    query: '',
    /** @type {import('./api.js').ArtCandidate[] | null} */
    found: null,
    error: '',
    focus: 'search',
    editing: false,
    saving: false,
    /** @type {import('./api.js').ArtKind | null} */
    browsing: null,
    /** @type {import('./api.js').Folder | null} */
    folder: null,
    /** @type {import('./folders.js').Row[]} */
    rows: [],
    idx: 0,
  },
  /**
   * Add a game (add.js): the list of programs, a folder of the PC, or naming the exe picked. `rows` are what the list
   * shows now. Add an emulator goes through its own views: its exe, its folder of games, the types of file there with
   * the arguments, and typing those.
   */
  add: {
    /** @type {'list' | 'browse' | 'name' | 'emu-exe' | 'emu-folder' | 'emu-types' | 'emu-args'} */
    view: 'list',
    /** @type {'list' | 'emulator'} where it opened: Add a game's list, or Add an emulator's first step */
    start: 'list',
    /**
     * What Add an emulator has so far: the exe and the folder its browser was in when it was chosen, the folder of
     * games and the one browsed to it, and its types of file, null while they are read.
     */
    emu: {
      exe: '',
      /** the known emulator the exe is, whose own command line starts its games when no arguments are typed */
      known: '',
      /** @type {import('./api.js').Folder | null} */
      exeAt: null,
      folder: '',
      /** @type {import('./api.js').Folder | null} */
      folderAt: null,
      /** @type {import('./api.js').Extension[] | null} */
      types: null,
      /** @type {string[]} */
      checked: [],
    },
    /** @type {import('./api.js').Program[] | null} */
    programs: null,
    /** @type {import('./api.js').Folder | null} */
    folder: null,
    /** @type {import('./folders.js').Row[]} */
    rows: [],
    idx: 0,
    exe: '',
    /** @type {'list' | 'browse'} the view naming goes back to */
    from: 'list',
    busy: false,
  },
  /** @type {import('./keyboard.js').Field | null} the names keyboard in use, which the PC's keyboard types into */
  typing: null,
  /** @type {string | null} the game being started */
  launching: null,
  /** @type {string | null} the game Lamplit is waiting on to close */
  running: null,
  /** @type {import('./api.js').PadKind} the kind of controller used last, whose buttons the hints show */
  padKind: 'dualsense',
  heroLayer: 0,
  /** @type {string | null} */
  heroKey: null,
  /** @type {Map<string, { rgb: number[], light: number }>} accent colour and brightness per art URL */
  accents: new Map(),
  /** @type {LaunchStep[]} checks of the launch in progress */
  steps: [],
  /** @type {Map<StoreKey, import('./api.js').StoreStatus>} */
  stores: new Map(),
  /** @type {import('./api.js').Overlays} */
  overlays: { nvidia_overlay: false, nvidia_stats: null },
  /** @type {import('./api.js').Quiet | null} */
  quiet: null,
  /** @type {import('./api.js').Startup | null} */
  startup: null,
  /** @type {import('./api.js').EmulatorsState | null} Settings > Emulators, null until read */
  emulators: null,
  restore: {
    running: false,
    /** @type {import('./api.js').RestoreStep[]} */
    steps: [],
    error: '',
  },
  /** @type {import('./api.js').Sound | null} */
  sound: null,
  /** @type {import('./api.js').Accessories | null} */
  accessories: null,
  /** @type {import('./api.js').Prefs | null} */
  prefs: null,
  /** @type {import('./api.js').Update} */
  update: { phase: 'idle', version: null, error: null },
  /** @type {string | null} e.g. "3840 × 2160 at 120 Hz" */
  display: null,
  /**
   * Section null is the list of sections. `focus` names the focused row (logic.js rowKey); `idx` is where that row is
   * in `rows`, worked out again on every render.
   */
  settings: {
    section: /** @type {string | null} */ (null),
    focus: /** @type {string | null} */ (null),
    idx: 0,
    rows: /** @type {Row[]} */ ([]),
  },
};

export const focused = () => state.games[state.idx];

/** A game in the library, also when the search or the store filter keeps it out of the row. @param {string} id */
export const byId = (id) => state.all.find((g) => g.id === id);

/** A store app's name, from the list Rust sends. @param {StoreKey | null} key */
export const storeName = (key) => state.stores.get(key)?.name;

/**
 * The store's logo (a symbol in index.html) and then `text`, for replaceChildren or append; only the text when there
 * is no store, or no logo for it (the Amazon Games app: Simple Icons took Amazon's logos out, lacking permission).
 * @param {StoreKey | null | undefined} key @param {string | Node} text @returns {(string | Node)[]}
 */
export function withStoreLogo(key, text) {
  return key && document.getElementById(`store-${key}`) ? [icon(`store-${key}`), text] : [text];
}

/** A store's logo from index.html, or an icon both pages share (icons.js), sized and coloured like the text beside it. @param {string} id */
export function icon(id) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.classList.add('store-logo');
  svg.setAttribute('aria-hidden', 'true');
  const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
  use.setAttribute('href', `#${id}`);
  svg.append(use);
  return svg;
}

/**
 * The step the player can act on: a sign-in to do, a store app that may be waiting for them, or a window that opened
 * and may need them (key "window").
 */
export const actionableStep = () =>
  [...state.steps].reverse().find((s) => (s.store || s.key === 'window') && (s.state === 'block' || s.state === 'warn'));
