// Ryujinx: its Config.json lists the game folders it reads (`game_dirs`) and the file types its game list shows.
// This profile covers Ryujinx and Ryubing, which carries Ryujinx on with the same exe, folders, Config.json and
// command line, in its release and its canary builds. Ryujinx's own repository is gone; Ryubing's code is its
// continuation, and is the source cited here.
//
// Sources, Ryubing's code (https://git.ryujinx.app/ryubing/ryujinx, master on 2026-11-28):
// - src/Ryujinx.Common/Configuration/AppDataManager.cs, Initialize: the data folder is a `portable` folder beside
//   the exe when there is one, else %APPDATA%\Ryujinx. src/Ryujinx/Program.cs, ReloadConfig: Config.json beside the
//   exe wins, else the one in the data folder (src/Ryujinx.Common/ReleaseInformation.cs and
//   .forgejo/workflows/release.yml, canary.yml: the file is Config.json in every build).
// - src/Ryujinx/Systems/Configuration/ConfigurationFileFormat.cs: `GameDirs` and `ShownFileTypes`, written in snake
//   case (src/Ryujinx.Common/Utilities/JsonHelper.cs): `game_dirs`, and `shown_file_types` with `nsp`, `pfs0`,
//   `xci`, `nca`, `nro`, `nso`, each on unless set to false (ConfigurationState.cs, LoadDefault).
// - src/Ryujinx/Systems/AppLibrary/ApplicationLibrary.cs, LoadApplications: each game folder and every folder in it,
//   for the files of the types shown. Its TitleIdBase (`id & ~0x1FFF`) is a game's own id: an update's id adds 0x800
//   and a DLC's 0x1000 and more.
// - src/Ryujinx/Utilities/CommandLineState.cs: `-f` (`--fullscreen`), and the game's path as the one argument without
//   an option. src/Ryujinx/UI/Windows/MainWindow.axaml.cs: the game plays in the main window, and closing it stops
//   the game and ends Ryujinx (OnClosing). With its "confirm exit" setting on, the default, Ryujinx first asks.
// - Installs: the Windows build is a zip of a `publish` folder, named ryujinx-<version>-win_x64.zip or
//   ryujinx-canary-<version>-win_x64.zip (release.yml, canary.yml), with no installer. Scoop's games bucket:
//   ryujinx.json, ryujinx-canary.json (https://github.com/ScoopInstaller/Games/tree/master/bucket). WinGet has no
//   package for it (https://github.com/microsoft/winget-pkgs/tree/master/manifests/r on 2026-11-28).

use super::{ArtKey, Install, Profile, Rom, args, files_in, resolve};
use crate::error::Result;
use crate::stores::read;
use std::path::{Path, PathBuf};

pub static PROFILE: Profile = Profile {
    key: "ryujinx",
    name: "Ryujinx",
    exes: &["ryujinx.exe"],
    listed_as: &[],
    folders: &["ryujinx", "ryujinx-canary"],
    games,
    args: start,
    platform,
};

const PLATFORM: &str = "Switch";
/// The file types its game list can show (FileTypes.cs).
const FILES: &[&str] = &["nsp", "pfs0", "xci", "nca", "nro", "nso"];

/// `--fullscreen "<game>"`.
fn start(_: &Install, rom: &Rom) -> String {
    args::join(&["--fullscreen", &rom.path.to_string_lossy()])
}

fn platform(path: &Path) -> Option<&'static str> {
    super::extension(path).filter(|x| FILES.contains(&x.as_str())).map(|_| PLATFORM)
}

fn games(install: &Install) -> Result<Vec<Rom>> {
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    games_with(install, appdata.as_deref())
}

/// The games, with `appdata` as %APPDATA%.
fn games_with(install: &Install, appdata: Option<&Path>) -> Result<Vec<Rom>> {
    let Some(config) = config(install, appdata)? else { return Ok(Vec::new()) };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&config) else {
        log::warn!("discovery ryujinx: its Config.json isn't JSON");
        return Ok(Vec::new());
    };
    let dirs: Vec<PathBuf> = json["game_dirs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| resolve(install.dir(), d.as_str()?))
        .collect();
    let shown: Vec<&str> =
        FILES.iter().copied().filter(|t| json["shown_file_types"][t].as_bool() != Some(false)).collect();
    Ok(files_in(&dirs, true, &shown).into_iter().filter(|p| !is_add_on(p)).map(rom).collect())
}

/// Config.json's text: beside the exe, else in the data folder (see the top of this file). None when it has neither.
fn config(install: &Install, appdata: Option<&Path>) -> Result<Option<String>> {
    let dir = install.dir();
    let data =
        if dir.join("portable").is_dir() { Some(dir.join("portable")) } else { appdata.map(|a| a.join("Ryujinx")) };
    for path in std::iter::once(dir.join("Config.json")).chain(data.map(|d| d.join("Config.json"))) {
        if let Some(text) = read::text(&path)? {
            return Ok(Some(text));
        }
    }
    Ok(None)
}

