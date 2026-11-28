// mGBA: its library (library.sqlite3 in its config folder) lists the games in the folders the player added to it,
// each with the platform mGBA read from the game itself.
//
// Sources, mGBA's code (https://github.com/mgba-emu/mgba, master on 2026-11-28):
// - src/core/config.c, mCoreConfigDirectory: the config folder is the portable one when portable.ini can be opened
//   beside the exe (mCoreConfigPortableIniPath; mCoreConfigPortablePath: that folder, or `path` in the file's
//   [portable] section, relative to it), else %APPDATA%\mGBA (FOLDERID_RoamingAppData and projectName, which is
//   `project(mGBA)` in CMakeLists.txt).
// - src/platform/qt/Window.cpp: the library is `library.sqlite3` in that folder (ConfigController::configDir).
// - src/core/library.c, mLibraryLoad: the tables `roots` (rootid, path), `paths` (romid, path, rootid, customTitle)
//   and `roms` (romid, platform, models). src/platform/qt/library/LibraryController.cpp: a game's file is its root,
//   `/` and its path. mLibraryLoadDirectory makes an archive in a folder a root of its own, and
//   src/platform/qt/CoreManager.cpp, CoreManager::loadGame, starts the first game in an archive given as the file.
// - include/mgba/core/core.h: platform 0 is the Game Boy Advance and 1 the Game Boy; src/gb/gb.c, GBValidModels, and
//   include/mgba/gb/interface.h: `models` has GB_MODEL_CGB (0x80) for a game made for the Game Boy Color.
// - src/feature/commandline.c: `-f` (`--fullscreen`) starts full screen, and the file after the options is the game
//   (Window::argumentsPassed loads it). mGBA quits when its window is closed.
// - src/platform/qt/utils.cpp, romFilters: the file types of each platform.
// - src/platform/windows/setup/setup.iss.in: the installer's name is "mGBA" and it installs mGBA.exe (and
//   mgba-sdl.exe, a second front end without the library, which Lamplit doesn't start).
// - Scoop: the "mgba" and "mgba-dev" manifests of https://github.com/ScoopInstaller/Games; WinGet: JeffreyPfau.mGBA
//   (https://github.com/microsoft/winget-pkgs, manifests/j/JeffreyPfau/mGBA). Its archives unpack to mGBA-<version>.

use super::{ArtKey, Install, Profile, Rom, args, extension, resolve};
use crate::error::Result;
use crate::files::{folder_key, on_a_drive};
use crate::stores::read;
use crate::stores::sqlite::Db;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub static PROFILE: Profile = Profile {
    key: "mgba",
    name: "mGBA",
    exes: &["mgba.exe"],
    listed_as: &["mgba"],
    folders: &["mgba", "mgba-dev", "jeffreypfau.mgba"],
    games,
    args: start,
    platform,
};

const GBA: &str = "Game Boy Advance";
const GB: &str = "Game Boy";
const GBC: &str = "Game Boy Color";

/// `-f "<rom>"`.
fn start(_: &Install, rom: &Rom) -> String {
    args::join(&["-f", &rom.path.to_string_lossy()])
}

/// romFilters' types, apart from `.rom` and `.bin`, which both platforms take.
fn platform(path: &Path) -> Option<&'static str> {
    match extension(path)?.as_str() {
        "gba" | "agb" | "mb" => Some(GBA),
        "gb" | "sgb" => Some(GB),
        "gbc" => Some(GBC),
        _ => None,
    }
}

fn games(install: &Install) -> Result<Vec<Rom>> {
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    games_with(install, appdata.as_deref())
}

