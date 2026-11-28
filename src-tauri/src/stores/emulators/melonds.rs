// melonDS: it keeps no game folder or game list, only the last ten games opened (RecentROM in melonDS.toml), which
// is a menu of recent files, not a library. So its games come from Add an emulator, which starts them with its full
// screen command line.
//
// Sources, melonDS's code (https://github.com/melonDS-emu/melonDS, master on 2026-11-28):
// - src/frontend/qt_sdl/Config.cpp: the keys melonDS keeps (LastROMFolder, RecentROM), none of them a game folder.
// - src/frontend/qt_sdl/CLI.cpp, ManageArgs: `-f` (`--fullscreen`), and the first file after the options is the DS
//   game, which it boots ("-b auto" boots when a game is given); main.cpp loads it and then goes full screen. melonDS
//   quits when its window is closed (Window.cpp, MainWindow::closeEvent, ends the emulator's instance).
// - src/frontend/qt_sdl/Window.cpp: NdsRomExtensions, the DS game types.
// - The Windows builds hold melonDS.exe: Scoop's "melonds" manifest (https://github.com/ScoopInstaller/Games) and
//   WinGet's melonDS.melonDS (https://github.com/microsoft/winget-pkgs, manifests/m/melonDS/melonDS), both from its
//   archive melonDS-<version>-windows-<arch>.zip. It has no installer.

use super::{Install, Profile, Rom, args, extension};
use std::path::Path;

pub static PROFILE: Profile = Profile {
    key: "melonds",
    name: "melonDS",
    exes: &["melonds.exe"],
    listed_as: &[],
    folders: &["melonds", "melonds.melonds"],
    games: |_| Ok(Vec::new()),
    args: start,
    platform,
};

/// `-f "<rom>"`.
fn start(_: &Install, rom: &Rom) -> String {
    args::join(&["-f", &rom.path.to_string_lossy()])
}

fn platform(path: &Path) -> Option<&'static str> {
    matches!(extension(path)?.as_str(), "nds" | "srl" | "dsi" | "ids").then_some("Nintendo DS")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn starts_one_ds_game_full_screen() {
        let install = Install { profile: &PROFILE, exe: PathBuf::from(r"C:\Emulators\melonDS\melonDS.exe") };
        let rom = Rom::new(PathBuf::from(r"D:\My ROMs\DS\Racer (Europe).nds"), Some("Nintendo DS"));
        assert_eq!(start(&install, &rom), r#"-f "D:\My ROMs\DS\Racer (Europe).nds""#);
        assert!((PROFILE.games)(&install).unwrap().is_empty(), "melonDS keeps no game list");
        assert_eq!(platform(Path::new(r"D:\ROMs\Racer.NDS")), Some("Nintendo DS"));
        assert_eq!(platform(Path::new(r"D:\ROMs\Shop.dsi")), Some("Nintendo DS"));
        // A GBA game goes in melonDS's second slot, not the first: it isn't a game of its own here.
        assert_eq!(platform(Path::new(r"D:\ROMs\Racer.gba")), None);
        assert_eq!(platform(Path::new(r"D:\ROMs\melonDS.toml")), None);
    }
}
