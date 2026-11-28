// xemu: its xemu.toml keeps the player's games folder (`general.games_dir`, "Games directory" in its settings) and
// the disc image in the drive (`sys.files.dvd_path`). Its games are the disc images in that folder and the folders
// in it, and the one in the drive.
//
// Sources, xemu's code (https://github.com/xemu-project/xemu, master on 2026-11-28):
// - ui/xemu-settings.cc: xemu.toml beside xemu.exe makes xemu portable, its files then beside the exe (SDL's
//   SDL_GetBasePath); else it is in SDL_GetPrefPath("xemu", "xemu"), which on Windows is %APPDATA%\xemu\xemu
//   (https://wiki.libsdl.org/SDL3/SDL_GetPrefPath).
// - config_spec.yml: `general.games_dir` and `sys.files.dvd_path`. ui/xui/main-menu.cc: games_dir is the "Games
//   directory"; ui/xui/actions.cc, ActionLoadDisc: the disc images it opens are .iso and .xiso, and a first disc
//   loaded sets games_dir to the disc's folder.
// - system/vl.c: `-dvd_path <file>` puts that disc in the drive in place of dvd_path; qemu-options.hx:
//   `-full-screen` starts full screen. ui/xemu.c: closing the window (SDL_EVENT_WINDOW_CLOSE_REQUESTED) powers the
//   Xbox off, which ends xemu.
// - Installs: xemu-win-x86_64-release.zip (and xemu-<version>-windows-x86_64.zip), xemu.exe with no installer
//   (https://github.com/xemu-project/xemu/releases). Scoop's games bucket: xemu.json, xemu-dev.json
//   (https://github.com/ScoopInstaller/Games/tree/master/bucket). WinGet: xemu-project.xemu
//   (https://github.com/microsoft/winget-pkgs/tree/master/manifests/x/xemu-project/xemu).

use super::{ArtKey, Install, Profile, Rom, args, files_in, resolve};
use crate::error::Result;
use crate::files::folder_key;
use crate::stores::read;
use std::path::{Path, PathBuf};

pub static PROFILE: Profile = Profile {
    key: "xemu",
    name: "xemu",
    exes: &["xemu.exe"],
    listed_as: &[],
    folders: &["xemu", "xemu-dev", "xemu-project.xemu"],
    games,
    args: start,
    platform,
};

const PLATFORM: &str = "Xbox";
/// libretro's thumbnails for the Xbox (https://github.com/libretro-thumbnails/Microsoft_-_Xbox).
const SYSTEM: &str = "Microsoft - Xbox";
const FILES: &[&str] = &["iso", "xiso"];

/// `-full-screen -dvd_path "<game>"`.
fn start(_: &Install, rom: &Rom) -> String {
    args::join(&["-full-screen", "-dvd_path", &rom.path.to_string_lossy()])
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
    let beside = install.dir().join("xemu.toml");
    let config = if beside.is_file() { Some(beside) } else { appdata.map(|a| a.join(r"xemu\xemu\xemu.toml")) };
    let Some(text) = config.map(|c| read::text(&c)).transpose()?.flatten() else { return Ok(Vec::new()) };
    let Ok(table) = toml::from_str::<toml::Table>(&text) else {
        log::warn!("discovery xemu: its xemu.toml isn't TOML");
        return Ok(Vec::new());
    };
    let setting = |section: &[&str], key: &str| {
        let table = section.iter().try_fold(&table, |t, s| t.get(*s)?.as_table())?;
        resolve(install.dir(), table.get(key)?.as_str()?)
    };
    // games_dir is where xemu's file dialog starts, which xemu sets to the folder of the first disc opened: Downloads,
    // say. So only Xbox discs there count, not every ISO.
    let mut paths: Vec<PathBuf> = setting(&["general"], "games_dir")
        .map(|d| files_in(&[d], true, FILES).into_iter().filter(|p| is_xbox_disc(p)).collect())
        .unwrap_or_default();
    let disc = setting(&["sys", "files"], "dvd_path").filter(|d| platform(d).is_some() && d.is_file());
    if let Some(disc) = disc.filter(|d| !paths.iter().any(|p| folder_key(p) == folder_key(d))) {
        paths.push(disc);
    }
    Ok(paths.into_iter().map(rom).collect())
}

