// The player's choices about emulators, in emulators.json in the data folder: the found emulators they switched off,
// and the emulators they added by hand (Settings > Add a game > Add an emulator), each an exe, a folder of games and
// the file types to list there. An exe of a known emulator starts its games with that emulator's command line;
// any other starts `"<exe>" "<rom>"`, or the arguments the player typed, with `{rom}` for the game.

use super::{Install, Rom, Summary, args, discs, files_in, profile_of};
use crate::data;
use crate::error::{Error, Result};
use crate::files::{file_name, folder_key, on_a_drive};
use crate::library::{Game, Launch};
use crate::stores::names::prettify;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const FILE: &str = "emulators.json";

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The keys of the found emulators the player switched off.
    pub off: Vec<String>,
    pub added: Vec<Added>,
}

/// An emulator the player added by hand.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Added {
    pub exe: PathBuf,
    /// The folder of games, read with its subfolders.
    pub folder: PathBuf,
    /// The file types to list there, in lower case without the dot.
    pub extensions: Vec<String>,
    /// The arguments, with `{rom}` for the game. Empty: a known emulator's own command line, else `"<rom>"` alone.
    #[serde(default)]
    pub args: String,
}

impl Added {
    /// Its id: `user-` and a number made from its exe and folder, the same on every start.
    pub fn id(&self) -> String {
        let key = format!("{}|{}", folder_key(&self.exe), folder_key(&self.folder));
        // FNV-1a: short, and the same in every build (std's hasher isn't).
        let hash =
            key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        format!("user-{:08x}", hash & 0xffff_ffff)
    }

    /// The name Settings shows: the known emulator's, else the exe's folder's or file's.
    pub fn name(&self) -> String {
        if let Some(p) = profile_of(&self.exe) {
            return p.name.into();
        }
        let folder = self.exe.parent().map(file_name).unwrap_or_default();
        prettify(&if folder.is_empty() { super::stem(&self.exe) } else { folder })
    }
}

/// The games in the folder an emulator added by hand was given.
pub fn games(added: &Added) -> Vec<Game> {
    let extensions: Vec<&str> = added.extensions.iter().map(String::as_str).collect();
    let roms = files_in(std::slice::from_ref(&added.folder), true, &extensions);
    let profile = profile_of(&added.exe);
    let key = profile.map_or_else(|| added.id(), |p| p.key.to_string());
    let name = added.name();
    let roms = roms.into_iter().map(|path| Rom::new(path.clone(), profile.and_then(|p| (p.platform)(&path)))).collect();
    discs::group(roms)
        .into_iter()
        .map(|rom| {
            // What the player typed wins: a known emulator's command line may need what a folder doesn't say, such as
            // RetroArch's core.
            let args = match profile {
                Some(profile) if added.args.trim().is_empty() => {
                    (profile.args)(&Install { profile, exe: added.exe.clone() }, &rom)
                }
                _ => args::fill(&added.args, &rom.path.to_string_lossy()),
            };
            super::game(&key, &name, &added.exe, args, rom)
        })
        .collect()
}

/// An emulator added by hand, for Settings > Emulators.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AddedSummary {
    pub id: String,
    pub name: String,
    pub exe: String,
    pub folder: String,
    pub extensions: Vec<String>,
    pub args: String,
    pub games: usize,
}

/// What Settings > Emulators shows.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct State {
    pub found: Vec<Summary>,
    pub added: Vec<AddedSummary>,
}

/// The player's emulator choices and the emulators the last scan found. Tauri state.
pub struct Emulators {
    settings: Mutex<Settings>,
    found: Mutex<Vec<Summary>>,
}

impl Emulators {
    /// Not on the Builder: a file that can't be read is logged, and the log starts in setup.
    pub fn load() -> Self {
        Emulators { settings: Mutex::new(data::load_or_default(FILE)), found: Mutex::default() }
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().clone()
    }

    /// The emulators a scan found, with their counts.
    pub fn set_found(&self, found: Vec<Summary>) {
        *self.found.lock() = found;
    }

    /// Settings > Emulators, with the number of games each emulator added by hand has among `games`.
    pub fn state(&self, games: &[Game]) -> State {
        let settings = self.settings();
        let added = settings
            .added
            .iter()
            .map(|a| {
                let count = games
                    .iter()
                    .filter(|g| {
                        matches!(&g.launch, Launch::ExeArgs(exe, _) if folder_key(exe) == folder_key(&a.exe))
                            && inside(&g.dir, &a.folder)
                    })
                    .count();
                AddedSummary {
                    id: a.id(),
                    name: a.name(),
                    exe: a.exe.to_string_lossy().into_owned(),
                    folder: a.folder.to_string_lossy().into_owned(),
                    extensions: a.extensions.clone(),
                    args: a.args.clone(),
                    games: count,
                }
            })
            .collect();
        // The switches as the player set them now: the counts are the last scan's, which may not have run since.
        let found =
            self.found.lock().iter().map(|f| Summary { on: !settings.off.contains(&f.key), ..f.clone() }).collect();
        State { found, added }
    }

