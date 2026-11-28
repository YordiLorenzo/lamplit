// @ts-check
// Add a game, with a controller alone, from Settings or the empty home screen: an installed program Lamplit passed
// over, or an exe or a script (.bat, .cmd) found by browsing the PC's drives and folders; then its name, typed on the
// names keyboard, and its art through Change art. And Add an emulator, from Add a game's list or Settings >
// Emulators: the emulator's exe and its folder of games, browsed for the same way, then the types of file to list
// there and the arguments it starts them with, typed on the arguments keyboard.

import * as api from './api.js';
import { openArt } from './art.js';
import { clickedRow, drawRows, folderRows } from './folders.js';
import { showHints, toast } from './hints.js';
import { argsField, clickable, draw, moveKey, nameField, pressKey, setText } from './keyboard.js';
import { focusGame, openDetails, render as renderRow, setGames } from './library.js';
import { ROM, emulatorTypeRows, rowKey } from './logic.js';
import { grow } from './morph.js';
import { backFromAdd, fitPlate, turnPlate } from './settings.js';
import { sfx } from './sounds.js';
import { els, state } from './state.js';

/** @typedef {import('./folders.js').Row} AddRow */

const field = nameField(els.addKeys, els.addName, 40);
/** Add an emulator's arguments: room for a few options and a path. */
const args = argsField(els.emuKeys, els.emuArgs, 160);

/** The views that browse the PC's drives and folders. */
const BROWSING = ['browse', 'emu-exe', 'emu-folder'];

const TITLES = {
  list: 'Add a game',
  browse: "Choose the game's exe or script",
  name: 'Name the game',
  'emu-exe': "Choose the emulator's exe",
  'emu-folder': 'Choose its folder of games',
  'emu-types': 'Choose the file types',
  'emu-args': 'Type the arguments',
};

/** What Back on the first view goes back to: Settings, when Add a game was pushed inside its plate. @type {(() => void) | null} */
let backTo = null;
/** Folder listings and readings asked for so far: an older answer, after the player has moved on, is dropped. */
let listings = 0;

/**
 * Add a game, in Settings' plate, or with `start` 'emulator' Add an emulator's first step. From Settings (`back`,
 * which Back on the first view returns to) it is pushed inside the plate, which turns to its size (settings.js
 * turnPlate); from the empty home screen the plate grows out of its line.
 * @param {(() => void) | null} [back]
 * @param {'list' | 'emulator'} [start]
 */
export function openAdd(back = null, start = 'list') {
  backTo = back;
  state.mode = 'add';
  const view = start === 'emulator' ? 'emu-exe' : 'list';
  state.add = { ...state.add, view, start, programs: null, folder: null, idx: 0, exe: '', from: 'list', busy: false };
  const plate = els.settings;
  const from = plate.getBoundingClientRect();
  els.add.classList.add('on');
  sfx.open();
  render();
  if (back) turnPlate('settings-to-add', from, 'tap');
  else {
    fitPlate(els.add);
    plate.classList.add('grown', 'on');
    grow(plate, lineBox());
  }
  if (start === 'emulator') startEmulator();
  else loadPrograms();
}

/** The empty home screen's line: its text, not the whole screen that centres it. */
function lineBox() {
  const text = document.createRange();
  text.selectNodeContents(els.empty);
  return text.getBoundingClientRect();
}

async function loadPrograms() {
  try {
    const programs = await api.libraryPrograms();
    if (state.mode !== 'add') return;
    state.add.programs = programs;
  } catch (e) {
    toast(e.message, { warn: true });
    state.add.programs = [];
  }
  if (state.mode === 'add' && state.add.view === 'list') render();
}

/** @param {AddRow[]} list */
const focusable = (list) => list.filter((r) => r.kind);

/**
 * Lists a folder, or the drives with null, in `view`. Focus goes to the row of `focus`, the folder the player came
 * up from, if it is there.
 * @param {string | null} path
 * @param {typeof state.add.view} [view]
 * @param {string | null} [focus]
 */
