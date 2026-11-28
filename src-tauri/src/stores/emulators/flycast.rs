// Flycast: its game list is the Dreamcast discs in the content folders the player set (Settings > General > Content
// Location), read with their subfolders.
//
// Sources, Flycast's code (https://github.com/flyinghead/flycast, master on 2026-11-28):
// - core/windows/winmain.cpp, setupPath: on Windows its config folder is the exe's own folder (set_user_config_dir),
//   and core/cfg/cfg.cpp, config::open, reads `emu.cfg` there. So every Windows install keeps it beside the exe.
// - core/cfg/option.cpp: ContentPath is `Dreamcast.ContentPath` in the [config] section (core/cfg/option.h, Option's
//   default section), a list split at `;` whose items may be in double quotes, a doubled quote being one quote
//   (Option::doLoad for a list of strings). core/cfg/ini.cpp, IniFile::load: `[section]` and `entry = value` lines,
//   `;` starts a comment, a value in double quotes is read without them.
// - core/ui/game_scanner.cpp, GameScanner::add_game_directory: the folders are read with their subfolders
//   (hostfs::DirectoryTree), and .cdi, .cue, .chd and .gdi files are Dreamcast discs. Its .zip, .7z, .bin, .lst and
//   .dat files are arcade games, which it tells apart by its own list of arcade games; Lamplit leaves them out.
// - core/cfg/cl.cpp, parseCommandLine: the last file is the game, and `-config section:key=value` sets a value for
//   this run only, which emu.cfg doesn't keep. core/sdl/sdl.cpp reads `fullscreen` in [window] for the window, and
//   closing it ends Flycast (SDL_QUIT, dc_exit).
// - The Windows build is flycast-win64-<version>.zip with flycast.exe: Scoop's "flycast" manifest
//   (https://github.com/ScoopInstaller/Games). It has no installer and no WinGet package.

use super::{ArtKey, Install, Profile, Rom, args, extension, files_in, resolve};
use crate::error::Result;
use crate::stores::read;
use std::path::Path;

pub static PROFILE: Profile = Profile {
    key: "flycast",
    name: "Flycast",
    exes: &["flycast.exe"],
    listed_as: &[],
    folders: &["flycast"],
    games,
    args: start,
    platform,
};

const DISCS: &[&str] = &["cdi", "cue", "chd", "gdi"];

/// `-config window:fullscreen=yes "<rom>"`.
fn start(_: &Install, rom: &Rom) -> String {
    args::join(&["-config", "window:fullscreen=yes", &rom.path.to_string_lossy()])
}

fn platform(path: &Path) -> Option<&'static str> {
    DISCS.contains(&extension(path)?.as_str()).then_some("Dreamcast")
}

fn games(install: &Install) -> Result<Vec<Rom>> {
    let dir = install.dir();
    let Some(text) = read::text(&dir.join("emu.cfg"))? else { return Ok(Vec::new()) };
    let Some(value) = ini_value(&text, "config", "Dreamcast.ContentPath") else { return Ok(Vec::new()) };
    let folders: Vec<_> = path_list(&value).iter().filter_map(|p| resolve(dir, p)).collect();
    Ok(files_in(&folders, true, DISCS)
        .into_iter()
        .map(|path| {
            let mut rom = Rom::new(path, Some("Dreamcast"));
            rom.art =
                ArtKey { systems: vec!["Sega - Dreamcast".into()], names: vec![super::stem(&rom.path)], local: None };
            rom
        })
        .collect())
}

/// `entry` in `[section]` of an INI file, as IniFile::load reads one.
fn ini_value(text: &str, section: &str, entry: &str) -> Option<String> {
    let mut current = "";
    for line in text.lines() {
        let line = line.trim_start();
        if line.starts_with(';') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('[') {
            current = rest.split(']').next().unwrap_or_default();
        } else if let Some((name, value)) = line.split_once('=')
            && current == section
            && name.trim() == entry
        {
            let value = value.strip_prefix(' ').unwrap_or(value).trim_end_matches(['\r', '\n']);
            return Some(match value.strip_prefix('"') {
                Some(quoted) => quoted.rfind('"').map_or(quoted, |end| &quoted[..end]).to_string(),
                None => value.to_string(),
            });
        }
    }
    None
}

