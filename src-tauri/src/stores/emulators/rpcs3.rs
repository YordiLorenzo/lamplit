// RPCS3: games.yml lists the games the player added (a disc's folder, a game's folder or a disc image) by serial,
// and its dev_hdd0\game folder holds the games installed from packages. Each game's PARAM.SFO has its title.
//
// Sources, RPCS3's code (https://github.com/RPCS3/rpcs3, master on 2026-11-28, 6ecaa56):
// - Utilities/File.cpp, fs::get_config_dir: on Windows RPCS3's files are in a `portable` folder beside rpcs3.exe
//   when there is one, else in the folder %RPCS3_CONFIG_DIR% names, else beside rpcs3.exe; its config files are in
//   that folder's `config` folder. It has no place in %APPDATA%.
// - rpcs3/Emu/games_config.cpp, load: `config\games.yml`, a map of serial to path, which an older RPCS3 kept as the
//   folder's own games.yml.
// - rpcs3/Emu/vfs_config.cpp and vfs_config.h: `config\vfs.yml` keys `$(EmulatorDir)` (empty: the folder above) and
//   `/dev_hdd0/` (default `$(EmulatorDir)dev_hdd0/`).
// - rpcs3/Emu/game_enumeration.h, parse_directories and parse_entry: the game list is each folder in
//   `<dev_hdd0>\game`, and each games.yml path outside it, a trailing `C00` folder taken off: a disc image, a folder
//   with PARAM.SFO, or a disc's folder (PS3_DISC.SFB) with PARAM.SFO in PS3_GAME. rpcs3qt/category.h: CATEGORY
//   "HG" is a game on the hard disk, "DG" a disc game; the others are game data, saves, apps and older consoles'.
// - rpcs3/Loader/PSF.cpp, load, and PSF.h: PARAM.SFO's layout. The format is public
//   (https://www.psdevwiki.com/ps3/PARAM.SFO).
// - rpcs3/rpcs3.cpp: `--no-gui` runs the game without RPCS3's own window, `--fullscreen` (with --no-gui) full
//   screen, and the argument without an option is what to boot. rpcs3qt/gui_application.cpp, try_to_quit: without
//   its own window RPCS3 quits when the game stops, as when its window closes. Emu/System.cpp, BootGame: a folder
//   boots its `EBOOT.BIN`, `USRDIR\EBOOT.BIN` or `PS3_GAME\USRDIR\EBOOT.BIN`, a disc image itself.
// - Installs: rpcs3-<version>_win64_msvc.7z, rpcs3.exe and its files with no installer
//   (https://github.com/RPCS3/rpcs3-binaries-win/releases). Scoop's games bucket: rpcs3.json
//   (https://github.com/ScoopInstaller/Games/tree/master/bucket). WinGet has no package for it
//   (https://github.com/microsoft/winget-pkgs/tree/master/manifests/r on 2026-11-28).

use super::{ArtKey, Install, Profile, Rom, args, resolve};
use crate::error::Result;
use crate::files::{file_name, folder_key, subdirs};
use crate::stores::read;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub static PROFILE: Profile = Profile {
    key: "rpcs3",
    name: "RPCS3",
    exes: &["rpcs3.exe"],
    listed_as: &[],
    folders: &["rpcs3"],
    games,
    args: start,
    platform,
};

const PLATFORM: &str = "PlayStation 3";
/// libretro's thumbnails for disc games and for games sold as downloads (the folder names in
/// https://github.com/libretro-thumbnails/libretro-thumbnails/blob/master/.gitmodules).
const DISC: &str = "Sony - PlayStation 3";
const DOWNLOAD: &str = "Sony - PlayStation 3 (Downloadable)";

/// `--no-gui --fullscreen "<game>"`.
fn start(_: &Install, rom: &Rom) -> String {
    args::join(&["--no-gui", "--fullscreen", &rom.path.to_string_lossy()])
}

/// A disc image, and the EBOOT.BIN, .self and .elf programs RPCS3 boots.
fn platform(path: &Path) -> Option<&'static str> {
    super::extension(path).filter(|x| matches!(x.as_str(), "iso" | "bin" | "self" | "elf")).map(|_| PLATFORM)
}

fn games(install: &Install) -> Result<Vec<Rom>> {
    let config_dir = std::env::var_os("RPCS3_CONFIG_DIR").map(PathBuf::from);
    games_with(install, config_dir.as_deref())
}

