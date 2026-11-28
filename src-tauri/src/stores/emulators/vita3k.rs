// Vita3K: its games are the apps installed in its emulated memory card, `ux0\app\<title id>` in its Vita file system
// folder, each named by the TITLE in its sce_sys\param.sfo. It starts one by its title id.
//
// Sources, Vita3K's code (https://github.com/Vita3K/Vita3K, master on 2026-11-28):
// - vita3k/app/src/app_init.cpp, init_paths: a `portable` folder beside the exe makes it portable, with the Vita file
//   system in `portable\fs` and config.yml in `portable`. Else config.yml is beside the exe and the file system in
//   SDL_GetPrefPath("Vita3K", "Vita3K") (cmake/version.cmake), which is %APPDATA%\Vita3K\Vita3K\ on Windows
//   (https://wiki.libsdl.org/SDL3/SDL_GetPrefPath).
// - vita3k/config/include/config/config.h: config.yml's `pref-path` is the file system folder the player chose;
//   vita3k/config/src/config.cpp, init_config, uses it unless Vita3K is portable or it is empty.
// - vita3k/app/src/apps_list.cpp, scan_apps and read_app_info: the apps are the folders of `ux0/app`, but for those
//   ending in `_dec`, and their title is TITLE in sce_sys/param.sfo (vita3k/packages/src/sfo.cpp reads the file).
// - vita3k/config/src/config.cpp, the command line: `-r` (`--installed-path`) runs the installed app with that title
//   id, `-F` (`--fullscreen`) starts full screen, and `--frontend sdl` runs it "in a plain SDL window that runs the
//   app given by -r and quits with it" (vita3k/main.cpp; vita3k/sdl-frontend/src/session.cpp ends on the window's
//   close). Builds from before 2026-10-08 don't know --frontend and pass it over (allow_extras), so it is given as
//   one argument. The file given without an option is a .vpk or .zip to install and run.
// - The Windows build is windows-latest.zip with Vita3K.exe: Scoop's "vita3k" manifest
//   (https://github.com/ScoopInstaller/Games) and WinGet's Vita3K.Vita3K (https://github.com/microsoft/winget-pkgs,
//   manifests/v/Vita3K/Vita3K). It has no installer.

use super::{ArtKey, Install, Profile, Rom, args, extension};
use crate::error::Result;
use crate::files::{file_name, on_a_drive};
use crate::stores::read;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub static PROFILE: Profile = Profile {
    key: "vita3k",
    name: "Vita3K",
    exes: &["vita3k.exe"],
    listed_as: &[],
    folders: &["vita3k", "vita3k.vita3k"],
    games,
    args: start,
    platform,
};

/// `--frontend=sdl -F -r <title id>` for an installed app, whose folder is its title id (no extension); a .vpk from
/// Add an emulator is installed and run.
fn start(_: &Install, rom: &Rom) -> String {
    if rom.path.extension().is_none() {
        return args::join(&["--frontend=sdl", "-F", "-r", &file_name(&rom.path)]);
    }
    args::join(&["--frontend=sdl", "-F", &rom.path.to_string_lossy()])
}

fn platform(path: &Path) -> Option<&'static str> {
    (extension(path)? == "vpk").then_some("PS Vita")
}

fn games(install: &Install) -> Result<Vec<Rom>> {
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    games_with(install, appdata.as_deref())
}

/// The installed apps, with `appdata` as %APPDATA%.
fn games_with(install: &Install, appdata: Option<&Path>) -> Result<Vec<Rom>> {
    // A file system on a server is never read: Windows would sign in to it with the player's account.
    let Some(fs) = vita_fs(install.dir(), appdata)?.filter(|f| on_a_drive(f)) else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    for dir in read::subdirs(&fs.join(r"ux0\app"))? {
        let id = file_name(&dir);
        if id.ends_with("_dec") {
            continue;
        }
        let sfo = read::bytes(&dir.join(r"sce_sys\param.sfo"))?.and_then(|b| param_sfo(&b));
        let title = sfo.as_ref().and_then(|s| title(s, "TITLE"));
        out.push(Rom {
            art: ArtKey {
                systems: vec!["Sony - PlayStation Vita".into()],
                names: vec![title.clone().unwrap_or(id)],
                local: None,
            },
            path: dir,
            title,
            platform: Some("PS Vita".into()),
            core: None,
        });
    }
    Ok(out)
}

