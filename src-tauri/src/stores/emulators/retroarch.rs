// RetroArch: its playlists (*.lpl in its playlist folder) list the games it has scanned, each with its label, the
// libretro database it came from (the system) and the core that starts it, or the playlist's default core.
//
// Sources, RetroArch's code (https://github.com/libretro/RetroArch, master on 2026-11-28):
// - configuration.c, open_default_config_file: on Windows, retroarch.cfg beside retroarch.exe, else in %APPDATA%
//   (file_path_special.c, fill_pathname_application_data, is %APPDATA% itself).
// - configuration.c: the keys `playlist_directory`, `thumbnails_directory`; frontend/drivers/platform_win32.c: their
//   defaults `:\playlists` and `:\thumbnails`; libretro-common/file/file_path.c, fill_pathname_expand_special: a
//   leading `:` is RetroArch's own folder and `~` the user's home.
// - playlist.c: the JSON playlist's `default_core_path` and its items' `path`, `label`, `core_path`, `db_name`;
//   "DETECT" (file_path_special.h) stands for no core chosen. Before 1.7.6 a playlist was six lines per game: path,
//   label, core path, core name, CRC and database.
// - file_path_special.h: content_history.lpl and the other content_*.lpl files are its history and favourites.
// - retroarch.c, the command line: `-f` (`--fullscreen`) and `-L` (`--libretro`) for the core, then the content.
//   RetroArch quits when its window is closed.
// - gfx/gfx_thumbnail.c: thumbnails in `<thumbnails>\<database without .lpl>\Named_Boxarts`, `Named_Snaps` and
//   `Named_Titles`, named after the label, then the file, then the label up to " (", with `&*/:`"<>?\|` made `_`.

use super::{ArtKey, Install, Profile, Rom, args, resolve};
use crate::error::Result;
use crate::files::{file_name, on_a_drive, read_text};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub static PROFILE: Profile = Profile {
    key: "retroarch",
    name: "RetroArch",
    exes: &["retroarch.exe"],
    listed_as: &["retroarch"],
    folders: &["retroarch", "libretro.retroarch"],
    games,
    args: start,
    platform: |_| None,
};

/// `-f -L "<core>" "<rom>"`.
fn start(_: &Install, rom: &Rom) -> String {
    let rom_path = rom.path.to_string_lossy();
    match &rom.core {
        Some(core) => args::join(&["-f", "-L", &core.to_string_lossy(), &rom_path]),
        None => args::join(&["-f", &rom_path]),
    }
}

fn games(install: &Install) -> Result<Vec<Rom>> {
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    games_with(install, appdata.as_deref())
}

/// The games, with `appdata` as %APPDATA%.
fn games_with(install: &Install, appdata: Option<&Path>) -> Result<Vec<Rom>> {
    let Some(cfg) = config(install, appdata)? else { return Ok(Vec::new()) };
    let dir = install.dir();
    let folder = |key: &str, default: &str| {
        let value = cfg.get(key).map(String::as_str).filter(|v| !v.is_empty() && *v != "default").unwrap_or(default);
        expand(dir, value)
    };
    let playlists = folder("playlist_directory", r":\playlists");
    let thumbnails = folder("thumbnails_directory", r":\thumbnails");
    let mut out = Vec::new();
    let mut coreless = 0;
    // A folder on a server: Windows would sign in to it with the player's account.
    if !on_a_drive(&playlists) {
        return Ok(Vec::new());
    }
    let Ok(listing) = std::fs::read_dir(&playlists) else { return Ok(Vec::new()) };
    let mut files: Vec<PathBuf> = listing.flatten().map(|e| e.path()).collect();
    files.sort();
    for file in files.iter().filter(|f| super::extension(f).as_deref() == Some("lpl")) {
        if file_name(file).to_lowercase().starts_with("content_") {
            continue;
        }
        let Some(text) = read_text(file) else { continue };
        let playlist = super::stem(file);
        for item in parse(&text) {
            let core = item.core.as_deref().map(|c| expand(dir, c)).filter(|c| on_a_drive(c) && c.is_file());
            if core.is_none() {
                coreless += 1;
                continue;
            }
            out.push(rom(dir, &playlist, &thumbnails, item, core));
        }
    }
    if coreless > 0 {
        log::info!("discovery retroarch: {coreless} games left out, their playlist names no core that is installed");
    }
    Ok(out)
}

/// retroarch.cfg's settings, from beside the exe, else from %APPDATA%. None when it has neither.
fn config(install: &Install, appdata: Option<&Path>) -> Result<Option<HashMap<String, String>>> {
    let candidates =
        std::iter::once(install.dir().join("retroarch.cfg")).chain(appdata.map(|a| a.join("retroarch.cfg")));
    for path in candidates {
        if let Some(text) = crate::stores::read::text(&path)? {
            return Ok(Some(parse_cfg(&text)));
        }
    }
    Ok(None)
}

