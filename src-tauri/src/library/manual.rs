// Games the player adds by hand (Settings > Add a game): picked from the installed programs discovery passed over, or
// found by browsing the PC's drives for an exe or a script. They are kept in games.json, and launched by their exe
// like games outside any store, or by cmd.exe running their script.

use super::{ArtKind, Game, Launch, own_art};
use crate::error::{Error, Result};
use crate::files::{file_name, folder_key, is_script, on_a_drive};
use crate::stores::Installed;
use crate::stores::loose::{game_folder, is_container, name_for, passed_over};
use crate::win;
use serde::{Deserialize, Serialize};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// A game added by hand, as games.json keeps it.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Manual {
    pub name: String,
    /// The exe, or the .bat or .cmd script, that starts the game.
    pub exe: PathBuf,
}

/// The id of the game `exe` starts.
pub fn id(exe: &Path) -> String {
    format!("manual:{}", folder_key(exe))
}

/// The exe of the game added by hand as `id`, in lower case.
pub fn exe_of(id: &str) -> Option<PathBuf> {
    id.strip_prefix("manual:").map(PathBuf::from)
}

/// The game a games.json entry adds. Its folder is the exe's game folder, so the watch after a launch counts every
/// process from there as the game, as it does for games outside any store.
pub fn game(id: &str, m: &Manual) -> Game {
    let mut g = Game::new(id.into(), m.name.clone(), None, game_folder(&m.exe), Launch::Exe(m.exe.clone()));
    g.manual = true;
    g
}

/// Whether `exe` can be added as a game next to `games`, or what the player reads when it can't. Ok has the ids of the
/// games Lamplit guessed outside any store in the new game's folder (found by its exe, and the player picks the script
/// beside it) or around it (a folder that sorts games, taken for one, as "D:\Games\PC"): the new game takes their
/// place, and the next scan finds it instead (`stores::loose::games`). A store's game or one added by hand keeps its
/// folder.
pub fn check(exe: &Path, games: &[Game]) -> Result<Vec<String>> {
    let is_exe = exe.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"));
    if !on_a_drive(exe) || !(is_exe || is_script(exe)) || !exe.is_file() {
        return Err(Error::Player(format!("{} isn't an exe or a script on this PC's drives.", exe.display())));
    }
    let dir = game_folder(exe);
    // Taken for the game's folder, every program in it would count as the game while it runs.
    if is_container(&dir) {
        return Err(Error::Player(format!(
            "{} holds other programs too. Pick an exe in the game's own folder.",
            dir.display()
        )));
    }
    let key = folder_key(&dir);
    // The new game's folder, or one around it.
    let holds_new = |d: &Path| {
        let other = folder_key(d);
        key == other || key.starts_with(&format!("{other}\\"))
    };
    let overlaps = |d: &PathBuf| holds_new(d) || folder_key(d).starts_with(&format!("{key}\\"));
    let mut replaced = Vec::new();
    for g in games.iter().filter(|g| std::iter::once(&g.dir).chain(&g.extra_dirs).any(overlaps)) {
        if g.store.is_none() && !g.manual && holds_new(&g.dir) {
            replaced.push(g.id.clone());
            continue;
        }
        let hidden = if g.hidden { " It is hidden: Settings > Hidden games shows it again." } else { "" };
        return Err(Error::Player(format!("That folder belongs to {}, which Lamplit already has.{hidden}", g.name)));
    }
    Ok(replaced)
}

/// An installed program that isn't in the library.
#[derive(Serialize)]
pub struct Program {
    pub name: String,
    pub exe: String,
    /// Where it is installed.
    pub folder: String,
}

/// The installed programs that aren't among `games`, A to Z.
pub fn programs(games: &[Game]) -> Vec<Program> {
    passed_over(games, &Installed::read())
        .into_iter()
        .map(|(name, exe)| Program { name, folder: path_string(&game_folder(&exe)), exe: path_string(&exe) })
        .collect()
}

/// One folder of the PC, as the player browses for a game's exe, or for a file of art in Change art.
#[derive(Serialize)]
pub struct Folder {
    /// None for the list of drives.
    pub path: Option<String>,
    /// The folder above; None at a drive's root, where Back goes to the drives.
    pub parent: Option<String>,
    pub entries: Vec<FolderEntry>,
}