/// An update or a DLC, by the title id the file's name holds in square brackets, as dumps name them
/// ("Game [0100ABCD12340800][v65536].nsp"). Ryujinx tells them by their contents, which take the console's keys to
/// read, and lists them with the game. A file without an id in its name is taken to be a game.
fn is_add_on(path: &Path) -> bool {
    let name = super::stem(path);
    name.split('[')
        .filter_map(|part| part.split_once(']'))
        .any(|(id, _)| id.len() == 16 && u64::from_str_radix(id, 16).is_ok_and(|id| (id & 0x1FFF) != 0))
}

fn rom(path: PathBuf) -> Rom {
    let name = super::stem(&path);
    // libretro has no thumbnails for the Switch (https://github.com/libretro-thumbnails).
    Rom { art: ArtKey { systems: Vec::new(), names: vec![name], local: None }, ..Rom::new(path, Some(PLATFORM)) }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{put, scratch};
    use super::*;

    fn install(dir: &Path) -> Install {
        Install { profile: &PROFILE, exe: put(&dir.join("Ryujinx.exe"), "MZ") }
    }

    fn config_json(dirs: &[&Path], shown: &str) -> String {
        let dirs = serde_json::to_string(&dirs.iter().map(|d| d.display().to_string()).collect::<Vec<_>>()).unwrap();
        format!("{{\n  \"version\": 70,\n  \"autoload_dirs\": [\"D:\\\\Updates\"],\n  \"game_dirs\": {dirs}{shown}\n}}")
    }

    #[test]
    fn reads_a_portable_ryujinxs_game_folders() {
        let root = scratch("ryujinx");
        let ryujinx = install(&root.join(r"ryujinx-1.3.3-win_x64\publish"));
        let games = root.join("Switch Games");
        let base = put(&games.join("Racer [0100ABCD12340000][v0].nsp"), "x");
        let cart = put(&games.join(r"Carts\Puzzle (World).XCI"), "x");
        let homebrew = put(&games.join("Tool.nro"), "x");
        // The negative controls: an update, a DLC, and a file of another type.
        put(&games.join("Racer [0100ABCD12340800][v65536].nsp"), "x");
        put(&games.join("Racer [0100ABCD12341001][v0].nsp"), "x");
        put(&games.join("Racer.zip"), "x");
        put(&ryujinx.dir().join(r"portable\Config.json"), &config_json(&[&games], ""));
        put(&root.join(r"AppData\Ryujinx\Config.json"), &config_json(&[&root.join("elsewhere")], ""));
        let roms = games_with(&ryujinx, Some(&root.join("AppData"))).unwrap();
        assert_eq!(roms.iter().map(|r| r.path.clone()).collect::<Vec<_>>(), [cart.clone(), base, homebrew]);
        assert_eq!((roms[0].platform.as_deref(), roms[0].title.as_deref()), (Some("Switch"), None));
        assert_eq!(roms[0].art, ArtKey { systems: Vec::new(), names: vec!["Puzzle (World)".into()], local: None });
        assert_eq!(start(&ryujinx, &roms[0]), format!("--fullscreen \"{}\"", cart.display()));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_installed_ryujinx_keeps_its_config_in_appdata() {
        let root = scratch("ryujinx-appdata");
        let ryujinx = install(&root.join("Ryujinx"));
        let appdata = root.join("AppData");
        assert!(games_with(&ryujinx, Some(&appdata)).unwrap().is_empty(), "no Config.json anywhere: no games");
        let games = root.join(r"D\Switch");
        let nsp = put(&games.join("Racer.nsp"), "x");
        put(&games.join("Tool.nro"), "x");
        let hidden = ",\n  \"shown_file_types\": { \"nsp\": true, \"nro\": false }";
        put(&appdata.join(r"Ryujinx\Config.json"), &config_json(&[&games], hidden));
        let roms = games_with(&ryujinx, Some(&appdata)).unwrap();
        assert_eq!(
            roms.iter().map(|r| r.path.clone()).collect::<Vec<_>>(),
            [nsp],
            "a type the player hid stays hidden"
        );
        // A Config.json beside the exe wins over the data folder's: this one lists no game folder.
        put(&ryujinx.dir().join("Config.json"), &config_json(&[], ""));
        assert!(games_with(&ryujinx, Some(&appdata)).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn tells_updates_and_dlc_by_the_id_in_their_names() {
        assert!(!is_add_on(Path::new(r"D:\Switch\Racer [0100ABCD12340000][v0].nsp")));
        assert!(is_add_on(Path::new(r"D:\Switch\Racer [0100ABCD12340800][v65536].nsp")));
        assert!(is_add_on(Path::new(r"D:\Switch\Racer [0100abcd12342003].nsp")));
        assert!(!is_add_on(Path::new(r"D:\Switch\Racer [USA] [v1.0.1].xci")), "a bracket that isn't an id");
        assert_eq!(platform(Path::new(r"D:\Switch\Racer.NSP")), Some("Switch"));
        assert_eq!(platform(Path::new(r"D:\Switch\Racer.iso")), None);
    }
}