/// An Xbox disc image (XISO): "MICROSOFT*XBOX*MEDIA" at 0x10000, where xemu's XDVDFS reader looks
/// (https://xboxdevwiki.net/XDVDFS).
fn is_xbox_disc(path: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    const MAGIC: &[u8] = b"MICROSOFT*XBOX*MEDIA";
    let mut head = [0u8; MAGIC.len()];
    std::fs::File::open(path)
        .and_then(|mut f| f.seek(SeekFrom::Start(0x10000)).and_then(|_| f.read_exact(&mut head)))
        .is_ok_and(|()| head == MAGIC)
}

fn rom(path: PathBuf) -> Rom {
    let names = vec![super::stem(&path)];
    Rom { art: ArtKey { systems: vec![SYSTEM.into()], names, local: None }, ..Rom::new(path, Some(PLATFORM)) }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{put, scratch};
    use super::*;

    fn install(dir: &Path) -> Install {
        Install { profile: &PROFILE, exe: put(&dir.join("xemu.exe"), "MZ") }
    }

    /// An Xbox disc image, as far as Lamplit reads one.
    fn xiso(path: &Path) -> PathBuf {
        let mut bytes = vec![0u8; 0x10000];
        bytes.extend_from_slice(b"MICROSOFT*XBOX*MEDIA");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
        path.to_path_buf()
    }

    fn config(games_dir: &Path, dvd: &Path) -> String {
        let literal = |p: &Path| format!("'{}'", p.display());
        format!(
            "[general]\nshow_welcome = false\ngames_dir = {}\n\n[sys.files]\nbootrom_path = 'C:\\\\Xbox\\\\mcpx.bin'\n\
             dvd_path = {}\n",
            literal(games_dir),
            literal(dvd)
        )
    }

    #[test]
    fn reads_a_portable_xemus_games_folder() {
        let root = scratch("xemu");
        let xemu = install(&root.join("xemu-win-x86_64-release"));
        let games = root.join("Xbox Games");
        let halo = xiso(&games.join("Halo (USA).iso"));
        let deep = xiso(&games.join(r"Racing\Racer (Europe).XISO"));
        // The negative controls: a file of another type, and an ISO that isn't an Xbox disc (an installer).
        put(&games.join("notes.txt"), "x");
        put(&games.join("Windows 11.iso"), "x");
        put(&xemu.dir().join("xemu.toml"), &config(&games, &halo));
        put(&root.join(r"AppData\xemu\xemu\xemu.toml"), &config(&root.join("elsewhere"), &root.join("x.iso")));
        let roms = games_with(&xemu, Some(&root.join("AppData"))).unwrap();
        assert_eq!(roms.iter().map(|r| r.path.clone()).collect::<Vec<_>>(), [halo.clone(), deep]);
        assert_eq!(
            roms[0].art,
            ArtKey { systems: vec!["Microsoft - Xbox".into()], names: vec!["Halo (USA)".into()], local: None }
        );
        assert_eq!((roms[0].platform.as_deref(), roms[0].title.as_deref()), (Some("Xbox"), None));
        assert_eq!(start(&xemu, &roms[0]), format!("-full-screen -dvd_path \"{}\"", halo.display()));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_installed_xemu_keeps_its_config_in_appdata() {
        let root = scratch("xemu-appdata");
        let xemu = install(&root.join("xemu"));
        let appdata = root.join("AppData");
        assert!(games_with(&xemu, Some(&appdata)).unwrap().is_empty(), "no xemu.toml anywhere: no games");
        let games = root.join(r"D\Xbox");
        let in_folder = xiso(&games.join("Fighter.iso"));
        let in_drive = put(&root.join(r"Elsewhere\Racer.iso"), "x");
        put(&appdata.join(r"xemu\xemu\xemu.toml"), &config(&games, &in_drive));
        let roms = games_with(&xemu, Some(&appdata)).unwrap();
        assert_eq!(roms.iter().map(|r| r.path.clone()).collect::<Vec<_>>(), [in_folder, in_drive]);
        assert_eq!(platform(Path::new(r"D:\Xbox\Racer.chd")), None);
        let _ = std::fs::remove_dir_all(root);
    }
}
