// Emulators as sources of games, as stores are: Lamplit finds each known emulator that is installed (installs.rs),
// reads the game folders or game lists it already keeps (one file per emulator), and lists each game, started with
// the emulator's own full-screen command line. The player sets nothing up; emulators they add by hand (custom.rs)
// are read the same way. docs/emulators.md has the decisions and each emulator's sources.

mod azahar;
mod cemu;
mod dolphin;
mod duckstation;
mod flycast;
mod melonds;
mod mgba;
mod pcsx2;
mod ppsspp;
mod retroarch;
mod rpcs3;
mod ryujinx;
mod shadps4;
mod vita3k;
mod xemu;
mod xenia;

pub mod args;
pub mod custom;
mod discs;
mod ini;
mod installs;
pub mod names;
mod shortcut;

pub use custom::Settings;

use crate::error::Result;
use crate::files::{folder_key, on_a_drive};
use crate::library::{Game, Launch};
use crate::stores::Installed;
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// A known emulator: how Lamplit finds it, reads its games and starts one.
pub struct Profile {
    /// The id the page and the game ids use.
    pub key: &'static str,
    pub name: &'static str,
    /// Its exe's file names, in lower case.
    pub exes: &'static [&'static str],
    /// The start of its name in Windows' installed-programs list, in lower case.
    pub listed_as: &'static [&'static str],
    /// The folder names it is installed in: Scoop's app names, WinGet's package ids (up to the `_`), and the folder
    /// the common places hold. In lower case.
    pub folders: &'static [&'static str],
    /// The games it keeps.
    pub games: fn(&Install) -> Result<Vec<Rom>>,
    /// The arguments that start `rom` full screen and end the emulator when the game closes.
    pub args: fn(&Install, &Rom) -> String,
    /// The platform a game added from a folder in Add an emulator gets, by its file's extension.
    pub platform: fn(&Path) -> Option<&'static str>,
}

/// Every known emulator, in the order Settings lists them.
pub const PROFILES: &[&Profile] = &[
    &retroarch::PROFILE,
    &dolphin::PROFILE,
    &pcsx2::PROFILE,
    &duckstation::PROFILE,
    &ppsspp::PROFILE,
    &cemu::PROFILE,
    &ryujinx::PROFILE,
    &rpcs3::PROFILE,
    &xenia::PROFILE,
    &xemu::PROFILE,
    &mgba::PROFILE,
    &melonds::PROFILE,
    &flycast::PROFILE,
    &azahar::PROFILE,
    &vita3k::PROFILE,
    &shadps4::PROFILE,
];

/// The profile whose exe is `exe`.
pub fn profile_of(exe: &Path) -> Option<&'static Profile> {
    let name = crate::files::file_name(exe).to_lowercase();
    PROFILES.iter().copied().find(|p| p.exes.contains(&name.as_str()))
}

/// An emulator found on this PC.
#[derive(Clone)]
pub struct Install {
    pub profile: &'static Profile,
    pub exe: PathBuf,
}

impl Install {
    /// The folder its exe is in, where it runs from.
    pub fn dir(&self) -> &Path {
        self.exe.parent().unwrap_or(&self.exe)
    }
}

/// One game an emulator keeps.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Rom {
    /// The file the emulator starts, or the game's folder for a game kept as one.
    pub path: PathBuf,
    /// The emulator's own title for it, when it keeps one.
    pub title: Option<String>,
    /// "PlayStation 2".
    pub platform: Option<String>,
    pub art: ArtKey,
    /// The libretro core RetroArch starts it with.
    pub core: Option<PathBuf>,
}

impl Rom {
    pub fn new(path: PathBuf, platform: Option<&str>) -> Self {
        Rom { path, platform: platform.map(Into::into), ..Rom::default() }
    }

    /// A game of an emulator that keeps no title for it: on `platform`, whose system libretro names `system`, and
    /// with its art named after its file.
    pub fn of(path: PathBuf, platform: &str, system: &str) -> Self {
        let art = ArtKey { systems: vec![system.into()], names: vec![stem(&path)], local: None };
        Rom { path, platform: Some(platform.into()), art, ..Rom::default() }
    }
}

