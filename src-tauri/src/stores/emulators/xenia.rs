// Xenia Canary: it keeps no game folder. Its recent.toml lists the games played last (10 unless the player set
// `recent_titles_entry_amount`), each with its title and path; those are its games here, and the others come from
// Add an emulator.
//
// Sources, Xenia Canary's code (https://github.com/xenia-canary/xenia-canary, canary_experimental on 2026-11-28):
// - src/xenia/app/xenia_main.cc: the storage root is the exe's folder when the `portable` option is on (its default
//   on Windows) or portable.txt is beside the exe, else Documents\Xenia (Documents being Windows' known folder,
//   src/xenia/base/filesystem_win.cc, GetUserFolder). Older builds had `portable` off on Windows.
//   src/xenia/config.cc, SetupConfig: xenia-canary.config.toml is saved into the storage root at every start, so it
//   is beside the exe of a build that keeps its files there.
// - src/xenia/app/emulator_window.cc, LoadRecentlyLaunchedTitles and AddRecentlyLaunchedTitle: recent.toml in the
//   storage root, a table per game ("0", "1", ...) with `title_name`, `path` and `last_run_time`, the newest first.
//   FileOpen: it opens .iso, .xex and .zar files, and other files (packages have no extension).
// - xenia_main.cc: the positional option `target` is the game to start; emulator_window.cc: `fullscreen` starts it
//   full screen. It is a bool option: `--fullscreen` alone is true and leaves the next argument alone
//   (checked_parse_arg in include/cxxopts.hpp of the cxxopts Xenia builds,
//   https://github.com/jarro2783/cxxopts/tree/f029892dab60526184ee42ae63a7f6d19a6b0e49).
//   EmulatorWindowListener::OnClosing: closing its window quits Xenia.
// - Installs: xenia_canary_windows.zip, xenia_canary.exe with no installer
//   (https://github.com/xenia-canary/xenia-canary-releases/releases). Scoop's games bucket: xenia-canary.json
//   (https://github.com/ScoopInstaller/Games/tree/master/bucket). WinGet: Xenia.XeniaCanary
//   (https://github.com/microsoft/winget-pkgs/tree/master/manifests/x/Xenia/XeniaCanary).

use super::{ArtKey, Install, Profile, Rom, args, resolve};
use crate::error::Result;
use crate::stores::read;
use std::path::{Path, PathBuf};

pub static PROFILE: Profile = Profile {
    key: "xenia",
    name: "Xenia Canary",
    exes: &["xenia_canary.exe"],
    listed_as: &[],
    folders: &["xenia-canary", "xenia.xeniacanary", "xenia"],
    games,
    args: start,
    platform,
};

const PLATFORM: &str = "Xbox 360";
/// libretro's thumbnails for the Xbox 360 (https://github.com/libretro-thumbnails/Microsoft_-_Xbox_360).
const SYSTEM: &str = "Microsoft - Xbox 360";

/// `--fullscreen "<game>"`.
fn start(_: &Install, rom: &Rom) -> String {
    args::join(&["--fullscreen", &rom.path.to_string_lossy()])
}

fn platform(path: &Path) -> Option<&'static str> {
    super::extension(path).filter(|x| matches!(x.as_str(), "iso" | "xex" | "zar")).map(|_| PLATFORM)
}

fn games(install: &Install) -> Result<Vec<Rom>> {
    let documents = crate::win::captures::documents().ok();
    games_with(install, documents.as_deref())
}

/// The games, with `documents` as Windows' Documents folder.
fn games_with(install: &Install, documents: Option<&Path>) -> Result<Vec<Rom>> {
    let dir = install.dir();
    let beside = dir.join("portable.txt").is_file() || dir.join("xenia-canary.config.toml").is_file();
    let root = if beside { Some(dir.to_path_buf()) } else { documents.map(|d| d.join("Xenia")) };
    let Some(text) = root.map(|r| read::text(&r.join("recent.toml"))).transpose()?.flatten() else {
        return Ok(Vec::new());
    };
    let Ok(table) = toml::from_str::<toml::Table>(&text) else {
        log::warn!("discovery xenia: its recent.toml isn't TOML");
        return Ok(Vec::new());
    };
    let mut entries: Vec<(u32, &toml::Table)> =
        table.iter().filter_map(|(n, e)| Some((n.parse().ok()?, e.as_table()?))).collect();
    entries.sort_by_key(|(n, _)| *n);
    Ok(entries
        .into_iter()
        .filter_map(|(_, e)| {
            let path = resolve(dir, e.get("path")?.as_str()?)?;
            let title = e.get("title_name").and_then(|t| t.as_str()).filter(|t| !t.is_empty()).map(String::from);
            Some(rom(path, title))
        })
        .collect())
}