/// The games, with `config_dir` as %RPCS3_CONFIG_DIR%.
fn games_with(install: &Install, config_dir: Option<&Path>) -> Result<Vec<Rom>> {
    let home = home(install, config_dir);
    let vfs: HashMap<String, String> =
        read::text(&home.join(r"config\vfs.yml"))?.map(|t| yaml_map(&t).into_iter().collect()).unwrap_or_default();
    let emu_dir = vfs.get("$(EmulatorDir)").and_then(|d| resolve(&home, d)).unwrap_or_else(|| home.clone());
    let hdd0 = vfs.get("/dev_hdd0/").map(String::as_str).filter(|d| !d.is_empty()).unwrap_or("$(EmulatorDir)dev_hdd0/");
    let hdd0_games = expand(&home, &emu_dir, hdd0).join("game");

    let mut out: Vec<Rom> = subdirs(&hdd0_games).into_iter().filter_map(|d| game(d.clone(), &d)).collect();
    let yml = match read::text(&home.join(r"config\games.yml"))? {
        Some(text) => Some(text),
        None => read::text(&home.join("games.yml"))?,
    };
    let inside_hdd0 = format!("{}\\", folder_key(&hdd0_games));
    for (_, value) in yml.map(|t| yaml_map(&t)).unwrap_or_default() {
        let Some(mut path) = resolve(&home, &value).map(|p| p.components().collect::<PathBuf>()) else { continue };
        if file_name(&path).eq_ignore_ascii_case("C00") {
            path.pop();
        }
        if folder_key(&path).starts_with(&inside_hdd0) {
            continue;
        }
        if path.is_file() {
            out.push(rom(path, None, &[DISC]));
        } else if path.join("PARAM.SFO").is_file() {
            out.extend(game(path.clone(), &path));
        } else if path.join("PS3_DISC.SFB").is_file() {
            let sfo = path.join("PS3_GAME");
            out.extend(game(path, &sfo));
        }
    }
    Ok(out)
}

/// The folder RPCS3 keeps its files in (see the top of this file).
fn home(install: &Install, config_dir: Option<&Path>) -> PathBuf {
    let portable = install.dir().join("portable");
    if portable.is_dir() {
        return portable;
    }
    config_dir.filter(|d| crate::files::on_a_drive(d)).map_or_else(|| install.dir().to_path_buf(), Path::to_path_buf)
}

/// A path from vfs.yml, `$(EmulatorDir)` being `emu_dir`; a relative one is inside RPCS3's folder `home`.
fn expand(home: &Path, emu_dir: &Path, value: &str) -> PathBuf {
    let emu_dir = format!("{}\\", emu_dir.to_string_lossy().trim_end_matches(['\\', '/']));
    resolve(home, &value.replace("$(EmulatorDir)", &emu_dir)).unwrap_or_else(|| home.to_path_buf())
}

/// The game at `path`, a game's folder, by the PARAM.SFO in `sfo_dir`: a game installed on the hard disk or a disc
/// game, never game data or an app.
fn game(path: PathBuf, sfo_dir: &Path) -> Option<Rom> {
    let sfo = sfo(&std::fs::read(sfo_dir.join("PARAM.SFO")).ok()?);
    let systems: &[&str] = match sfo.get("CATEGORY").map(String::as_str) {
        Some("HG") => &[DOWNLOAD, DISC],
        Some("DG") => &[DISC],
        _ => return None,
    };
    let title = sfo.get("TITLE").filter(|t| !t.is_empty()).cloned();
    Some(rom(path, title, systems))
}

fn rom(path: PathBuf, title: Option<String>, systems: &[&str]) -> Rom {
    let file = super::stem(&path);
    let mut names = vec![file.clone()];
    if let Some(t) = title.as_ref().filter(|t| **t != file) {
        names.push(t.clone());
    }
    let systems = systems.iter().map(|s| (*s).to_string()).collect();
    Rom { title, art: ArtKey { systems, names, local: None }, ..Rom::new(path, Some(PLATFORM)) }
}

/// The text entries of a PARAM.SFO by key (see the top of this file); empty for a file that isn't one. A PSF file is
/// a header (magic, version 0x101, where its keys and its data start, how many entries), then 16 bytes per entry:
/// where its key is, its format, its length, its room, where its data is. Numbers are left out.
fn sfo(bytes: &[u8]) -> HashMap<String, String> {
    let u16_at = |at: usize| bytes.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let mut out = HashMap::new();
    if bytes.get(..4) != Some(b"\0PSF") || u32_at(4) != Some(0x101) {
        return out;
    }
    let (Some(keys), Some(data), Some(count)) = (u32_at(8), u32_at(12), u32_at(16)) else { return out };
    for entry in (0..count).map(|i| 20 + i * 16) {
        let (Some(key_at), Some(format), Some(len), Some(data_at)) =
            (u16_at(entry), u16_at(entry + 2), u32_at(entry + 4), u32_at(entry + 12))
        else {
            break;
        };
        // 0x0204 is text ending in a NUL, 0x0004 text without one, 0x0404 a number (PSF.h, format).
        if format != 0x0204 && format != 0x0004 {
            continue;
        }
        let key = bytes.get(keys + usize::from(key_at)..).and_then(|k| k.split(|b| *b == 0).next());
        let value = bytes.get(data + data_at..).and_then(|v| v.get(..len));
        if let (Some(key), Some(value)) = (key, value) {
            let value = value.split(|b| *b == 0).next().unwrap_or_default();
            out.insert(String::from_utf8_lossy(key).into_owned(), String::from_utf8_lossy(value).trim().to_string());
        }
    }
    out
}

