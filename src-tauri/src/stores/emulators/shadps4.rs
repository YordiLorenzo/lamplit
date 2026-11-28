// shadPS4: its games are the game folders in the game install folders the player set, each a folder with
// sce_sys\param.sfo and eboot.bin, named by the TITLE in its param.sfo. Two official programs start them: shadPS4.exe,
// the emulator, and shadPS4QtLauncher.exe, its launcher, which keeps the same config and starts the emulator.
//
// Sources: shadPS4's code (https://github.com/shadps4-emu/shadPS4, main on 2026-11-28) and its launcher's
// (https://github.com/shadps4-emu/shadps4-qtlauncher, main on 2026-11-28):
// - src/common/path_util.cpp, UserPaths: the user folder is `user` in the working folder when it is there (the
//   portable one; Lamplit starts both in their own folder), else %APPDATA%\shadPS4. The launcher's
//   src/common/path_util.cpp is the same.
// - src/core/emulator_settings.cpp, EmulatorSettingsImpl::Load: `config.json` in the user folder;
//   src/core/emulator_settings.h: General.install_dirs, a list of {path, enabled}, and GetGameInstallDirs keeps the
//   enabled ones. Builds before 0.15.1 kept config.toml instead, which today's builds offer to move over; Lamplit
//   reads config.json only.
// - The launcher's src/qt_gui/game_info.cpp, ScanDirectoryRecursively: a game is a folder with sce_sys/param.sfo
//   and eboot.bin, looked for 5 folders deep; folders ending in -UPDATE or -patch are updates, and .zar archives
//   (games packed in one file) are left out here, as Lamplit can't read their param.sfo. The title is TITLE in the
//   game's param.sfo (src/qt_gui/game_info.h, readGameInfo), read as vita3k.rs reads one.
// - src/main.cpp: `-g` (`--game`) is the game's folder or eboot.bin (src/emulator.cpp, Emulator::Run, adds eboot.bin
//   to a folder), `-f true` (`--fullscreen`) starts full screen, and shadPS4 ends when the game's window closes
//   (Emulator::Run, quick_exit after the window loop).
// - The launcher's src/main.cpp: `-d` uses the emulator version chosen in it, `-g` the game, and the arguments after
//   `--` go to the emulator; given a game without --show-gui, it quits when the game closes (StopProgram).
// - The emulator's Windows build is shadps4-win64-sdl-<version>.zip with shadPS4.exe: WinGet's shadps4-emu.shadPS4
//   (https://github.com/microsoft/winget-pkgs, manifests/s/shadps4-emu/shadPS4). The launcher's is
//   shadPS4QtLauncher-win64-qt-<version>.zip: Scoop's "shadps4" manifest (https://github.com/ScoopInstaller/Games).
//   Neither has an installer.

use super::vita3k::{param_sfo, title};
use super::{ArtKey, Install, Profile, Rom, args};
use crate::error::{Error, Result};
use crate::files::{file_name, on_a_drive, subdirs};
use crate::stores::read;
use std::path::{Path, PathBuf};

pub static PROFILE: Profile = Profile {
    key: "shadps4",
    name: "shadPS4",
    exes: &["shadps4.exe", "shadps4qtlauncher.exe"],
    listed_as: &[],
    folders: &["shadps4", "shadps4-emu.shadps4"],
    games,
    args: start,
    platform,
};

/// The emulator: `-f true -g "<game>"`. The launcher: `-d -g "<game>" -- -f true`.
fn start(install: &Install, rom: &Rom) -> String {
    let game = rom.path.to_string_lossy();
    if file_name(&install.exe).eq_ignore_ascii_case("shadps4qtlauncher.exe") {
        return args::join(&["-d", "-g", &game, "--", "-f", "true"]);
    }
    args::join(&["-f", "true", "-g", &game])
}

/// A game's eboot.bin, which Add an emulator may list.
fn platform(path: &Path) -> Option<&'static str> {
    file_name(path).eq_ignore_ascii_case("eboot.bin").then_some("PlayStation 4")
}

fn games(install: &Install) -> Result<Vec<Rom>> {
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    games_with(install, appdata.as_deref())
}

/// The games in its game install folders, with `appdata` as %APPDATA%.
fn games_with(install: &Install, appdata: Option<&Path>) -> Result<Vec<Rom>> {
    let portable = install.dir().join("user");
    let user = if read::is_dir(&portable)? {
        portable
    } else {
        let Some(appdata) = appdata else { return Ok(Vec::new()) };
        appdata.join("shadPS4")
    };
    let file = user.join("config.json");
    let Some(text) = read::text(&file)? else { return Ok(Vec::new()) };
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| Error::Internal(format!("{}: {e}", file.display())))?;
    let mut folders = Vec::new();
    for dir in json["General"]["install_dirs"].as_array().into_iter().flatten() {
        if dir["enabled"].as_bool() == Some(true)
            && let Some(path) = dir["path"].as_str().and_then(|p| super::resolve(install.dir(), p))
        {
            folders.push(path);
        }
    }
    let mut out = Vec::new();
    for folder in folders.iter().filter(|f| on_a_drive(f)) {
        scan(folder, 0, &mut out)?;
    }
    Ok(out)
}