/// The games in mGBA's library, with `appdata` as %APPDATA%.
fn games_with(install: &Install, appdata: Option<&Path>) -> Result<Vec<Rom>> {
    // A config folder on a server is never read: Windows would sign in to it with the player's account.
    let Some(config) = config_dir(install.dir(), appdata)?.filter(|c| on_a_drive(c)) else { return Ok(Vec::new()) };
    let Some(db) = Db::open(&config.join("library.sqlite3"))? else { return Ok(Vec::new()) };
    let roots: HashMap<i64, String> =
        db.rows("roots")?.iter().filter_map(|r| Some((r.int("rootid")?, r.text("path")?.to_string()))).collect();
    let kinds: HashMap<i64, (Option<i64>, Option<i64>)> =
        db.rows("roms")?.iter().filter_map(|r| Some((r.int("romid")?, (r.int("platform"), r.int("models"))))).collect();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for row in db.rows("paths")? {
        let (Some(file), Some(root)) = (row.text("path"), row.int("rootid").and_then(|id| roots.get(&id))) else {
            continue;
        };
        let (platform, models) = row.int("romid").and_then(|id| kinds.get(&id)).copied().unwrap_or_default();
        let listed = Path::new(file);
        // An archive is a root of its own; mGBA starts its first game when given the archive.
        let path = if is_archive(Path::new(root)) {
            resolve(install.dir(), root)
        } else {
            resolve(install.dir(), &format!("{root}/{file}"))
        };
        let Some(path) = path.filter(|p| seen.insert(folder_key(p))) else { continue };
        let platform = match (platform, models) {
            (Some(0), _) => Some(GBA),
            (Some(1), Some(m)) if m & 0x80 != 0 => Some(GBC),
            (Some(1), Some(_)) => Some(GB),
            // A library from before mGBA kept the models: the file type says which it is.
            (Some(1), None) => Some(if self::platform(listed) == Some(GBC) { GBC } else { GB }),
            _ => self::platform(listed),
        };
        let title = row.text("customTitle").filter(|t| !t.trim().is_empty()).map(str::to_string);
        let stem = listed.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let mut names = vec![stem];
        names.extend(title.clone().filter(|t| !names.contains(t)));
        out.push(Rom {
            path,
            title,
            platform: platform.map(Into::into),
            art: ArtKey {
                systems: platform.map(|p| vec![format!("Nintendo - {p}")]).unwrap_or_default(),
                names,
                local: None,
            },
            core: None,
        });
    }
    Ok(out)
}

/// The archives mGBA reads (USE_LIBZIP or USE_MINIZIP, USE_LZMA in its builds).
fn is_archive(path: &Path) -> bool {
    matches!(extension(path).as_deref(), Some("zip" | "7z"))
}

/// mGBA's config folder for an exe in `dir`; None when it isn't portable and %APPDATA% is unknown.
fn config_dir(dir: &Path, appdata: Option<&Path>) -> Result<Option<PathBuf>> {
    let ini = dir.join("portable.ini");
    // mGBA opens portable.ini as a file, so a folder of that name isn't the sign. Scoop makes one: its manifest
    // persists portable.ini, which mGBA's archive doesn't hold, and persist_data (Scoop's lib/install.ps1) then
    // creates a folder.
    if read::is_file(&ini)? {
        let text = read::text(&ini)?.unwrap_or_default();
        let custom = ini_value(&text, "portable", "path").and_then(|p| resolve(dir, &p));
        return Ok(Some(custom.unwrap_or_else(|| dir.to_path_buf())));
    }
    Ok(appdata.map(|a| a.join("mGBA")))
}