/// The Vita file system folder of a Vita3K in `dir`; None when it isn't portable and %APPDATA% is unknown.
fn vita_fs(dir: &Path, appdata: Option<&Path>) -> Result<Option<PathBuf>> {
    let portable = dir.join("portable");
    if read::is_dir(&portable)? {
        return Ok(Some(portable.join("fs")));
    }
    let chosen = read::text(&dir.join("config.yml"))?.and_then(|t| yaml_value(&t, "pref-path"));
    if let Some(path) = chosen.and_then(|p| super::resolve(dir, &p)) {
        return Ok(Some(path));
    }
    Ok(appdata.map(|a| a.join(r"Vita3K\Vita3K")))
}

/// A top-level `key: value` of a YAML file as yaml-cpp writes config.yml: plain, or in single or double quotes.
fn yaml_value(text: &str, key: &str) -> Option<String> {
    let value = text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))?.trim();
    let value = if let Some(single) = value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
        single.replace("''", "'")
    } else if let Some(double) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        double.replace(r"\\", "\u{0}").replace(r#"\""#, "\"").replace('\u{0}', r"\")
    } else {
        value.split(" #").next().unwrap_or_default().trim_end().to_string()
    };
    (!value.is_empty()).then_some(value)
}

/// A text value of a param.sfo, on one line.
pub(super) fn title(sfo: &HashMap<String, String>, key: &str) -> Option<String> {
    let text = sfo.get(key)?.split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then_some(text)
}