#[derive(Serialize)]
pub struct FolderEntry {
    pub name: String,
    pub path: String,
    pub kind: EntryKind,
    /// For an exe or a script: the name the game would get, as discovery names a game outside any store.
    pub title: Option<String>,
    /// For the exe of a known emulator: its name. Add an emulator starts its games with that emulator's own command
    /// line when the player types no arguments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emulator: Option<&'static str>,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[cfg_attr(test, derive(strum::VariantArray))]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Drive,
    Folder,
    Exe,
    /// A .bat or .cmd file.
    Script,
    /// A picture or a video, for Change art.
    Picture,
    Video,
}

/// The folders, exes and scripts in `path`, folders first, each A to Z; with no path, the PC's fixed drives. With
/// `art`, the files that can be that kind of art take the place of exes and scripts. Hidden and system files and
/// folders are left out, as Explorer does.
pub fn browse(path: Option<&str>, art: Option<ArtKind>) -> Result<Folder> {
    let Some(path) = path else {
        let entries = win::drives::fixed()
            .into_iter()
            .map(|d| {
                let root = path_string(&d);
                FolderEntry {
                    name: root.trim_end_matches('\\').into(),
                    path: root,
                    kind: EntryKind::Drive,
                    title: None,
                    emulator: None,
                }
            })
            .collect();
        return Ok(Folder { path: None, parent: None, entries });
    };
    let dir = PathBuf::from(path);
    // A path that isn't on a drive letter could reach another computer, which Windows would sign in to.
    if !on_a_drive(&dir) {
        return Err(Error::Player(format!("{path} isn't on this PC's drives.")));
    }
    let listing = std::fs::read_dir(&dir).map_err(|e| Error::Player(format!("Can't open {path}: {e}")))?;
    let mut entries: Vec<FolderEntry> =
        listing.flatten().filter_map(|e| entry(&e.path(), &e.metadata().ok()?, art)).collect();
    entries.sort_by_cached_key(|e| (e.kind != EntryKind::Folder, e.name.to_lowercase()));
    Ok(Folder { path: Some(path.into()), parent: dir.parent().map(path_string), entries })
}

fn entry(path: &Path, meta: &std::fs::Metadata, art: Option<ArtKind>) -> Option<FolderEntry> {
    const HIDDEN: u32 = 0x2;
    const SYSTEM: u32 = 0x4;
    if meta.file_attributes() & (HIDDEN | SYSTEM) != 0 {
        return None;
    }
    let exe = path.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"));
    let kind = match art {
        _ if meta.is_dir() => EntryKind::Folder,
        None if exe => EntryKind::Exe,
        None if is_script(path) => EntryKind::Script,
        Some(ArtKind::Trailer) if own_art::takes(ArtKind::Trailer, path) => EntryKind::Video,
        Some(kind) if kind != ArtKind::Trailer && own_art::takes(kind, path) => EntryKind::Picture,
        _ => return None,
    };
    let title = matches!(kind, EntryKind::Exe | EntryKind::Script).then(|| name_for(path));
    let emulator =
        (kind == EntryKind::Exe).then(|| crate::stores::emulators::profile_of(path).map(|p| p.name)).flatten();
    Some(FolderEntry { name: file_name(path), path: path_string(path), kind, title, emulator })
}