/// The `key: value` lines of a YAML map as RPCS3 writes games.yml and vfs.yml (yaml-cpp, one map, no comments), in
/// order, with their quotes taken off. Nested lines (indented) are left out.
fn yaml_map(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter(|l| !l.starts_with([' ', '\t', '#', '-']))
        .filter_map(|l| {
            let (key, value) = l.split_once(": ").or_else(|| l.trim_end().strip_suffix(':').map(|k| (k, "")))?;
            Some((unquote(key.trim()), unquote(value.trim())))
        })
        .collect()
}

/// A YAML scalar without its quotes: `'it''s'` and `"a \"b\" \\ c"`.
fn unquote(value: &str) -> String {
    if let Some(inner) = value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
        return inner.replace("''", "'");
    }
    let Some(inner) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) else { return value.into() };
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        match (c, chars.clone().next()) {
            ('\\', Some(next @ ('\\' | '"'))) => {
                out.push(next);
                chars.next();
            }
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::tests::{put, scratch};
    use super::*;

    fn install(dir: &Path) -> Install {
        Install { profile: &PROFILE, exe: put(&dir.join("rpcs3.exe"), "MZ") }
    }

    /// A PARAM.SFO with these text entries and one number.
    fn sfo_file(entries: &[(&str, &str)]) -> Vec<u8> {
        let (mut index, mut keys, mut data) = (Vec::new(), Vec::new(), Vec::new());
        let mut add = |key: &str, format: u16, value: &[u8], len: usize| {
            let room = len.div_ceil(4) * 4;
            for n in [keys.len() as u16, format] {
                index.extend(n.to_le_bytes());
            }
            for n in [len as u32, room as u32, data.len() as u32] {
                index.extend(n.to_le_bytes());
            }
            keys.extend(key.bytes().chain([0]));
            let start = data.len();
            data.extend(value);
            data.resize(start + room, 0);
        };
        for (key, value) in entries {
            add(key, 0x0204, value.as_bytes(), value.len() + 1);
        }
        add("PARENTAL_LEVEL", 0x0404, &5u32.to_le_bytes(), 4);
        keys.resize(keys.len().div_ceil(4) * 4, 0);
        let count = entries.len() + 1;
        let key_table = 20 + index.len();
        let mut out = b"\0PSF".to_vec();
        for n in [0x101, key_table, key_table + keys.len(), count] {
            out.extend((n as u32).to_le_bytes());
        }
        out.extend(index);
        out.extend(keys);
        out.extend(data);
        out
    }

    fn put_sfo(dir: &Path, category: &str, title: &str) {
        let bytes = sfo_file(&[("CATEGORY", category), ("TITLE", title), ("TITLE_ID", "BLUS00000")]);
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("PARAM.SFO"), bytes).unwrap();
    }

    fn yml_path(path: &Path) -> String {
        format!("{}/", path.display().to_string().replace('\\', "/"))
    }

    #[test]
    fn reads_a_portable_rpcs3s_game_list_and_installed_games() {
        let root = scratch("rpcs3");
        let rpcs3 = install(&root.join("RPCS3"));
        let home = rpcs3.dir().join("portable");
        let disc = root.join(r"PS3 Games\Racer (USA)");
        put(&disc.join("PS3_DISC.SFB"), "x");
        put_sfo(&disc.join("PS3_GAME"), "DG", "Racer\u{2122}");
        let image = put(&root.join(r"PS3 Games\Puzzle (Europe).iso"), "x");
        let psn = root.join(r"PS3 Games\NPUB31000\C00");
        put_sfo(psn.parent().unwrap(), "HG", "Download Game");
        let installed = home.join(r"dev_hdd0\game\NPUB30001");
        put_sfo(&installed, "HG", "Installed Game");
        // The negative controls: game data in both places, an entry inside dev_hdd0 listed once, a path that's gone.
        put_sfo(&home.join(r"dev_hdd0\game\BLUS00000"), "GD", "Racer Patch");
        let data = root.join(r"PS3 Games\Data");
        put_sfo(&data, "GD", "Data");
        let yml = format!(
            "BLUS30001: {}\nBLES00002: \"{}\"\nNPUB31000: '{}'\nNPUB30001: {}\nBLUS00000: {}\nBLUS00003: D:/Gone/\n",
            yml_path(&disc),
            image.display().to_string().replace('\\', "\\\\"),
            yml_path(&psn),
            yml_path(&installed),
            yml_path(&data),
        );
        put(&home.join(r"config\games.yml"), &yml);
        put(&rpcs3.dir().join(r"config\games.yml"), &format!("BLUS30009: {}\n", yml_path(&root.join("elsewhere"))));
        let roms = games_with(&rpcs3, None).unwrap();
        let found: Vec<(PathBuf, Option<&str>)> = roms.iter().map(|r| (r.path.clone(), r.title.as_deref())).collect();
        assert_eq!(
            found,
            [
                (installed, Some("Installed Game")),
                (disc.clone(), Some("Racer\u{2122}")),
                (image, None),
                (psn.parent().unwrap().to_path_buf(), Some("Download Game")),
            ]
        );
        assert_eq!(roms[0].art.systems, ["Sony - PlayStation 3 (Downloadable)", "Sony - PlayStation 3"]);
        assert_eq!(roms[1].art.systems, ["Sony - PlayStation 3"]);
        assert_eq!(roms[1].art.names, ["Racer (USA)", "Racer\u{2122}"]);
        assert_eq!(roms[1].platform.as_deref(), Some("PlayStation 3"));
        assert_eq!(start(&rpcs3, &roms[1]), format!("--no-gui --fullscreen \"{}\"", disc.display()));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_rpcs3_without_a_portable_folder_keeps_its_files_beside_its_exe() {
        let root = scratch("rpcs3-beside");
        let rpcs3 = install(&root.join("rpcs3-v0.0.43"));
        assert!(games_with(&rpcs3, None).unwrap().is_empty(), "no games.yml and no dev_hdd0: no games");
        // An older RPCS3's games.yml beside the exe, and a vfs.yml that moves dev_hdd0.
        let disc = root.join(r"Discs\Racer");
        put(&disc.join("PS3_DISC.SFB"), "x");
        put_sfo(&disc.join("PS3_GAME"), "DG", "Racer");
        put(&rpcs3.dir().join("games.yml"), &format!("BLUS30001: {}\n", yml_path(&disc)));
        let emu = root.join("PS3 Data");
        let vfs = format!(
            "$(EmulatorDir): \"{}\"\n/dev_hdd0/: $(EmulatorDir)hdd/\n/dev_usb***/:\n  /dev_usb000:\n",
            yml_path(&emu)
        );
        put(&rpcs3.dir().join(r"config\vfs.yml"), &vfs);
        let installed = emu.join(r"hdd\game\NPUB30001");
        put_sfo(&installed, "HG", "Installed");
        put_sfo(&rpcs3.dir().join(r"dev_hdd0\game\NPUB30002"), "HG", "Not this dev_hdd0");
        let paths = |roms: Vec<Rom>| roms.into_iter().map(|r| r.path).collect::<Vec<_>>();
        assert_eq!(paths(games_with(&rpcs3, None).unwrap()), [installed, disc]);
        // %RPCS3_CONFIG_DIR% names another folder, which has nothing.
        assert!(games_with(&rpcs3, Some(&root.join("Other"))).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn reads_param_sfo_text_and_nothing_else() {
        let sfo_bytes = sfo_file(&[("TITLE", "Racer: Turbo"), ("CATEGORY", "DG")]);
        let read = sfo(&sfo_bytes);
        assert_eq!(read.get("TITLE").map(String::as_str), Some("Racer: Turbo"));
        assert_eq!(read.get("CATEGORY").map(String::as_str), Some("DG"));
        assert!(!read.contains_key("PARENTAL_LEVEL"), "a number isn't text");
        assert!(sfo(b"\0PSX\x01\x01\0\0").is_empty(), "not a PSF file");
        assert!(sfo(&sfo_bytes[..30]).is_empty(), "cut short");
        assert_eq!(unquote("'it''s'"), "it's");
        assert_eq!(unquote(r#""D:\\PS3 \"x\"""#), r#"D:\PS3 "x""#);
        assert_eq!(platform(Path::new(r"D:\PS3\Racer.ISO")), Some("PlayStation 3"));
        assert_eq!(platform(Path::new(r"D:\PS3\Racer.chd")), None);
    }
}