/// The game folders in `dir` and in its folders, 5 deep, as ScanDirectoryRecursively finds them.
fn scan(dir: &Path, depth: usize, out: &mut Vec<Rom>) -> Result<()> {
    if depth >= 5 {
        return Ok(());
    }
    for entry in subdirs(dir) {
        let name = file_name(&entry);
        if name.ends_with("-UPDATE") || name.ends_with("-patch") {
            continue;
        }
        let sfo = entry.join(r"sce_sys\param.sfo");
        if !(sfo.is_file() && entry.join("eboot.bin").is_file()) {
            scan(&entry, depth + 1, out)?;
            continue;
        }
        let title = read::bytes(&sfo)?.and_then(|b| param_sfo(&b)).and_then(|s| title(&s, "TITLE"));
        out.push(Rom {
            art: ArtKey {
                systems: vec!["Sony - PlayStation 4".into()],
                names: vec![title.clone().unwrap_or(name)],
                local: None,
            },
            path: entry,
            title,
            platform: Some("PlayStation 4".into()),
            core: None,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::{put, scratch};
    use super::super::vita3k::tests::sfo;
    use super::*;

    fn install(dir: &Path, exe: &str) -> Install {
        Install { profile: &PROFILE, exe: put(&dir.join(exe), "MZ") }
    }

    fn game(dir: &Path, title: &str) -> PathBuf {
        let bytes = sfo(&[("APP_TYPE", "1"), ("CATEGORY", "gd"), ("TITLE", title), ("TITLE_ID", "CUSA00001")]);
        std::fs::create_dir_all(dir.join("sce_sys")).unwrap();
        std::fs::write(dir.join(r"sce_sys\param.sfo"), bytes).unwrap();
        put(&dir.join("eboot.bin"), "ELF");
        dir.to_path_buf()
    }

    /// A config.json with `dirs` as its install folders, each with whether it is on.
    fn config(dirs: &[(&Path, bool)]) -> String {
        let list: Vec<_> = dirs.iter().map(|(p, on)| serde_json::json!({ "path": p, "enabled": on })).collect();
        let general = serde_json::json!({ "install_dirs": list, "show_splash": false });
        serde_json::json!({ "General": general, "GPU": { "full_screen": false } }).to_string()
    }

    #[test]
    fn reads_a_portable_shadps4s_game_folders() {
        let root = scratch("shadps4");
        let shad = install(&root.join("shadps4-win64-sdl-0.21.0"), "shadPS4.exe");
        let games_dir = root.join("PS4 Games");
        let racer = game(&games_dir.join("CUSA00001"), "Racer 4");
        game(&games_dir.join("CUSA00001-UPDATE"), "Racer 4 update");
        let deep = game(&games_dir.join(r"Sorted\Puzzles\CUSA00002"), "Puzzle");
        put(&games_dir.join(r"CUSA00003\eboot.bin"), "ELF");
        let off = root.join("Off");
        game(&off.join("CUSA00004"), "Switched off");
        put(&shad.dir().join(r"user\config.json"), &config(&[(&games_dir, true), (&off, false)]));
        let roms = games_with(&shad, None).unwrap();
        assert_eq!(
            roms.iter().map(|r| (r.path.clone(), r.title.as_deref())).collect::<Vec<_>>(),
            [(racer, Some("Racer 4")), (deep, Some("Puzzle"))],
            "an update, a folder without param.sfo and a switched-off folder are left out"
        );
        assert_eq!(roms[0].platform.as_deref(), Some("PlayStation 4"));
        assert_eq!(roms[0].art.systems, ["Sony - PlayStation 4"]);
        assert_eq!(roms[0].art.names, ["Racer 4"]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_installed_shadps4_keeps_its_config_in_appdata() {
        let root = scratch("shadps4-appdata");
        let launcher = install(&root.join("shadPS4QtLauncher"), "shadPS4QtLauncher.exe");
        let appdata = root.join("AppData");
        assert!(games_with(&launcher, Some(&appdata)).unwrap().is_empty(), "no config.json: no games");
        let games_dir = root.join("PS4");
        game(&games_dir.join("CUSA00001"), "Racer 4");
        // The config.toml of builds before 0.15.1 isn't read.
        put(&appdata.join(r"shadPS4\config.toml"), &format!("[GUI]\ninstallDirs = ['{}']\n", games_dir.display()));
        assert!(games_with(&launcher, Some(&appdata)).unwrap().is_empty());
        put(&appdata.join(r"shadPS4\config.json"), &config(&[(&games_dir, true)]));
        assert_eq!(games_with(&launcher, Some(&appdata)).unwrap().len(), 1);
        // A `user` folder beside the exe makes it portable: %APPDATA% isn't read then.
        std::fs::create_dir_all(launcher.dir().join("user")).unwrap();
        assert!(games_with(&launcher, Some(&appdata)).unwrap().is_empty());
        put(&launcher.dir().join(r"user\config.json"), "{ not json");
        assert!(games_with(&launcher, Some(&appdata)).is_err(), "a damaged config keeps the last scan's games");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn starts_one_game_full_screen_from_the_emulator_or_its_launcher() {
        let rom = Rom::new(PathBuf::from(r"D:\PS4 Games\CUSA00001"), Some("PlayStation 4"));
        let shad = Install { profile: &PROFILE, exe: PathBuf::from(r"C:\shadPS4\shadPS4.exe") };
        assert_eq!(start(&shad, &rom), r#"-f true -g "D:\PS4 Games\CUSA00001""#);
        let launcher = Install { profile: &PROFILE, exe: PathBuf::from(r"C:\shadPS4\shadPS4QtLauncher.exe") };
        assert_eq!(start(&launcher, &rom), r#"-d -g "D:\PS4 Games\CUSA00001" -- -f true"#);
        assert_eq!(platform(Path::new(r"D:\PS4\CUSA00001\EBOOT.BIN")), Some("PlayStation 4"));
        assert_eq!(platform(Path::new(r"D:\PS4\CUSA00001\sce_module\libc.prx")), None);
    }
}
