// PCSX2: its game list is the files in the folders the `[GameList]` section of its PCSX2.ini names.
//
// Sources, PCSX2's code (https://github.com/PCSX2/pcsx2, master at e486160 on 2026-11-28; v1.7.4161 for the 1.7
// builds):
// - pcsx2/Pcsx2Config.cpp, EmuFolders::ShouldUsePortableMode and SetDataDirectory: portable when `portable.ini` or
//   `portable.txt` is beside the exe (1.7: `portable.ini`, pcsx2/Frontend/CommonHost.cpp), its data then in the exe's
//   folder, or in the folder `portable.txt` names there (GetPortableModePath); else in Documents\PCSX2. The settings
//   are `inis\PCSX2.ini` in it (pcsx2-qt/QtHost.cpp, InitializeConfig).
// - pcsx2/GameList.cpp, Refresh: `[GameList]` `Paths` and `RecursivePaths`, lists of folders, and `ExcludedPaths`;
//   IsScannableFilename with pcsx2/VMManager.cpp, IsDiscFileName and IsElfFileName: the file types it lists.
// - pcsx2-qt/QtHost.cpp, ParseCommandLineOptions and PrintCommandLineHelp: `-batch` ends PCSX2 when the game shuts
//   down, `-nogui` hides the main window, `-fullscreen`, and `--` before the file. Its stop confirmation
//   (`UI.ConfirmShutdown`, pcsx2-qt/MainWindow.cpp, requestShutdown) has no command-line switch.
// - The exe: `pcsx2-qt.exe` (by 1.7.5245, and in 2.x), before that the Qt builds' `pcsx2-qtx64.exe` and
//   `pcsx2-qtx64-avx2.exe` (common/vsprops/common.props, EXEString; ScoopInstaller's games bucket, pcsx2-dev.json
//   of 2022 and 2023). The installer (PCSX2/pcsx2-installer, "PCSX2 Installer.iss") lists it as "PCSX2".

use super::{Install, Profile, Rom, args, ini};
use crate::error::Result;
use crate::files::{on_a_drive, read_text};
use std::path::{Path, PathBuf};

pub static PROFILE: Profile = Profile {
    key: "pcsx2",
    name: "PCSX2",
    exes: &["pcsx2-qt.exe", "pcsx2-qtx64.exe", "pcsx2-qtx64-avx2.exe"],
    listed_as: &["pcsx2"],
    // Scoop's pcsx2 and pcsx2-dev, WinGet's PCSX2Team.PCSX2, and the 7z's pcsx2-v<version>-windows-x64-Qt folder.
    folders: &["pcsx2", "pcsx2-dev", "pcsx2team.pcsx2"],
    games,
    args: start,
    platform: |path| super::extension(path).filter(|x| EXTENSIONS.contains(&x.as_str())).map(|_| PLATFORM),
};

const EXTENSIONS: &[&str] = &["iso", "bin", "img", "mdf", "gz", "cso", "zso", "chd", "elf"];
const PLATFORM: &str = "PlayStation 2";
/// libretro's name of the system (https://github.com/libretro-thumbnails/Sony_-_PlayStation_2).
const SYSTEM: &str = "Sony - PlayStation 2";

/// `-batch -nogui -fullscreen -- "<rom>"`.
fn start(_: &Install, rom: &Rom) -> String {
    args::join(&["-batch", "-nogui", "-fullscreen", "--", &rom.path.to_string_lossy()])
}

fn games(install: &Install) -> Result<Vec<Rom>> {
    games_with(install, crate::win::captures::documents().ok().as_deref())
}

/// The games, with `documents` as the Documents folder.
fn games_with(install: &Install, documents: Option<&Path>) -> Result<Vec<Rom>> {
    let dir = install.dir();
    let Some(config) = data_root(dir, documents).map(|root| root.join(r"inis\PCSX2.ini")) else {
        return Ok(Vec::new());
    };
    if !on_a_drive(&config) {
        return Ok(Vec::new());
    }
    let Some(text) = crate::stores::read::text(&config)? else { return Ok(Vec::new()) };
    Ok(ini::game_list(&text, dir, EXTENSIONS).into_iter().map(|path| Rom::of(path, PLATFORM, SYSTEM)).collect())
}

