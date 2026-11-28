// PPSSPP: it keeps no list of game folders. Its main screen shows the games played lately, the folder last browsed,
// the folders the player pinned, and the games installed on its memory stick, so Lamplit lists the same.
//
// Sources, PPSSPP's code (https://github.com/hrydgard/ppsspp, master at faf4d0e on 2026-11-28, and the v1.20.4
// release where it differs):
// - Windows/main.cpp, InitMemstickDirectory: installed when `installed.txt` is beside the exe (ppsspp.iss writes it),
//   the memory stick then being the folder its first line names, else Documents\PPSSPP; portable otherwise, the
//   memory stick being `memstick` beside the exe. When that folder can't be made, Documents\PPSSPP.
// - Core/Util/PathUtil.cpp, GetPSPFolderOf and GetSysDirectory: the settings are `PSP\SYSTEM\ppsspp.ini` on the
//   memory stick (or `SYSTEM\ppsspp.ini` in a memory stick folder named PSP), the installed games `PSP\GAME`.
// - Core/Config.cpp: `[General]` `CurrentDirectory` (the Games tab's folder), `[PinnedPaths]` `Path<n>`; and
//   Core/Util/RecentFiles.cpp: `[Recent]` `FileName<n>`. Common/Data/Format/IniFile.cpp, ParseLineValue: a `#` starts
//   a comment unless the value is in quotes, and `\#` is a `#` of the value.
// - UI/GameBrowser.cpp, GameBrowser::Refresh (v1.20.4): a folder lists its files of types
//   `iso:cso:chd:pbp:elf:prx:ppdmp`, not its subfolders' (master adds PlayStation discs), and a subfolder holding
//   EBOOT.PBP or PSP_GAME\SYSDIR is a game of its own; Core/Loaders.cpp, ResolvePBPDirectory: a recent EBOOT.PBP is
//   its folder's game, which PPSSPP starts as a folder (Identify_File).
// - UI/NativeApp.cpp, NativeInit (v1.20.4; Core/CmdLine.cpp in master): `--fullscreen`; `--pause-menu-exit` makes
//   the pause menu's Exit quit PPSSPP, and in master also a game that ends (UI/EmuScreen.cpp, leaveGame); the file
//   last. Closing its window quits PPSSPP (Windows/MainWindow.cpp, WM_CLOSE), asking first only after long unsaved
//   play (UI/PauseScreen.cpp, GetConfirmExitMessage), which no command-line switch turns off.
// - The exes: ppsspp.iss, and ScoopInstaller's games bucket (ppsspp.json) for the ARM64 build. ppsspp.iss lists it
//   as "PPSSPP".

use super::{Install, Profile, Rom, args, files_in, ini, resolve};
use crate::error::Result;
use crate::files::{file_name, folder_key, on_a_drive, read_text, subdirs};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub static PROFILE: Profile = Profile {
    key: "ppsspp",
    name: "PPSSPP",
    exes: &["ppssppwindows64.exe", "ppssppwindows.exe", "ppssppwindowsarm64.exe"],
    listed_as: &["ppsspp"],
    // Scoop's ppsspp and ppsspp-dev, WinGet's PPSSPPTeam.PPSSPP, and the zip's ppsspp_win folder.
    folders: &["ppsspp", "ppsspp-dev", "ppssppteam.ppsspp"],
    games,
    args: start,
    platform: |path| super::extension(path).filter(|x| EXTENSIONS.contains(&x.as_str())).map(|_| PLATFORM),
};

const EXTENSIONS: &[&str] = &["iso", "cso", "chd", "pbp", "elf", "prx", "ppdmp"];
const PLATFORM: &str = "PSP";
/// libretro's name of the system (https://github.com/libretro-thumbnails/Sony_-_PlayStation_Portable).
const SYSTEM: &str = "Sony - PlayStation Portable";

/// `--fullscreen --pause-menu-exit "<rom>"`.
fn start(_: &Install, rom: &Rom) -> String {
    args::join(&["--fullscreen", "--pause-menu-exit", &rom.path.to_string_lossy()])
}

fn games(install: &Install) -> Result<Vec<Rom>> {
    games_with(install, crate::win::captures::documents().ok().as_deref())
}