/// `key = "value"` lines.
fn parse_cfg(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().trim_matches('"').to_string()))
        .collect()
}

/// A path from RetroArch's files: `:` at its start is RetroArch's folder `dir`, `~` the user's home.
fn expand(dir: &Path, value: &str) -> PathBuf {
    let rest = |v: &str| v.trim_start_matches(['\\', '/']).to_string();
    if let Some(v) = value.strip_prefix(':') {
        return dir.join(rest(v).replace('/', "\\"));
    }
    if let Some(v) = value.strip_prefix('~') {
        let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
        return home.join(rest(v).replace('/', "\\"));
    }
    resolve(dir, value).unwrap_or_else(|| dir.to_path_buf())
}

/// One game of a playlist.
#[derive(Debug, PartialEq)]
struct Item {
    path: String,
    label: String,
    /// The item's core, else the playlist's default; None when neither is chosen.
    core: Option<String>,
    /// The database it was scanned from ("Sony - PlayStation.lpl"); empty when it has none.
    db: String,
}

/// The games in a playlist, in either of its formats.
fn parse(text: &str) -> Vec<Item> {
    let chosen = |c: &str| (!c.is_empty() && c != "DETECT").then(|| c.to_string());
    if text.trim_start().starts_with('{') {
        let Ok(json) = serde_json::from_str::<serde_json::Value>(text) else { return Vec::new() };
        let default = chosen(json["default_core_path"].as_str().unwrap_or_default());
        let field = |i: &serde_json::Value, k: &str| i[k].as_str().unwrap_or_default().to_string();
        return json["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|i| !field(i, "path").is_empty())
            .map(|i| Item {
                path: field(i, "path"),
                label: field(i, "label"),
                core: chosen(&field(i, "core_path")).or_else(|| default.clone()),
                db: field(i, "db_name"),
            })
            .collect();
    }
    let lines: Vec<&str> = text.lines().collect();
    lines
        .chunks(6)
        .filter(|c| c.len() >= 3 && !c[0].trim().is_empty())
        .map(|c| Item {
            path: c[0].trim().into(),
            label: c[1].trim().into(),
            core: chosen(c[2].trim()),
            db: c.get(5).map_or(String::new(), |d| d.trim().into()),
        })
        .collect()
}

/// The `Rom` for a playlist item: its system is its database, else the playlist's.
fn rom(dir: &Path, playlist: &str, thumbnails: &Path, item: Item, core: Option<PathBuf>) -> Rom {
    let system = item.db.strip_suffix(".lpl").filter(|d| !d.is_empty()).unwrap_or(playlist).to_string();
    let path = resolve(dir, &item.path).unwrap_or_default();
    let file = Path::new(item.path.rsplit(['\\', '/', '#']).next().unwrap_or_default())
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let label = if item.label.is_empty() { file.clone() } else { item.label.clone() };
    let short = label.split(" (").next().unwrap_or_default().to_string();
    let mut names = vec![label.clone()];
    for name in [file, short] {
        if !name.is_empty() && !names.contains(&name) {
            names.push(name);
        }
    }
    Rom {
        path,
        title: (!item.label.is_empty()).then_some(item.label),
        platform: Some(system.split_once(" - ").map_or(system.as_str(), |(_, p)| p).to_string()),
        art: ArtKey { systems: vec![system.clone()], names, local: Some(thumbnails.join(&system)) },
        core,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{put, scratch};
    use super::*;

    const PLAYLIST: &str = r#"{
  "version": "1.5",
  "default_core_path": "",
  "default_core_name": "",
  "items": [
    {
      "path": "D:\\ROMs\\SNES\\240p Test Suite (PD) [v1.15].sfc",
      "label": "240p Test Suite (PD)",
      "core_path": ":\\cores\\snes9x_libretro.dll",
      "core_name": "Snes9x",
      "crc32": "DETECT",
      "db_name": "Nintendo - Super Nintendo Entertainment System.lpl"
    },
    {
      "path": "D:\\ROMs\\SNES\\No Core.sfc",
      "label": "No Core",
      "core_path": "DETECT",
      "core_name": "DETECT",
      "crc32": "",
      "db_name": "Nintendo - Super Nintendo Entertainment System.lpl"
    }
  ]
}"#;

    fn install(dir: &Path) -> Install {
        Install { profile: &PROFILE, exe: put(&dir.join("retroarch.exe"), "MZ") }
    }

    #[test]
    fn reads_a_portable_retroarchs_playlists() {
        let root = scratch("retroarch");
        let ra = root.join("RetroArch-Win64");
        let ra_install = install(&ra);
        let rom_path = put(&root.join(r"ROMs\SNES\240p Test Suite (PD) [v1.15].sfc"), "x");
        put(&ra.join(r"cores\snes9x_libretro.dll"), "MZ");
        let text = PLAYLIST.replace(r"D:\\ROMs", &root.join("ROMs").to_string_lossy().replace('\\', r"\\"));
        put(&ra.join(r"playlists\Nintendo - Super Nintendo Entertainment System.lpl"), &text);
        put(&ra.join(r"playlists\content_history.lpl"), &text.replace("240p", "History"));
        put(&ra.join("retroarch.cfg"), "playlist_directory = \":\\playlists\"\nthumbnails_directory = \"default\"\n");
        let roms = games(&ra_install).unwrap();
        assert_eq!(roms.len(), 1, "{roms:?}");
        let r = &roms[0];
        assert_eq!(r.path, rom_path);
        assert_eq!(r.title.as_deref(), Some("240p Test Suite (PD)"));
        assert_eq!(r.platform.as_deref(), Some("Super Nintendo Entertainment System"));
        assert_eq!(r.core, Some(ra.join(r"cores\snes9x_libretro.dll")));
        assert_eq!(r.art.systems, ["Nintendo - Super Nintendo Entertainment System"]);
        assert_eq!(r.art.names, ["240p Test Suite (PD)", "240p Test Suite (PD) [v1.15]", "240p Test Suite"]);
        assert_eq!(r.art.local, Some(ra.join(r"thumbnails\Nintendo - Super Nintendo Entertainment System")));
        let line = start(&ra_install, r);
        assert_eq!(
            line,
            format!("-f -L {} \"{}\"", ra.join(r"cores\snes9x_libretro.dll").display(), rom_path.display())
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_installed_retroarch_keeps_its_config_in_appdata() {
        let root = scratch("retroarch-appdata");
        let ra = install(&root.join("RetroArch"));
        let appdata = root.join("AppData");
        assert!(games_with(&ra, Some(&appdata)).unwrap().is_empty(), "no retroarch.cfg anywhere: no games");
        let lists = root.join("lists");
        put(&root.join(r"ROMs\SNES\240p Test Suite (PD) [v1.15].sfc"), "x");
        let core = put(&root.join(r"RA cores\snes9x_libretro.dll"), "MZ");
        let text = PLAYLIST
            .replace(r"D:\\ROMs", &root.join("ROMs").to_string_lossy().replace('\\', r"\\"))
            .replace(r":\\cores\\snes9x_libretro.dll", &core.to_string_lossy().replace('\\', r"\\"));
        put(&lists.join("Nintendo - Super Nintendo Entertainment System.lpl"), &text);
        put(&appdata.join("retroarch.cfg"), &format!("playlist_directory = \"{}\"\n", lists.display()));
        let roms = games_with(&ra, Some(&appdata)).unwrap();
        assert_eq!(roms.iter().map(|r| r.core.clone()).collect::<Vec<_>>(), [Some(core)]);
        // A playlist folder or a core on a server is never read.
        put(&appdata.join("retroarch.cfg"), "playlist_directory = \"\\\\nas\\retroarch\\playlists\"\n");
        assert!(games_with(&ra, Some(&appdata)).unwrap().is_empty());
        // A retroarch.cfg beside the exe wins: this one points at an empty folder.
        put(&ra.dir().join("retroarch.cfg"), "playlist_directory = \":\\playlists\"\n");
        assert!(games_with(&ra, Some(&appdata)).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn reads_both_playlist_formats_and_their_default_core() {
        let json = PLAYLIST.replace(
            "\"default_core_path\": \"\"",
            "\"default_core_path\": \"C:\\\\RA\\\\cores\\\\bsnes_libretro.dll\"",
        );
        let items = parse(&json);
        assert_eq!(items[0].core.as_deref(), Some(r":\cores\snes9x_libretro.dll"));
        assert_eq!(
            items[1].core.as_deref(),
            Some(r"C:\RA\cores\bsnes_libretro.dll"),
            "DETECT takes the playlist's core"
        );
        assert_eq!(parse(PLAYLIST)[1].core, None, "no core at all");
        let old = "D:\\ROMs\\Racer.md\nRacer (USA)\nC:\\RA\\cores\\genesis_plus_gx_libretro.dll\nGenesis Plus GX\n1234ABCD|crc\nSega - Mega Drive - Genesis.lpl\n";
        assert_eq!(
            parse(old),
            [Item {
                path: r"D:\ROMs\Racer.md".into(),
                label: "Racer (USA)".into(),
                core: Some(r"C:\RA\cores\genesis_plus_gx_libretro.dll".into()),
                db: "Sega - Mega Drive - Genesis.lpl".into()
            }]
        );
        assert!(parse("{ not json").is_empty());
    }

    #[test]
    fn expands_retroarchs_own_folder_and_home() {
        let dir = Path::new(r"C:\RetroArch-Win64");
        assert_eq!(expand(dir, r":\playlists"), dir.join("playlists"));
        assert_eq!(expand(dir, ":/thumbnails"), dir.join("thumbnails"));
        assert_eq!(expand(dir, r"D:\RA\playlists"), PathBuf::from(r"D:\RA\playlists"));
        assert_ne!(expand(dir, r"~\playlists"), dir.join("playlists"));
    }
}