/// Where an emulated game's art may be: libretro's names for its system and the game, and RetroArch's own thumbnails.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ArtKey {
    /// libretro's names of the game's system ("Sony - PlayStation 2"), tried in turn.
    pub systems: Vec<String>,
    /// The names libretro's thumbnails may have, tags and all: the emulator's label, the file's name.
    pub names: Vec<String>,
    /// RetroArch's thumbnails for the game's playlist (`thumbnails\<playlist>`).
    pub local: Option<PathBuf>,
}

/// What the page shows of an emulated game.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Emulated {
    /// The emulator's key (`retroarch`), or `user-<n>` for one added by hand without a known profile.
    pub key: String,
    pub name: String,
    pub platform: Option<String>,
    #[serde(skip)]
    pub art: ArtKey,
}

/// One emulator for Settings > Emulators: what it is, where, and how many games it has.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Summary {
    pub key: String,
    pub name: String,
    pub exe: String,
    pub games: usize,
    pub on: bool,
}

/// The id of the game at `path` of the emulator `key`.
pub fn id(key: &str, path: &Path) -> String {
    format!("emu:{key}:{}", folder_key(path))
}

/// Every emulated game, and every emulator found with its count. An emulator that can't be read now keeps the games
/// it had in `previous`, as a store does. The player's switches and added emulators are in `settings`.
pub fn games(installed: &Installed, settings: &Settings, previous: &[Game]) -> (Vec<Game>, Vec<Summary>) {
    let mut out = Vec::new();
    let mut found = Vec::new();
    for install in installs::find(installed, settings) {
        let key = install.profile.key;
        let on = !settings.off.iter().any(|k| k == key);
        let games = match (install.profile.games)(&install) {
            Ok(roms) => to_games(&install, discs::group(roms)),
            Err(e) => {
                let kept: Vec<Game> = previous.iter().filter(|g| emulator_key(g) == Some(key)).cloned().collect();
                log::warn!("discovery {key}: {e}; keeping {} games from the previous scan", kept.len());
                kept
            }
        };
        log::info!(
            "discovery {key} ({}): {} games{}",
            install.exe.display(),
            games.len(),
            if on { "" } else { ", off" }
        );
        found.push(Summary {
            key: key.into(),
            name: install.profile.name.into(),
            exe: path_string(&install.exe),
            games: games.len(),
            on,
        });
        if on {
            out.extend(games);
        }
    }
    for added in &settings.added {
        let games = custom::games(added);
        log::info!("discovery {} ({}): {} games added by hand", added.id(), added.exe.display(), games.len());
        out.extend(games);
    }
    // One game once: the same file found by an emulator's list and a folder added by hand.
    let mut seen = HashSet::new();
    out.retain(|g| seen.insert(g.id.clone()));
    (out, found)
}

fn emulator_key(g: &Game) -> Option<&str> {
    g.emulator.as_ref().map(|e| e.key.as_str())
}

/// The library's games for an emulator's `roms`. A game whose file has gone, or which isn't on a drive, is left out.
fn to_games(install: &Install, roms: Vec<Rom>) -> Vec<Game> {
    roms.into_iter()
        .filter(|r| on_a_drive(&r.path) && on_disk(&r.path))
        .map(|rom| {
            let args = (install.profile.args)(install, &rom);
            game(install.profile.key, install.profile.name, &install.exe, args, rom)
        })
        .collect()
}

/// The game `exe` starts with `args`, the emulator being `key` and named `name`.
fn game(key: &str, name: &str, exe: &Path, args: String, rom: Rom) -> Game {
    let title = rom.title.clone().unwrap_or_else(|| stem(&rom.path));
    let mut g =
        Game::new(id(key, &rom.path), names::clean(&title), None, rom.path.clone(), Launch::ExeArgs(exe.into(), args));
    g.emulator = Some(Emulated { key: key.into(), name: name.into(), platform: rom.platform, art: rom.art });
    g
}