/// The paths in a list Option::doSave wrote: split at `;`, an item in double quotes when it holds a `;` or starts
/// with a quote, with its quotes doubled.
fn path_list(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = value;
    while !rest.is_empty() {
        if let Some(quoted) = rest.strip_prefix('"') {
            let mut item = String::new();
            let mut chars = quoted.char_indices().peekable();
            rest = "";
            while let Some((i, c)) = chars.next() {
                if c != '"' {
                    item.push(c);
                } else if chars.next_if(|&(_, n)| n == '"').is_some() {
                    item.push('"');
                } else {
                    rest = quoted[i + 1..].strip_prefix(';').unwrap_or(&quoted[i + 1..]);
                    break;
                }
            }
            out.push(item);
        } else {
            let (item, next) = rest.split_once(';').unwrap_or((rest, ""));
            if !item.is_empty() {
                out.push(item.to_string());
            }
            rest = next;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::tests::{put, scratch};
    use super::*;
    use std::path::PathBuf;

    fn install(dir: &Path) -> Install {
        Install { profile: &PROFILE, exe: put(&dir.join("flycast.exe"), "MZ") }
    }

    #[test]
    fn reads_the_content_folders_beside_flycast() {
        let root = scratch("flycast");
        let fly = install(&root.join("flycast-win64-2.7"));
        assert!(games(&fly).unwrap().is_empty(), "no emu.cfg: no games");
        let dc = root.join("Dreamcast Games");
        let racer = put(&dc.join(r"Racer (USA)\Racer (USA).gdi"), "2\n1 0 4 2352 track01.bin 0\n");
        let quest = put(&dc.join("Quest (Europe).chd"), "x");
        put(&dc.join("Quest (Europe).sav"), "x");
        // An arcade game: Flycast lists it by its own list of arcade games, which Lamplit doesn't have.
        put(&dc.join("arcade.zip"), "PK");
        let odd = put(&root.join(r"Odd;Folder\Puzzle.cdi"), "x");
        let cfg = format!(
            "[config]\nDreamcast.ContentPath = {};\"{}\"\nDreamcast.Language = 1\n\n[window]\nfullscreen = no\n",
            dc.display(),
            root.join("Odd;Folder").display()
        );
        put(&fly.dir().join("emu.cfg"), &cfg);
        let roms = games(&fly).unwrap();
        assert_eq!(roms.iter().map(|r| r.path.clone()).collect::<Vec<_>>(), [quest, racer, odd]);
        assert_eq!(roms[0].platform.as_deref(), Some("Dreamcast"));
        assert_eq!(roms[0].art.systems, ["Sega - Dreamcast"]);
        assert_eq!(roms[0].art.names, ["Quest (Europe)"]);
        // The same key in another section isn't the content folder.
        put(&fly.dir().join("emu.cfg"), &format!("[window]\nDreamcast.ContentPath = {}\n", dc.display()));
        assert!(games(&fly).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn reads_flycasts_lists_of_paths() {
        assert_eq!(path_list(r"D:\DC;E:\More DC"), [r"D:\DC", r"E:\More DC"]);
        assert_eq!(path_list(r#""D:\a;b";E:\c"#), [r"D:\a;b", r"E:\c"]);
        assert_eq!(path_list(r#""""quoted"" start""#), [r#""quoted" start"#]);
        assert_eq!(path_list(""), Vec::<String>::new());
        assert_eq!(ini_value("[config]\nx = \"D:\\Games\"\n", "config", "x").as_deref(), Some(r"D:\Games"));
        assert_eq!(ini_value("[config]\n; x = D:\\Games\n", "config", "x"), None, "a comment");
    }

    #[test]
    fn starts_one_disc_full_screen() {
        let fly = Install { profile: &PROFILE, exe: PathBuf::from(r"C:\Emulators\flycast\flycast.exe") };
        let rom = Rom::new(PathBuf::from(r"D:\My Games\DC\Racer (USA).gdi"), Some("Dreamcast"));
        assert_eq!(start(&fly, &rom), r#"-config window:fullscreen=yes "D:\My Games\DC\Racer (USA).gdi""#);
        assert_eq!(platform(Path::new(r"D:\DC\Racer.CDI")), Some("Dreamcast"));
        assert_eq!(platform(Path::new(r"D:\DC\arcade.zip")), None);
    }
}