/// The games, with `documents` as the Documents folder.
fn games_with(install: &Install, documents: Option<&Path>) -> Result<Vec<Rom>> {
    let dir = install.dir();
    let Some(stick) = memstick(dir, documents) else { return Ok(Vec::new()) };
    let psp = if file_name(&stick).eq_ignore_ascii_case("PSP") { stick } else { stick.join("PSP") };
    let config = psp.join(r"SYSTEM\ppsspp.ini");
    if !on_a_drive(&config) {
        return Ok(Vec::new());
    }
    let Some(text) = crate::stores::read::text(&config)? else { return Ok(Vec::new()) };
    let path = |raw: &str| resolve(dir, &unescape(raw));
    let recent = ini::section(&text, "Recent")
        .into_iter()
        .filter(|(k, _)| k.get(..8).is_some_and(|p| p.eq_ignore_ascii_case("FileName")))
        .filter_map(|(_, v)| path(v))
        .map(game_of);
    let folders = ini::value(&text, "General", "CurrentDirectory")
        .into_iter()
        .chain(ini::section(&text, "PinnedPaths").into_iter().map(|(_, v)| v))
        .filter_map(path)
        .chain([psp.join("GAME")]);
    let mut seen = HashSet::new();
    Ok(recent
        .chain(folders.flat_map(|f| browse(&f)))
        .filter(|p| seen.insert(folder_key(p)))
        .map(|p| Rom::of(p, PLATFORM, SYSTEM))
        .collect())
}

/// The memory stick folder, for PPSSPP's exe in `dir`.
fn memstick(dir: &Path, documents: Option<&Path>) -> Option<PathBuf> {
    let fallback = documents.map(|d| d.join("PPSSPP"));
    let installed = dir.join("installed.txt");
    let chosen = if installed.is_file() {
        let text = read_text(&installed).unwrap_or_default();
        match resolve(dir, text.lines().next().unwrap_or_default()) {
            Some(named) => named,
            None => return fallback,
        }
    } else {
        dir.join("memstick")
    };
    if chosen.is_dir() { Some(chosen) } else { fallback }
}

/// A recent EBOOT.PBP stands for its folder's game.
fn game_of(path: PathBuf) -> PathBuf {
    if file_name(&path).eq_ignore_ascii_case("EBOOT.PBP")
        && let Some(dir) = path.parent()
    {
        return dir.to_path_buf();
    }
    path
}

/// The games in a folder as PPSSPP's game browser shows them.
fn browse(folder: &Path) -> Vec<PathBuf> {
    let mut out = files_in(&[folder.to_path_buf()], false, EXTENSIONS);
    if on_a_drive(folder) {
        out.extend(
            subdirs(folder)
                .into_iter()
                .filter(|d| d.join("EBOOT.PBP").is_file() || d.join(r"PSP_GAME\SYSDIR").exists()),
        );
    }
    out
}

/// A value of ppsspp.ini as PPSSPP reads it.
fn unescape(raw: &str) -> String {
    if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
        return raw.into();
    }
    let mut out = String::new();
    let mut rest = raw;
    while let Some(at) = rest.find('#') {
        let Some(kept) = rest[..at].strip_suffix('\\') else {
            out.push_str(&rest[..at]);
            return out.trim().into();
        };
        out.push_str(kept);
        out.push('#');
        rest = &rest[at + 1..];
    }
    out.push_str(rest);
    out.trim().into()
}

#[cfg(test)]
mod tests {
    use super::super::tests::{put, scratch};
    use super::*;

    fn install(dir: &Path) -> Install {
        Install { profile: &PROFILE, exe: put(&dir.join("PPSSPPWindows64.exe"), "MZ") }
    }

    fn names(roms: &[Rom]) -> Vec<String> {
        roms.iter().map(|r| file_name(&r.path)).collect()
    }