async function browse(path, view = state.add.view, focus = state.add.folder?.path) {
  const asked = ++listings;
  state.add.busy = true;
  try {
    const folder = await api.libraryBrowse(path, null);
    if (asked !== listings || state.mode !== 'add') return;
    Object.assign(state.add, { view, folder });
    state.add.idx = Math.max(0, focusable(rows()).findIndex((r) => r.path === focus));
    sfx.move();
  } catch (e) {
    toast(e.message, { warn: true });
  } finally {
    if (asked === listings) state.add.busy = false;
  }
  if (state.mode === 'add') render();
}

/**
 * `folder` with only its entries of `kinds`.
 * @param {import('./api.js').Folder} folder @param {...import('./api.js').FolderEntry['kind']} kinds
 */
const only = (folder, ...kinds) => ({ ...folder, entries: folder.entries.filter((e) => kinds.includes(e.kind)) });

/** @returns {AddRow[]} */
function rows() {
  const { view, programs, folder, emu } = state.add;
  // Add an emulator opens on its browser, which shows once the drives are listed.
  if (BROWSING.includes(view) && !folder) return [{ kind: '', label: 'Looking for drives…' }];
  if (view === 'browse') return folderRows(folder, 'No folders, exes or scripts here');
  // An emulator is an exe: a script that starts one would be its own game.
  if (view === 'emu-exe') return folderRows(only(folder, 'drive', 'folder', 'exe'), 'No folders or exes here');
  if (view === 'emu-folder') {
    const inside = only(folder, 'drive', 'folder');
    // At the drives there is no folder to use yet; a whole drive Rust refuses, since every scan would read it.
    if (folder.path === null) return folderRows(inside, 'No drives found');
    if (folder.parent === null) return folderRows(inside, 'No folders here');
    return [{ kind: 'usefolder', label: 'Use this folder', path: folder.path }, ...(inside.entries.length ? folderRows(inside, '') : [])];
  }
  if (view === 'emu-types') return emulatorTypeRows(emu.types, emu.checked, args.text, emu.known);
  /** @type {AddRow[]} */
  const list = [{ kind: 'browse', label: 'Browse drives and folders' }, { kind: 'emulator', label: 'Add an emulator' }, { heading: 'Programs on this PC' }];
  if (!programs) list.push({ kind: '', label: 'Looking for programs…' });
  else if (!programs.length) list.push({ kind: '', label: 'No other programs found' });
  else list.push(...programs.map((p) => ({ kind: 'program', label: p.name, value: p.folder, path: p.exe, title: p.name })));
  return list;
}

/** The line under the title: where the browser is, what is being named, or what the step is about. */
function pathLine() {
  const a = state.add;
  if (BROWSING.includes(a.view)) return a.folder?.path ?? 'This PC';
  if (a.view === 'name') return a.exe;
  if (a.view === 'emu-types') return a.emu.folder;
  if (a.view === 'emu-args') return `${ROM} stands for the game's file`;
  return 'A program on this PC, or an exe or script on its drives';
}

function render() {
  const a = state.add;
  els.add.classList.toggle('naming', a.view === 'name');
  els.add.classList.toggle('arguments', a.view === 'emu-args');
  els.addTitle.textContent = TITLES[a.view];
  els.addPath.textContent = pathLine();
  if (a.view !== 'name' && a.view !== 'emu-args') {
    a.rows = rows();
    a.idx = Math.min(a.idx, focusable(a.rows).length - 1);
    drawRows(els.addList, a.rows, a.idx);
  }
  showHints();
}

/** The focused row of the list or the folder. */
export const addRow = () => focusable(state.add.rows)[state.add.idx];

/** @param {number} delta */
function move(delta) {
  const a = state.add;
  const last = focusable(a.rows).length - 1;
  const next = Math.max(0, Math.min(last, a.idx + delta));
  if (next === a.idx) return sfx.edge();
  a.idx = next;
  sfx.move();
  render();
}

/** ✕ on the focused row. */
function press() {
  const a = state.add;
  const row = addRow();
  // A folder with nothing to open or choose has only a line saying so.
  if (!row) return;
  if (row.kind === 'browse') browse(null, 'browse');
  else if (row.kind === 'emulator') startEmulator();
  else if (row.kind === 'drive' || row.kind === 'folder') browse(row.path);
  else if (row.kind === 'exe' && a.view === 'emu-exe') chooseExe(row.path, row.emulator ?? '');
  else if (row.kind === 'exe' || row.kind === 'script' || row.kind === 'program') name(row.path, row.title);
  else if (row.kind === 'usefolder') chooseFolder(row.path);
  else if (row.kind === 'type') checkType(row.id);
  else if (row.kind === 'args') editArgs();
  else if (row.kind === 'emuadd') saveEmulator();
}