fn path_string(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stores::Store;
    use std::fs;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lamplit-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn file(p: PathBuf) -> PathBuf {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, b"MZ").unwrap();
        p
    }

    fn message<T: std::fmt::Debug>(r: Result<T>) -> String {
        match r {
            Err(Error::Player(m)) => m,
            other => panic!("expected a message for the player, got {other:?}"),
        }
    }

    #[test]
    fn adds_an_exe_in_a_folder_of_its_own() {
        let root = scratch("manual-check");
        let exe = file(root.join(r"Old Games\Racer\bin\racer.exe"));
        let store_dir = root.join(r"Old Games\Store Game");
        let other = file(store_dir.join(r"tools\tool.exe"));
        let mut store_game =
            Game::new("epic:s".into(), "Store Game".into(), Some(Store::Epic), store_dir, Launch::Uri("x".into()));
        assert!(check(&exe, &[store_game.clone()]).is_ok());
        // Its game is Racer, above bin.
        assert_eq!(game("id", &Manual { name: "Racer".into(), exe: exe.clone() }).dir, root.join(r"Old Games\Racer"));

        store_game.hidden = true;
        let inside = message(check(&other, &[store_game.clone()]));
        assert!(inside.starts_with("That folder belongs to Store Game") && inside.contains("Hidden games"), "{inside}");
        // A folder that holds a game's folder would count the game's processes as its own.
        let holder = file(root.join(r"Old Games\launcher.exe"));
        store_game.dir = root.join(r"Old Games\launcher\Store Game");
        let above = root.join(r"Old Games\launcher");
        let holder_in_own = file(above.join("launcher.exe"));
        assert!(message(check(&holder_in_own, &[store_game])).starts_with("That folder belongs to Store Game"));
        // Right in a folder named Games: no folder of its own.
        let loose = file(root.join(r"Games\tetris.exe"));
        assert!(message(check(&loose, &[])).contains("holds other programs too"));
        assert!(check(&holder, &[]).is_ok());
        // A game that starts from a script, in a folder of its own.
        let script = file(root.join(r"Old Games\Emu\Play.CMD"));
        assert!(check(&script, &[]).is_ok());
        assert_eq!(game("id", &Manual { name: "Emu".into(), exe: script }).dir, root.join(r"Old Games\Emu"));
        let readme = file(root.join(r"Old Games\Racer\readme.txt"));
        assert!(message(check(&readme, &[])).contains("isn't an exe or a script"));
        assert!(message(check(&root.join(r"Old Games\Racer\gone.bat"), &[])).contains("isn't an exe or a script"));
        let nas = message(check(Path::new(r"\\nas\games\x.exe"), &[]));
        assert!(nas.contains("isn't an exe or a script on this PC's drives"), "{nas}");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn adds_a_game_inside_a_folder_lamplit_took_for_one_game() {
        let root = scratch("manual-guessed");
        let games_dir = root.join("Games");
        // The player keeps their games in Games\PC, which so far holds one: discovery takes PC for that game.
        let exe = file(games_dir.join(r"PC\Racer\racer.exe"));
        let pc = games_dir.join("PC");
        let mut guessed = crate::stores::loose::games(&[], &[], std::slice::from_ref(&games_dir), &[]);
        assert!(guessed.len() == 1 && guessed[0].dir == pc, "{:?}", guessed.iter().map(|g| &g.dir).collect::<Vec<_>>());
        guessed[0].hidden = true;
        assert_eq!(check(&exe, &guessed).unwrap(), [guessed[0].id.clone()]);
        // Once it is added, the next scan no longer takes PC for a game.
        let added = game(&id(&exe), &Manual { name: "Racer".into(), exe: exe.clone() });
        assert!(crate::stores::loose::games(&[added], &[], std::slice::from_ref(&games_dir), &[]).is_empty());

        // A guess inside the new game's folder would become part of it.
        let racer = games_dir.join(r"PC\Racer");
        let inside = Game::new("pc:racer".into(), "Racer".into(), None, racer, Launch::Exe(exe.clone()));
        let around = file(pc.join("menu.exe"));
        assert!(message(check(&around, &[inside])).starts_with("That folder belongs to Racer"));
        // A store's game or one added by hand keeps its folder.
        let store_game =
            Game::new("epic:pc".into(), "PC".into(), Some(Store::Epic), pc.clone(), Launch::Uri("x".into()));
        let by_hand = game("manual:pc", &Manual { name: "PC Menu".into(), exe: around });
        assert!(message(check(&exe, &[store_game])).starts_with("That folder belongs to PC"));
        assert!(message(check(&exe, &[by_hand])).starts_with("That folder belongs to PC Menu"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_script_takes_the_place_of_the_exe_lamplit_found_beside_it() {
        let root = scratch("manual-beside");
        let games_dir = root.join("Games");
        file(games_dir.join(r"Racer\racer.exe"));
        let script = file(games_dir.join(r"Racer\Play.bat"));
        let found = crate::stores::loose::games(&[], &[], std::slice::from_ref(&games_dir), &[]);
        assert_eq!(check(&script, &found).unwrap(), [found[0].id.clone()]);
        let added = game(&id(&script), &Manual { name: "Racer".into(), exe: script });
        assert!(crate::stores::loose::games(&[added], &[], &[games_dir], &[]).is_empty());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn browses_folders_and_exes() {
        let root = scratch("manual-browse");
        file(root.join(r"Zed\z.exe"));
        file(root.join(r"alpha\a.txt"));
        file(root.join("Game.EXE"));
        file(root.join("notes.txt"));
        file(root.join("b.exe"));
        file(root.join(r"RetroArch\retroarch.exe"));
        file(root.join("start.bat"));
        file(root.join("Run.CMD"));
        file(root.join("setup.ps1"));
        fs::create_dir_all(root.join("Secret")).unwrap();
        let secret = std::process::Command::new("attrib").arg("+h").arg(root.join("Secret")).status().unwrap();
        assert!(secret.success());
        file(root.join("cover.png"));
        file(root.join("trailer.MP4"));
        let folder = browse(Some(&path_string(&root)), None).unwrap();
        let listed: Vec<(&str, EntryKind)> = folder.entries.iter().map(|e| (e.name.as_str(), e.kind)).collect();
        assert_eq!(
            listed,
            [
                ("alpha", EntryKind::Folder),
                ("RetroArch", EntryKind::Folder),
                ("Zed", EntryKind::Folder),
                ("b.exe", EntryKind::Exe),
                ("Game.EXE", EntryKind::Exe),
                ("Run.CMD", EntryKind::Script),
                ("start.bat", EntryKind::Script)
            ]
        );
        assert_eq!(folder.parent, root.parent().map(path_string));
        // Change art lists the pictures or the videos instead.
        let files = |art| {
            let folder = browse(Some(&path_string(&root)), Some(art)).unwrap();
            folder
                .entries
                .into_iter()
                .filter(|e| e.kind != EntryKind::Folder)
                .map(|e| (e.name, e.kind))
                .collect::<Vec<_>>()
        };
        assert_eq!(files(ArtKind::Portrait), [("cover.png".to_string(), EntryKind::Picture)]);
        assert_eq!(files(ArtKind::Trailer), [("trailer.MP4".to_string(), EntryKind::Video)]);
        // The title an exe in its own folder gets is the folder's.
        let zed = browse(Some(&path_string(&root.join("Zed"))), None).unwrap();
        assert_eq!(zed.entries[0].title.as_deref(), Some("Zed"));
        // A script's too, and right in a folder that holds other programs, the script's own.
        file(root.join(r"Zed\z.bat"));
        let zed = browse(Some(&path_string(&root.join("Zed"))), None).unwrap();
        assert_eq!(zed.entries.iter().find(|e| e.name == "z.bat").unwrap().title.as_deref(), Some("Zed"));
        let games = file(root.join(r"Games\RetroArcade.bat"));
        let meta = fs::metadata(&games).unwrap();
        assert_eq!(entry(&games, &meta, None).unwrap().title.as_deref(), Some("Retro Arcade"));
        assert!(browse(Some(r"\\nas\games"), None).is_err());
        let drives = browse(None, None).unwrap();
        assert!(drives.path.is_none() && drives.entries.iter().any(|d| d.name == "C:" && d.kind == EntryKind::Drive));
        // A known emulator's exe says which it is, for Add an emulator; another exe doesn't.
        let ra = browse(Some(&path_string(&root.join("RetroArch"))), None).unwrap();
        assert_eq!(ra.entries[0].emulator, Some("RetroArch"));
        assert_eq!(folder.entries.iter().find(|e| e.name == "b.exe").unwrap().emulator, None);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn payloads_reach_the_page_as_in_their_fixtures() {
        let folder = Folder {
            path: Some(r"D:\Games".into()),
            parent: Some(r"D:\".into()),
            entries: vec![
                FolderEntry {
                    name: "Racer".into(),
                    path: r"D:\Games\Racer".into(),
                    kind: EntryKind::Folder,
                    title: None,
                    emulator: None,
                },
                FolderEntry {
                    name: "tetris.exe".into(),
                    path: r"D:\Games\tetris.exe".into(),
                    kind: EntryKind::Exe,
                    title: Some("Tetris".into()),
                    emulator: None,
                },
                FolderEntry {
                    name: "windowed.bat".into(),
                    path: r"D:\Games\windowed.bat".into(),
                    kind: EntryKind::Script,
                    title: Some("Windowed".into()),
                    emulator: None,
                },
            ],
        };
        assert_eq!(serde_json::to_value(folder).unwrap(), ipc_fixture!("folder"));
        let kinds = <EntryKind as strum::VariantArray>::VARIANTS;
        assert_eq!(serde_json::to_value(kinds).unwrap(), ipc_fixture!("values")["entry_kind"]);
        let program = Program {
            name: "Old Racer".into(),
            exe: r"C:\Program Files\Old Racer\racer.exe".into(),
            folder: r"C:\Program Files\Old Racer".into(),
        };
        assert_eq!(serde_json::to_value([program]).unwrap(), ipc_fixture!("programs"));
    }
}