    /// Saves a change to the player's choices, then makes it.
    pub fn change(&self, change: impl FnOnce(&mut Settings) -> Result<()>) -> Result<()> {
        let mut settings = self.settings.lock();
        let mut next = settings.clone();
        change(&mut next)?;
        data::save(FILE, &next)?;
        *settings = next;
        Ok(())
    }
}

fn inside(path: &Path, folder: &Path) -> bool {
    folder_key(path).starts_with(&format!("{}\\", folder_key(folder)))
}

/// Switches the found emulator `key` on or off.
pub fn set_on(settings: &mut Settings, key: &str, on: bool) {
    settings.off.retain(|k| k != key);
    if !on {
        settings.off.push(key.into());
    }
}

/// Adds an emulator by hand, or tells the player why it can't be.
pub fn add(settings: &mut Settings, added: Added) -> Result<()> {
    let exe_ok = added.exe.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) && added.exe.is_file();
    if !on_a_drive(&added.exe) || !exe_ok {
        return Err(Error::Player(format!("{} isn't an exe on this PC's drives.", added.exe.display())));
    }
    if !on_a_drive(&added.folder) || !added.folder.is_dir() {
        return Err(Error::Player(format!("{} isn't a folder on this PC's drives.", added.folder.display())));
    }
    if added.extensions.is_empty() {
        return Err(Error::Player("Choose at least one type of file to list.".into()));
    }
    let id = added.id();
    settings.added.retain(|a| a.id() != id);
    settings.added.push(Added {
        extensions: added.extensions.iter().map(|x| x.trim_start_matches('.').to_lowercase()).collect(),
        ..added
    });
    Ok(())
}

/// Takes the emulator added by hand as `id` away again.
pub fn remove(settings: &mut Settings, id: &str) -> Result<()> {
    let before = settings.added.len();
    settings.added.retain(|a| a.id() != id);
    if settings.added.len() == before {
        return Err(Error::Player("That emulator isn't in Lamplit any more.".into()));
    }
    Ok(())
}

/// One type of file in a folder of games, for Add an emulator's checklist.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Extension {
    pub extension: String,
    pub files: usize,
}

/// The types of file in `folder` and its subfolders, most files first. Types that are never games (pictures, text,
/// saves, programs) are left out, so the checklist holds only what may be one. Archives stay: some emulators open
/// them.
pub fn extensions(folder: &Path) -> Result<Vec<Extension>> {
    const NOT_GAMES: &[&str] = &[
        "txt", "nfo", "md", "pdf", "htm", "html", "jpg", "jpeg", "png", "gif", "bmp", "webp", "ini", "cfg", "xml",
        "json", "dat", "db", "log", "sav", "srm", "state", "exe", "dll", "bat", "cmd", "lnk", "url", "sfv", "md5",
        "sha1",
    ];
    if !on_a_drive(folder) || !folder.is_dir() {
        return Err(Error::Player(format!("{} isn't a folder on this PC's drives.", folder.display())));
    }
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for path in all_files(folder) {
        if let Some(x) = super::extension(&path).filter(|x| !NOT_GAMES.contains(&x.as_str())) {
            *counts.entry(x).or_default() += 1;
        }
    }
    let mut out: Vec<Extension> = counts.into_iter().map(|(extension, files)| Extension { extension, files }).collect();
    out.sort_by(|a, b| b.files.cmp(&a.files).then_with(|| a.extension.cmp(&b.extension)));
    Ok(out)
}