/// PCSX2's data folder, for its exe in `dir`.
fn data_root(dir: &Path, documents: Option<&Path>) -> Option<PathBuf> {
    let txt = dir.join("portable.txt");
    if txt.is_file() || dir.join("portable.ini").is_file() {
        let named = read_text(&txt).unwrap_or_default();
        return Some(super::resolve(dir, &named).unwrap_or_else(|| dir.to_path_buf()));
    }
    documents.map(|d| d.join("PCSX2"))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{put, scratch};
    use super::*;

    fn install(dir: &Path) -> Install {
        Install { profile: &PROFILE, exe: put(&dir.join("pcsx2-qt.exe"), "MZ") }
    }

    #[test]
    fn reads_a_portable_pcsx2s_game_list() {
        let root = scratch("pcsx2");
        let emu = root.join("PCSX2 2.8");
        let pcsx2 = install(&emu);
        let games = root.join("PS2 Games");
        let racer = put(&games.join("Racer (USA).iso"), "x");
        let ship = put(&games.join(r"Sub\Ship (Europe).chd"), "x");
        // The negative controls: a file type PCSX2 doesn't list, and an excluded game.
        put(&games.join("Racer (USA).cue"), "x");
        put(&games.join("Hidden (USA).iso"), "x");
        let ini = format!(
            "[UI]\nConfirmShutdown = true\n[GameList]\nRecursivePaths = {g}\nExcludedPaths = {g}\\Hidden (USA).iso\n",
            g = games.display()
        );
        put(&emu.join(r"inis\PCSX2.ini"), &ini);
        assert!(games_with(&pcsx2, None).unwrap().is_empty(), "not portable, and no Documents: no games");
        put(&emu.join("portable.txt"), "");
        let roms = games_with(&pcsx2, None).unwrap();
        assert_eq!(roms.iter().map(|r| r.path.clone()).collect::<Vec<_>>(), [racer.clone(), ship]);
        assert_eq!(roms[0].platform.as_deref(), Some("PlayStation 2"));
        assert_eq!(roms[0].art.systems, ["Sony - PlayStation 2"]);
        assert_eq!(roms[0].art.names, ["Racer (USA)"]);
        assert_eq!(start(&pcsx2, &roms[0]), format!("-batch -nogui -fullscreen -- \"{}\"", racer.display()));
        // portable.txt may name the data folder, inside the exe's folder.
        put(&emu.join("portable.txt"), "data\r\n");
        assert!(games_with(&pcsx2, None).unwrap().is_empty());
        put(&emu.join(r"data\inis\PCSX2.ini"), &ini);
        assert_eq!(games_with(&pcsx2, None).unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_installed_pcsx2_keeps_its_settings_in_documents() {
        let root = scratch("pcsx2-documents");
        let pcsx2 = install(&root.join(r"Program Files\PCSX2"));
        let documents = root.join("Documents");
        let games = root.join("PS2");
        put(&games.join("Racer (USA).iso"), "x");
        put(&games.join(r"Sub\Ship (Europe).chd"), "x");
        put(&documents.join(r"PCSX2\inis\PCSX2.ini"), &format!("[GameList]\nPaths = {}\n", games.display()));
        let roms = games_with(&pcsx2, Some(&documents)).unwrap();
        assert_eq!(roms.len(), 1, "Paths aren't read with their subfolders: {roms:?}");
        // The 1.7 builds' sign, portable.ini, makes it portable, with no PCSX2.ini beside the exe.
        put(&pcsx2.dir().join("portable.ini"), "");
        assert!(games_with(&pcsx2, Some(&documents)).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(root);
    }
}