fn rom(path: PathBuf, title: Option<String>) -> Rom {
    let file = super::stem(&path);
    let mut names = vec![file.clone()];
    if let Some(t) = title.as_ref().filter(|t| **t != file) {
        names.push(t.clone());
    }
    Rom { title, art: ArtKey { systems: vec![SYSTEM.into()], names, local: None }, ..Rom::new(path, Some(PLATFORM)) }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{put, scratch};
    use super::*;
    use std::fmt::Write;

    fn install(dir: &Path) -> Install {
        Install { profile: &PROFILE, exe: put(&dir.join("xenia_canary.exe"), "MZ") }
    }

    /// recent.toml as Xenia writes it (AddRecentlyLaunchedTitle).
    fn recent(entries: &[(&str, &Path)]) -> String {
        entries.iter().enumerate().fold(String::new(), |mut out, (i, (title, path))| {
            let path = path.display().to_string().replace('\\', "\\\\");
            let _ = write!(out, "[{i}]\nlast_run_time = 17000000{i}\npath = \"{path}\"\ntitle_name = \"{title}\"\n\n");
            out
        })
    }

    #[test]
    fn reads_a_portable_xenias_recent_games() {
        let root = scratch("xenia");
        let xenia = install(&root.join("xenia_canary_windows"));
        let halo = put(&root.join(r"X360 Games\Halo 3 (USA).iso"), "x");
        let arcade = put(&root.join(r"X360 Games\Arcade\584108A9\000D0000\ABCDEF"), "x");
        put(&xenia.dir().join("xenia-canary.config.toml"), "[General]\n");
        let mut text = recent(&[("Halo 3", &halo), ("", &arcade)]);
        // The negative controls: an entry that isn't a game's table, and Documents\Xenia's list.
        text.push_str("[other]\npath = \"D:\\\\x.iso\"\n");
        put(&xenia.dir().join("recent.toml"), &text);
        put(&root.join(r"Documents\Xenia\recent.toml"), &recent(&[("Elsewhere", &root.join("y.iso"))]));
        let roms = games_with(&xenia, Some(&root.join("Documents"))).unwrap();
        let found: Vec<(PathBuf, Option<&str>)> = roms.iter().map(|r| (r.path.clone(), r.title.as_deref())).collect();
        assert_eq!(found, [(halo.clone(), Some("Halo 3")), (arcade, None)]);
        assert_eq!(
            roms[0].art,
            ArtKey {
                systems: vec!["Microsoft - Xbox 360".into()],
                names: vec!["Halo 3 (USA)".into(), "Halo 3".into()],
                local: None
            }
        );
        assert_eq!(roms[0].platform.as_deref(), Some("Xbox 360"));
        assert_eq!(start(&xenia, &roms[0]), format!("--fullscreen \"{}\"", halo.display()));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_older_xenia_keeps_its_files_in_documents() {
        let root = scratch("xenia-documents");
        let xenia = install(&root.join("Xenia Canary"));
        let documents = root.join("Documents");
        assert!(games_with(&xenia, Some(&documents)).unwrap().is_empty(), "no recent.toml anywhere: no games");
        let game = put(&root.join(r"Games\Racer.xex"), "x");
        put(&documents.join(r"Xenia\recent.toml"), &recent(&[("Racer", &game)]));
        // A recent.toml beside the exe without the sign that the exe keeps its files there is a stale one.
        put(&xenia.dir().join("recent.toml"), &recent(&[("Stale", &root.join("stale.iso"))]));
        let roms = games_with(&xenia, Some(&documents)).unwrap();
        assert_eq!(roms.iter().map(|r| r.path.clone()).collect::<Vec<_>>(), [game]);
        // portable.txt beside the exe: its own list.
        put(&xenia.dir().join("portable.txt"), "");
        let roms = games_with(&xenia, Some(&documents)).unwrap();
        assert_eq!(roms.iter().map(|r| r.title.clone()).collect::<Vec<_>>(), [Some("Stale".into())]);
        assert!(games_with(&xenia, None).is_ok());
        assert_eq!(platform(Path::new(r"D:\X360\Racer.ZAR")), Some("Xbox 360"));
        assert_eq!(platform(Path::new(r"D:\X360\Racer.wux")), None);
        let _ = std::fs::remove_dir_all(root);
    }
}