    #[test]
    fn reads_a_portable_ppsspps_recent_games_folders_and_memory_stick() {
        let root = scratch("ppsspp");
        let emu = root.join("ppsspp_win");
        let ppsspp = install(&emu);
        let psp = emu.join(r"memstick\PSP");
        let games = root.join("PSP Games");
        put(&games.join("Racer (USA).iso"), "x");
        put(&games.join(r"Folder Game\PSP_GAME\SYSDIR\EBOOT.BIN"), "x");
        put(&root.join(r"Pinned\Ship (Europe).cso"), "x");
        put(&root.join(r"Elsewhere\Game #1.chd"), "x");
        put(&psp.join(r"GAME\Homebrew\EBOOT.PBP"), "\0PBP");
        // The negative controls: a save folder, a file type PPSSPP doesn't list, and a game one folder down.
        put(&games.join(r"Saves\PARAM.SFO"), "x");
        put(&games.join("readme.txt"), "x");
        put(&games.join(r"Deeper\Hidden (USA).iso"), "x");
        let slashes = |p: &Path| p.display().to_string().replace('\\', "/");
        let ini = format!(
            "[General]\nCurrentDirectory = {}\n[Recent]\nMaxRecent = 60\nFileName0 = {}/Game \\#1.chd # last played\n\
             FileName1 = {}\n[PinnedPaths]\nPath0 = {}\n",
            slashes(&games),
            slashes(&root.join("Elsewhere")),
            slashes(&psp.join(r"GAME\Homebrew\EBOOT.PBP")),
            slashes(&root.join("Pinned")),
        );
        put(&psp.join(r"SYSTEM\ppsspp.ini"), &ini);
        let roms = games_with(&ppsspp, None).unwrap();
        assert_eq!(
            names(&roms),
            ["Game #1.chd", "Homebrew", "Racer (USA).iso", "Folder Game", "Ship (Europe).cso"],
            "the recent games first, the homebrew once"
        );
        assert_eq!(roms[0].path, root.join(r"Elsewhere\Game #1.chd"));
        assert_eq!(roms[1].path, psp.join(r"GAME\Homebrew"));
        assert_eq!(roms[2].platform.as_deref(), Some("PSP"));
        assert_eq!(roms[2].art.systems, ["Sony - PlayStation Portable"]);
        assert_eq!(roms[3].art.names, ["Folder Game"]);
        assert_eq!(start(&ppsspp, &roms[2]), format!("--fullscreen --pause-menu-exit \"{}\"", roms[2].path.display()));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_installed_ppsspp_keeps_its_memory_stick_where_installed_txt_says() {
        let root = scratch("ppsspp-installed");
        let ppsspp = install(&root.join(r"Program Files\PPSSPP"));
        let documents = root.join("Documents");
        let ini = |games: &Path| format!("[General]\nCurrentDirectory = {}\n", games.display());
        put(&root.join(r"In Documents\One.iso"), "x");
        put(&root.join(r"On Stick\Two.iso"), "x");
        put(&documents.join(r"PPSSPP\PSP\SYSTEM\ppsspp.ini"), &ini(&root.join("In Documents")));
        let stick = root.join(r"Stick\PSP");
        put(&stick.join(r"SYSTEM\ppsspp.ini"), &ini(&root.join("On Stick")));
        // No installed.txt and no memstick beside the exe: Documents.
        assert_eq!(names(&games_with(&ppsspp, Some(&documents)).unwrap()), ["One.iso"]);
        // installed.txt naming nothing: Documents.
        put(&ppsspp.dir().join("installed.txt"), "");
        assert_eq!(names(&games_with(&ppsspp, Some(&documents)).unwrap()), ["One.iso"]);
        // installed.txt naming a memory stick folder called PSP: its SYSTEM\ppsspp.ini.
        put(&ppsspp.dir().join("installed.txt"), &format!("\u{feff}{}\n", stick.display()));
        assert_eq!(names(&games_with(&ppsspp, Some(&documents)).unwrap()), ["Two.iso"]);
        assert_eq!(games_with(&ppsspp, None).unwrap().len(), 1, "a folder that is there needs no Documents");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn reads_ppsspps_comments_and_escaped_hashes() {
        assert_eq!(unescape(r"D:/PSP/Game \#1.iso # a comment"), "D:/PSP/Game #1.iso");
        assert_eq!(unescape("\"D:/PSP/Game #2.iso\""), "\"D:/PSP/Game #2.iso\"");
        assert_eq!(unescape("D:/PSP/Plain.iso"), "D:/PSP/Plain.iso");
        assert_ne!(unescape(r"D:/PSP/Game \#1.iso"), r"D:/PSP/Game \#1.iso", "the escape is taken out");
    }
}