/// Every file in `folder` and below, as `files_in` walks it.
fn all_files(folder: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![(folder.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(listing) = std::fs::read_dir(&dir) else { continue };
        for e in listing.flatten() {
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() && depth < 8 {
                stack.push((e.path(), depth + 1));
            } else if kind.is_file() && out.len() < 20_000 {
                out.push(e.path());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::tests::{put, scratch};
    use super::*;

    fn added(root: &Path, args: &str) -> Added {
        Added {
            exe: put(&root.join(r"My Emu\myemu.exe"), "MZ"),
            folder: root.join("Games"),
            extensions: vec!["n64".into(), "z64".into()],
            args: args.into(),
        }
    }

    #[test]
    fn an_emulator_added_by_hand_lists_the_files_of_its_types() {
        let root = scratch("custom");
        let racer = put(&root.join(r"Games\Racer (USA).z64"), "x");
        put(&root.join(r"Games\deep\Kart (Europe) (Rev 1).N64"), "x");
        put(&root.join(r"Games\readme.txt"), "x");
        let emu = added(&root, "--fullscreen {rom}");
        let found = games(&emu);
        let names: Vec<&str> = found.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Kart", "Racer"]);
        let racer_game = &found[1];
        assert_eq!(racer_game.id, format!("emu:{}:{}", emu.id(), folder_key(&racer)));
        assert_eq!(
            racer_game.launch,
            Launch::ExeArgs(emu.exe.clone(), format!("--fullscreen \"{}\"", racer.display()))
        );
        let shown = racer_game.emulator.as_ref().unwrap();
        assert_eq!((shown.name.as_str(), shown.platform.as_deref()), ("My Emu", None));
        // No arguments typed: the game's path alone.
        assert_eq!(
            games(&added(&root, ""))[1].launch,
            Launch::ExeArgs(emu.exe.clone(), format!("\"{}\"", racer.display()))
        );
        // The id stays the same from start to start, and differs for another folder.
        assert_eq!(emu.id(), added(&root, "").id());
        assert_ne!(emu.id(), Added { folder: root.join("Other"), ..emu.clone() }.id());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn adding_checks_the_exe_the_folder_and_the_types() {
        let root = scratch("custom-add");
        let mut settings = Settings::default();
        let emu = added(&root, "");
        std::fs::create_dir_all(&emu.folder).unwrap();
        let message = |r: Result<()>| match r {
            Err(Error::Player(m)) => m,
            other => panic!("expected a message for the player, got {other:?}"),
        };
        assert!(message(add(&mut settings, Added { extensions: vec![], ..emu.clone() })).contains("at least one type"));
        assert!(
            message(add(&mut settings, Added { folder: root.join("gone"), ..emu.clone() })).contains("isn't a folder")
        );
        assert!(
            message(add(&mut settings, Added { exe: put(&root.join("x.txt"), ""), ..emu.clone() }))
                .contains("isn't an exe")
        );
        assert!(
            message(add(&mut settings, Added { folder: PathBuf::from(r"\\nas\roms"), ..emu.clone() }))
                .contains("isn't a folder")
        );
        assert!(settings.added.is_empty());
        add(&mut settings, Added { extensions: vec![".Z64".into()], ..emu.clone() }).unwrap();
        add(&mut settings, emu.clone()).unwrap();
        assert_eq!(settings.added.len(), 1, "adding the same exe and folder again replaces it");
        assert_eq!(settings.added[0].extensions, ["n64", "z64"]);
        set_on(&mut settings, "retroarch", false);
        set_on(&mut settings, "retroarch", false);
        assert_eq!(settings.off, ["retroarch"]);
        set_on(&mut settings, "retroarch", true);
        assert!(settings.off.is_empty());
        remove(&mut settings, &emu.id()).unwrap();
        assert!(message(remove(&mut settings, &emu.id())).contains("isn't in Lamplit"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_checklist_counts_the_types_in_the_folder() {
        let root = scratch("custom-types");
        put(&root.join("a.iso"), "");
        put(&root.join(r"sub\b.ISO"), "");
        put(&root.join("c.chd"), "");
        put(&root.join("cover.png"), "");
        put(&root.join("readme.txt"), "");
        let found = extensions(&root).unwrap();
        assert_eq!(
            found,
            [Extension { extension: "iso".into(), files: 2 }, Extension { extension: "chd".into(), files: 1 }]
        );
        assert!(extensions(&root.join("gone")).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_switch_shows_at_once_before_the_scan_counts_again() {
        let emulators = Emulators { settings: Mutex::default(), found: Mutex::default() };
        let summary = |on| Summary { key: "retroarch".into(), name: "RetroArch".into(), exe: "x".into(), games: 2, on };
        emulators.set_found(vec![summary(true)]);
        // Saving to the data folder is data.rs's; the switch is set in memory as `change` sets it after the save.
        set_on(&mut emulators.settings.lock(), "retroarch", false);
        assert_eq!(emulators.state(&[]).found, [summary(false)]);
        set_on(&mut emulators.settings.lock(), "retroarch", true);
        assert_eq!(emulators.state(&[]).found, [summary(true)]);
    }

    #[test]
    fn choices_reach_the_page_as_in_their_fixture() {
        let state = State {
            found: Vec::new(),
            added: vec![AddedSummary {
                id: "user-1a2b3c4d".into(),
                name: "My Emu".into(),
                exe: r"D:\Emulators\My Emu\myemu.exe".into(),
                folder: r"D:\ROMs\N64".into(),
                extensions: vec!["z64".into()],
                args: "--fullscreen {rom}".into(),
                games: 3,
            }],
        };
        assert_eq!(serde_json::to_value(&state).unwrap()["added"], ipc_fixture!("emulators")["added"]);
        let types = [Extension { extension: "iso".into(), files: 2 }];
        assert_eq!(serde_json::to_value(types).unwrap(), ipc_fixture!("extensions"));
    }
}