/// `key` in `[section]` of an INI file as mGBA's Configuration reads them (third-party/inih): `;` and `#` start a
/// comment line.
fn ini_value(text: &str, section: &str, key: &str) -> Option<String> {
    let mut current = String::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with([';', '#']) {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            current = name.trim().to_string();
        } else if let Some((k, v)) = line.split_once('=')
            && current == section
            && k.trim() == key
        {
            return Some(v.trim().to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::tests::{put, scratch};
    use super::*;

    const LIBRARY: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../tests/stores/mgba-library.sqlite3"));

    fn install(dir: &Path) -> Install {
        Install { profile: &PROFILE, exe: put(&dir.join("mGBA.exe"), "MZ") }
    }

    fn library(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("library.sqlite3"), LIBRARY).unwrap();
    }

    fn summary(roms: &[Rom]) -> Vec<(String, Option<&str>, Option<&str>)> {
        roms.iter()
            .map(|r| (r.path.to_string_lossy().into_owned(), r.platform.as_deref(), r.title.as_deref()))
            .collect()
    }

    #[test]
    fn reads_a_portable_mgbas_library() {
        let root = scratch("mgba");
        let mgba = install(&root.join("mGBA-0.10.5-win64"));
        put(&mgba.dir().join("portable.ini"), "");
        library(mgba.dir());
        let roms = games_with(&mgba, None).unwrap();
        assert_eq!(
            summary(&roms),
            [
                (r"D:\ROMs\GBA\Racer (USA).gba".into(), Some(GBA), None),
                (r"D:\ROMs\GBA\Mono\Colour Quest (USA, Europe).gbc".into(), Some(GBC), None),
                (r"D:\ROMs\GBA\Mono\Mono Puzzle (Japan).gb".into(), Some(GB), Some("Mono Puzzle")),
                (r"D:\ROMs\GBA\Mono\Old Scan (USA).gbc".into(), Some(GBC), None),
                (r"D:\ROMs\GBA\Pack (USA).zip".into(), Some(GBA), None),
            ],
            "the path without a folder is left out"
        );
        assert_eq!(roms[0].art.systems, ["Nintendo - Game Boy Advance"]);
        assert_eq!(roms[2].art.names, ["Mono Puzzle (Japan)", "Mono Puzzle"]);
        assert_eq!(roms[4].art.names, ["Inside (USA)"], "the game in the archive names the art");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_installed_mgba_keeps_its_library_in_appdata() {
        let root = scratch("mgba-appdata");
        let mgba = install(&root.join(r"Program Files\mGBA"));
        let appdata = root.join("AppData");
        assert!(games_with(&mgba, Some(&appdata)).unwrap().is_empty(), "no library anywhere: no games");
        library(&appdata.join("mGBA"));
        assert_eq!(games_with(&mgba, Some(&appdata)).unwrap().len(), 5);
        // A folder named portable.ini, as Scoop's persist leaves it, isn't the sign: the library is still in %APPDATA%.
        std::fs::create_dir_all(mgba.dir().join("portable.ini")).unwrap();
        assert_eq!(games_with(&mgba, Some(&appdata)).unwrap().len(), 5);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_portable_mgba_reads_only_its_own_folder() {
        let root = scratch("mgba-layout");
        let mgba = install(&root.join("mGBA"));
        let appdata = root.join("AppData");
        library(&appdata.join("mGBA"));
        // portable.ini makes mGBA keep everything beside it, so the library in %APPDATA% isn't its.
        put(&mgba.dir().join("portable.ini"), "");
        assert!(games_with(&mgba, Some(&appdata)).unwrap().is_empty());
        // `path` in its [portable] section moves the folder, relative to the exe's.
        put(&mgba.dir().join("portable.ini"), "; mGBA\n[portable]\npath=data\n");
        library(&mgba.dir().join("data"));
        assert_eq!(games_with(&mgba, Some(&appdata)).unwrap().len(), 5);
        // A damaged library is an error, so the games of the last scan stay.
        std::fs::write(mgba.dir().join(r"data\library.sqlite3"), b"not a database").unwrap();
        assert!(games_with(&mgba, Some(&appdata)).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn starts_one_game_full_screen_and_knows_its_platforms() {
        let rom = Rom::new(PathBuf::from(r"D:\My ROMs\GBA\Racer (USA).gba"), Some(GBA));
        let line = start(&install(&scratch("mgba-start")), &rom);
        assert_eq!(line, r#"-f "D:\My ROMs\GBA\Racer (USA).gba""#);
        assert_eq!(platform(Path::new(r"D:\ROMs\Racer.GBA")), Some(GBA));
        assert_eq!(platform(Path::new(r"D:\ROMs\Quest.gbc")), Some(GBC));
        assert_eq!(platform(Path::new(r"D:\ROMs\Mono.gb")), Some(GB));
        assert_eq!(platform(Path::new(r"D:\ROMs\Either.bin")), None, "both platforms take .bin");
        assert_eq!(platform(Path::new(r"D:\ROMs\readme.txt")), None);
    }
}