/// The game's file or folder is there. RetroArch names a file inside an archive as `<archive>#<file>`.
pub fn on_disk(path: &Path) -> bool {
    if path.exists() {
        return true;
    }
    let text = path.to_string_lossy();
    text.rsplit_once('#').is_some_and(|(archive, _)| Path::new(archive).is_file())
}

/// A file's name without its extension; a folder's name.
pub fn stem(path: &Path) -> String {
    let name = crate::files::file_name(path);
    if on_a_drive(path) && path.is_dir() {
        return name;
    }
    path.file_stem().map_or(name, |s| s.to_string_lossy().into_owned())
}

/// The files with one of `extensions` (lower case, without the dot) in `dirs`, and in their folders too with
/// `recursive`, A to Z. Paths that aren't on a drive are left out (`files::on_a_drive`), and so are hidden files.
pub fn files_in(dirs: &[PathBuf], recursive: bool, extensions: &[&str]) -> Vec<PathBuf> {
    walk(dirs, recursive, |p| extension(p).is_some_and(|x| extensions.contains(&x.as_str())))
}

/// The files in `dirs` (and their folders with `recursive`) that `keep` takes, A to Z. Stops at `MAX_FILES` files,
/// `MAX_FOLDERS` folders and `MAX_DEPTH` folders down: a drive's root given as a game folder must not hold up every
/// scan, which runs each time Lamplit comes forward.
fn walk(dirs: &[PathBuf], recursive: bool, keep: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    walk_at_most(dirs, recursive, keep, 10_000)
}

/// `walk`, reading at most `max_folders` folders.
fn walk_at_most(dirs: &[PathBuf], recursive: bool, keep: impl Fn(&Path) -> bool, max_folders: usize) -> Vec<PathBuf> {
    const MAX_FILES: usize = 20_000;
    const MAX_DEPTH: usize = 8;
    let mut out = Vec::new();
    let mut stack: Vec<(PathBuf, usize)> = dirs.iter().filter(|d| on_a_drive(d)).map(|d| (d.clone(), 0)).collect();
    let mut seen = HashSet::new();
    while let Some((dir, depth)) = stack.pop() {
        if !seen.insert(folder_key(&dir)) {
            continue;
        }
        if seen.len() > max_folders {
            log::warn!("discovery: more than {max_folders} folders under {}; the rest is left out", dirs[0].display());
            break;
        }
        let Ok(listing) = std::fs::read_dir(&dir) else { continue };
        for e in listing.flatten() {
            let Ok(kind) = e.file_type() else { continue };
            let path = e.path();
            if crate::files::file_name(&path).starts_with('.') {
                continue;
            }
            if kind.is_dir() {
                if recursive && depth < MAX_DEPTH {
                    stack.push((path, depth + 1));
                }
            } else if keep(&path) {
                out.push(path);
                if out.len() >= MAX_FILES {
                    log::warn!("discovery: more than {MAX_FILES} games in {}; the rest is left out", dir.display());
                    return sorted(out);
                }
            }
        }
    }
    sorted(out)
}

/// Every file in `dir` and below, as the scan walks it, for Add an emulator's checklist.
pub fn all_files(dir: &Path) -> Vec<PathBuf> {
    walk(&[dir.to_path_buf()], true, |_| true)
}

fn sorted(mut paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths.sort_by_cached_key(|p| folder_key(p));
    paths
}

/// A file's extension in lower case.
pub fn extension(path: &Path) -> Option<String> {
    path.extension().map(|x| x.to_string_lossy().to_lowercase())
}