/**
 * The name step for `exe`, starting from the name Lamplit suggests.
 * @param {string} exe @param {string} suggested
 */
function name(exe, suggested) {
  const a = state.add;
  Object.assign(a, { from: a.view === 'browse' ? 'browse' : 'list', view: 'name', exe });
  state.typing = field;
  setText(field, suggested);
  sfx.open();
  render();
}

// ---------- Add an emulator ----------

/** Its first step: the emulator's exe, from the drives. */
function startEmulator() {
  state.add.emu = { exe: '', known: '', exeAt: null, folder: '', folderAt: null, types: null, checked: [] };
  setText(args, '');
  browse(null, 'emu-exe');
}

/**
 * The emulator's exe is chosen: on to its folder of games, from the drives. Arguments typed for another exe go.
 * @param {string} exe @param {string} known  the emulator Lamplit knows it as, if it does
 */
function chooseExe(exe, known) {
  const { emu, folder } = state.add;
  if (exe !== emu.exe) setText(args, '');
  Object.assign(emu, { exe, known, exeAt: folder });
  browse(null, 'emu-folder', null);
}

/**
 * The folder of games is chosen: its types of file are read, and the most common one is checked.
 * @param {string} folder
 */
async function chooseFolder(folder) {
  const asked = ++listings;
  Object.assign(state.add.emu, { folder, folderAt: state.add.folder, types: null, checked: [] });
  Object.assign(state.add, { view: 'emu-types', idx: 0 });
  sfx.open();
  render();
  try {
    const types = await api.emulatorsExtensions(folder);
    if (asked !== listings || state.mode !== 'add') return;
    Object.assign(state.add.emu, { types, checked: types.slice(0, 1).map((t) => t.extension) });
    state.add.idx = 0;
  } catch (e) {
    if (asked !== listings || state.mode !== 'add') return;
    toast(e.message, { warn: true });
    // Back to the folder, which can't be read.
    Object.assign(state.add, { view: 'emu-folder', folder: state.add.emu.folderAt, idx: 0 });
  }
  render();
}

/** ✕ on a type of file: listed, or not. The checked ones keep the list's order. @param {string} extension */
function checkType(extension) {
  const { emu } = state.add;
  emu.checked = emu.types.map((t) => t.extension).filter((x) => (x === extension) !== emu.checked.includes(x));
  sfx.move();
  render();
}

/** The arguments keyboard, on Done when there is text to take, else on -, where most options start. */
function editArgs() {
  state.add.view = 'emu-args';
  state.typing = args;
  setText(args, args.text);
  if (!args.text) {
    args.focus = '-';
    draw(args);
  }
  sfx.open();
  render();
}

/** Done, or ○: back to the checklist, on Arguments, whose value shows what was typed. */
function doneArgs() {
  const a = state.add;
  a.view = 'emu-types';
  state.typing = null;
  a.idx = focusable(rows()).findIndex((r) => r.kind === 'args');
  sfx.back();
  render();
}

/** Adds the emulator, then Settings > Emulators shows it, as the games it lists come in. */
async function saveEmulator() {
  const a = state.add;
  const { exe, folder, checked } = a.emu;
  a.busy = true;
  try {
    const emulators = await api.emulatorsAdd(exe, folder, checked, args.text);
    if (state.mode !== 'add') return;
    state.emulators = emulators;
    const added = emulators.added.find((x) => x.exe === exe && x.folder === folder);
    backFromAdd('emulators', added ? rowKey({ kind: 'emuremove', id: added.id }) : null, sfx.open);
    toast(`Added ${added?.name ?? 'the emulator'}.`, { icon: 'i-emulator' });
  } catch (e) {
    toast(e.message, { warn: true });
  } finally {
    a.busy = false;
  }
}

// ---------- going back ----------