/// The keys and text values of a param.sfo (PSF), the format the PS Vita's and the PS4's games describe themselves
/// in: a 20-byte header ("\0PSF", version, key table start, data table start, count), then a 16-byte entry per key
/// (key offset, format, length, maximum length, data offset), all little-endian (vita3k/packages/src/sfo.cpp,
/// sfo::load; shadPS4's src/core/file_format/psf.h). Texts end at their first NUL.
pub(super) fn param_sfo(bytes: &[u8]) -> Option<HashMap<String, String>> {
    let le32 = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize);
    let le16 = |at: usize| Some(usize::from(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?)));
    let until_nul = |b: &[u8]| String::from_utf8_lossy(b.split(|c| *c == 0).next().unwrap_or_default()).into_owned();
    if bytes.get(..4)? != b"\0PSF" {
        return None;
    }
    let (keys, data, count) = (le32(8)?, le32(12)?, le32(16)?);
    let mut out = HashMap::new();
    for i in 0..count.min(bytes.len() / 16) {
        let entry = 20 + i * 16;
        let key = until_nul(bytes.get(keys + le16(entry)?..)?);
        let start = data + le32(entry + 12)?;
        let value = bytes.get(start..start + le32(entry + 4)?)?;
        out.insert(key, until_nul(value));
    }
    Some(out)
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::tests::{put, scratch};
    use super::*;

    /// A param.sfo with `entries` as text values, laid out as the PS Vita's and PS4's are.
    pub fn sfo(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut keys = Vec::new();
        let mut data = Vec::new();
        let mut index = Vec::new();
        for (key, value) in entries {
            let len = value.len() + 1;
            let max = len.next_multiple_of(4);
            index.extend((keys.len() as u16).to_le_bytes());
            index.extend(0x0204_u16.to_le_bytes());
            index.extend((len as u32).to_le_bytes());
            index.extend((max as u32).to_le_bytes());
            index.extend((data.len() as u32).to_le_bytes());
            keys.extend(key.bytes().chain([0]));
            data.extend(value.bytes().chain(std::iter::repeat_n(0, max - value.len())));
        }
        let key_start = 20 + index.len();
        let data_start = (key_start + keys.len()).next_multiple_of(4);
        keys.resize(data_start - key_start, 0);
        let mut out = b"\0PSF".to_vec();
        out.extend(0x0101_u32.to_le_bytes());
        out.extend((key_start as u32).to_le_bytes());
        out.extend((data_start as u32).to_le_bytes());
        out.extend((entries.len() as u32).to_le_bytes());
        out.extend(index);
        out.extend(keys);
        out.extend(data);
        out
    }

    fn install(dir: &Path) -> Install {
        Install { profile: &PROFILE, exe: put(&dir.join("Vita3K.exe"), "MZ") }
    }

    fn app(fs: &Path, id: &str, title: &str) -> PathBuf {
        let dir = fs.join(r"ux0\app").join(id);
        std::fs::create_dir_all(dir.join("sce_sys")).unwrap();
        let bytes = sfo(&[("APP_VER", "01.00"), ("CATEGORY", "gd"), ("TITLE", title), ("TITLE_ID", id)]);
        std::fs::write(dir.join(r"sce_sys\param.sfo"), bytes).unwrap();
        dir
    }

    #[test]
    fn reads_a_portable_vita3ks_installed_apps() {
        let root = scratch("vita3k");
        let vita = install(&root.join("Vita3K"));
        let fs = vita.dir().join(r"portable\fs");
        let racer = app(&fs, "PCSE00001", "Racer\nVita");
        app(&fs, "PCSE00001_dec", "Racer");
        let bare = fs.join(r"ux0\app\PCSB00002");
        std::fs::create_dir_all(&bare).unwrap();
        let roms = games_with(&vita, None).unwrap();
        let found: Vec<_> = roms.iter().map(|r| (r.path.clone(), r.title.clone())).collect();
        assert_eq!(found, [(bare, None), (racer, Some("Racer Vita".into()))], "the _dec folder is left out");
        assert_eq!(roms[1].platform.as_deref(), Some("PS Vita"));
        assert_eq!(roms[1].art.systems, ["Sony - PlayStation Vita"]);
        assert_eq!(roms[1].art.names, ["Racer Vita"]);
        assert_eq!(roms[0].art.names, ["PCSB00002"], "without a param.sfo the title id is all it has");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_installed_vita3k_keeps_its_apps_in_appdata_or_its_chosen_folder() {
        let root = scratch("vita3k-appdata");
        let vita = install(&root.join(r"Emulators\Vita3K"));
        let appdata = root.join("AppData");
        assert!(games_with(&vita, Some(&appdata)).unwrap().is_empty(), "nothing installed: no games");
        app(&appdata.join(r"Vita3K\Vita3K"), "PCSE00001", "Racer");
        assert_eq!(games_with(&vita, Some(&appdata)).unwrap().len(), 1);
        // config.yml's pref-path moves the file system.
        let chosen = root.join("Vita Games");
        app(&chosen, "PCSE00003", "Puzzle");
        put(
            &vita.dir().join("config.yml"),
            &format!("log-level: 2\npref-path: '{}'\nshow-gui: true\n", chosen.display()),
        );
        let roms = games_with(&vita, Some(&appdata)).unwrap();
        assert_eq!(roms.iter().map(|r| r.title.as_deref()).collect::<Vec<_>>(), [Some("Puzzle")]);
        // A portable folder wins over pref-path and %APPDATA%, and here it has nothing installed.
        std::fs::create_dir_all(vita.dir().join("portable")).unwrap();
        assert!(games_with(&vita, Some(&appdata)).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn reads_param_sfo_and_config_yml_values() {
        let s = param_sfo(&sfo(&[("TITLE", "Racer"), ("TITLE_ID", "PCSE00001")])).unwrap();
        assert_eq!((s["TITLE"].as_str(), s["TITLE_ID"].as_str()), ("Racer", "PCSE00001"));
        assert!(param_sfo(b"\0PSX not one").is_none());
        assert!(param_sfo(&sfo(&[("TITLE", "Racer")])[..30]).is_none(), "cut short");
        assert_eq!(yaml_value("pref-path: D:\\Vita\n", "pref-path").as_deref(), Some(r"D:\Vita"));
        assert_eq!(yaml_value("pref-path: \"D:\\\\Vita\"\n", "pref-path").as_deref(), Some(r"D:\Vita"));
        assert_eq!(yaml_value("pref-path: \"\"\n", "pref-path"), None);
        assert_eq!(yaml_value("  pref-path: D:\\Vita\n", "pref-path"), None, "not a top-level key");
    }

    #[test]
    fn starts_one_app_by_its_title_id_full_screen() {
        let vita = Install { profile: &PROFILE, exe: PathBuf::from(r"C:\Emulators\Vita3K\Vita3K.exe") };
        let rom = Rom::new(PathBuf::from(r"C:\Users\Player One\AppData\Roaming\Vita3K\Vita3K\ux0\app\PCSE00001"), None);
        assert_eq!(start(&vita, &rom), "--frontend=sdl -F -r PCSE00001");
        let vpk = Rom::new(PathBuf::from(r"D:\My Vita\Racer (USA).vpk"), Some("PS Vita"));
        assert_eq!(start(&vita, &vpk), r#"--frontend=sdl -F "D:\My Vita\Racer (USA).vpk""#);
        assert_eq!(platform(Path::new(r"D:\Vita\Racer.VPK")), Some("PS Vita"));
        assert_eq!(platform(Path::new(r"D:\Vita\Racer.zip")), None);
    }
}