fn path_string(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// A path from an emulator's config, with `/` or `\`, quoted or not: a relative one is inside the emulator's folder
/// `dir`, where a portable emulator keeps its files. None for a path that isn't on a drive: Windows would sign in to
/// that server with the player's account as soon as anything looked at it (`files::on_a_drive`).
pub fn resolve(dir: &Path, value: &str) -> Option<PathBuf> {
    let value = value.trim().trim_matches('"');
    if value.is_empty() {
        return None;
    }
    let path = PathBuf::from(value.replace('/', "\\"));
    Some(if path.is_absolute() { path } else { dir.join(path) }).filter(|p| on_a_drive(p))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::fs;

    /// A new empty folder for one test.
    pub fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lamplit-test-emu-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// Writes `text` to `path`, making its folders.
    pub fn put(path: &Path, text: &str) -> PathBuf {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        path.to_path_buf()
    }

    #[test]
    fn lists_the_files_of_its_types_in_its_folders() {
        let root = scratch("files");
        put(&root.join(r"PS2\Racer (USA).iso"), "x");
        put(&root.join(r"PS2\deep\a\Other (Europe).CHD"), "x");
        put(&root.join(r"PS2\readme.txt"), "x");
        put(&root.join(r"PS2\.hidden.iso"), "x");
        let flat = files_in(&[root.join("PS2")], false, &["iso", "chd"]);
        assert_eq!(flat, [root.join(r"PS2\Racer (USA).iso")]);
        let deep = files_in(&[root.join("PS2"), root.join("PS2")], true, &["iso", "chd"]);
        assert_eq!(deep, [root.join(r"PS2\deep\a\Other (Europe).CHD"), root.join(r"PS2\Racer (USA).iso")]);
        // A folder on a server is never read: Windows would sign in to it with the player's account.
        assert!(files_in(&[PathBuf::from(r"\\nas\roms")], true, &["iso"]).is_empty());
        // A file in an archive, as RetroArch names it.
        let zip = put(&root.join(r"SNES\Pack.zip"), "PK");
        assert!(on_disk(&PathBuf::from(format!("{}#Racer (USA).sfc", zip.display()))));
        assert!(!on_disk(&root.join(r"SNES\Gone.zip#Racer (USA).sfc")));
        // A tree bigger than the walk reads: it stops at its count of folders.
        for n in 0..6 {
            put(&root.join(format!(r"Big\{n}\Game {n}.iso")), "x");
        }
        let iso = |p: &Path| extension(p).as_deref() == Some("iso");
        assert_eq!(walk_at_most(&[root.join("Big")], true, iso, 100).len(), 6);
        assert!(walk_at_most(&[root.join("Big")], true, iso, 3).len() < 6, "the walk would read every folder");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn an_emulated_game_reaches_the_page_as_in_its_fixture() {
        let rom = Rom {
            path: PathBuf::from(r"D:\ROMs\PS2\Racer (USA).iso"),
            title: None,
            platform: Some("PlayStation 2".into()),
            art: ArtKey {
                systems: vec!["Sony - PlayStation 2".into()],
                names: vec!["Racer (USA)".into()],
                local: None,
            },
            core: None,
        };
        let exe = PathBuf::from(r"C:\Emulators\PCSX2\pcsx2-qt.exe");
        let g = game("pcsx2", "PCSX2", &exe, "-batch".into(), rom);
        assert_eq!(g.id, r"emu:pcsx2:d:\roms\ps2\racer (usa).iso");
        assert_eq!(g.name, "Racer");
        assert_eq!(g.launch, Launch::ExeArgs(exe, "-batch".into()));
        assert_eq!(serde_json::to_value(&g).unwrap(), ipc_fixture!("emulated"));
        let found = Summary {
            key: "retroarch".into(),
            name: "RetroArch".into(),
            exe: r"C:\RetroArch-Win64\retroarch.exe".into(),
            games: 12,
            on: true,
        };
        assert_eq!(serde_json::to_value([found]).unwrap(), ipc_fixture!("emulators")["found"]);
    }

    #[test]
    fn resolves_config_paths_against_the_emulators_folder() {
        let dir = Path::new(r"C:\Emulators\Dolphin");
        assert_eq!(resolve(dir, r"D:\Games\GC"), Some(PathBuf::from(r"D:\Games\GC")));
        assert_eq!(resolve(dir, "\"D:/Games/Wii\""), Some(PathBuf::from(r"D:\Games\Wii")));
        assert_eq!(resolve(dir, r"User\Games"), Some(dir.join(r"User\Games")));
        assert_eq!(resolve(dir, "  "), None);
        assert_eq!(resolve(dir, r"\\nas\roms"), None, "a server is never looked at");
    }
}