/**
 * ○ goes one step back: from naming or the arguments to the view before, from a folder up a level, from the drives to
 * the step before or the list, from the first view out.
 */
function back() {
  const a = state.add;
  if (a.view === 'name') {
    a.view = a.from;
    state.typing = null;
    sfx.back();
    render();
  } else if (a.view === 'emu-args') {
    doneArgs();
  } else if (a.view === 'emu-types') {
    // A reading still on its way is dropped; the folder shows with focus on Use this folder.
    listings++;
    Object.assign(a, { view: 'emu-folder', folder: a.emu.folderAt, idx: 0 });
    sfx.back();
    render();
  } else if (BROWSING.includes(a.view) && a.folder && a.folder.path !== null) {
    browse(a.folder.parent);
  } else if (a.view === 'emu-folder') {
    Object.assign(a, { view: 'emu-exe', folder: a.emu.exeAt });
    a.idx = Math.max(0, focusable(rows()).findIndex((r) => r.path === a.emu.exe));
    sfx.back();
    render();
  } else if (a.view !== 'list' && a.start === 'list') {
    // From the drives to the list, onto the row that opened them.
    Object.assign(a, { view: 'list', folder: null, idx: a.view === 'browse' ? 0 : 1 });
    sfx.back();
    render();
  } else if (backTo) {
    state.typing = null;
    els.add.classList.remove('on');
    backTo();
  } else {
    closeAdd(false, !state.all.length);
  }
}

/**
 * Closes Add a game and its plate, also when a game's news takes the screen (launch.js).
 * @param {boolean} [quiet]  no sound
 * @param {boolean} [toLine]  the plate returns into the empty home screen's line it grew from
 */
export function closeAdd(quiet = false, toLine = false) {
  state.mode = 'browse';
  state.typing = null;
  els.add.classList.remove('on');
  const plate = els.settings;
  if (toLine) grow(plate, lineBox(), { back: true, done: () => plate.classList.remove('on') });
  else plate.classList.remove('on');
  if (!quiet) sfx.back();
  showHints();
}

/** Adds the game, then lifts its cover into Change art, searching for its name. */
async function save() {
  const a = state.add;
  a.busy = true;
  try {
    const { id, games } = await api.libraryAddGame(a.exe, field.text);
    if (state.mode !== 'add') return;
    closeAdd(true);
    setGames(games);
    focusGame(id);
    renderRow();
    openDetails();
    openArt();
  } catch (e) {
    toast(e.message, { warn: true });
  } finally {
    a.busy = false;
  }
}

/**
 * A controller press, a key or a click while Add a game is open.
 * @param {import('./api.js').Action} action
 */
export function actAdd(action) {
  const a = state.add;
  if (a.busy) return;
  const dir = action === 'up' || action === 'down' || action === 'left' || action === 'right' ? action : null;
  const typing = a.view === 'name' ? field : a.view === 'emu-args' ? args : null;
  if (typing) {
    if (action === 'back') back();
    else if (action === 'ok' && pressKey(typing)) (typing === field ? save : doneArgs)();
    else if (action === 'square') pressKey(typing, 'delete');
    else if (action === 'triangle') pressKey(typing, 'space');
    else if (dir) (moveKey(typing, dir) ? sfx.move : sfx.edge)();
    return;
  }
  const row = addRow();
  // As in Settings: → opens what ← came out of.
  if (action === 'back' || (action === 'left' && a.view !== 'list')) back();
  else if (action === 'ok' || (action === 'right' && (row?.kind === 'drive' || row?.kind === 'folder'))) press();
  else if (action === 'up' || action === 'down') move(action === 'up' ? -1 : 1);
  else if (action === 'l1' || action === 'r1') move(action === 'l1' ? -8 : 8);
}

clickable(field, () => state.mode === 'add' && state.add.view === 'name' && !state.add.busy, save);
clickable(args, () => state.mode === 'add' && state.add.view === 'emu-args' && !state.add.busy, doneArgs);

// A click on a row focuses and opens it.
els.addList.addEventListener('click', (e) => {
  const target = clickedRow(els.addList, state.add.rows, e);
  if (!target || state.mode !== 'add' || state.add.busy) return;
  state.add.idx = focusable(state.add.rows).indexOf(target);
  press();
});
