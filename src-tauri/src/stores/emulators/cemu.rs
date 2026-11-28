// Cemu: its settings.xml names the game folders it scans and its MLC folder, which holds the titles installed into
// it; title_list_cache.xml keeps the name Cemu read from each title.
//
// Sources, Cemu's code (https://github.com/cemu-project/Cemu, main on 2026-11-28, 2f49c07):
// - src/gui/wxgui/CemuApp.cpp, DeterminePaths (Windows): Cemu's files are in a `portable` folder beside Cemu.exe when
//   there is one, else in %APPDATA%\Cemu; a settings.xml beside Cemu.exe (Cemu before 2.0-89) makes the exe's own
//   folder the place. settings.xml (CemuApp.cpp) and title_list_cache.xml (src/main.cpp) are in that folder.
// - src/config/CemuConfig.cpp, Load: `content` > `mlc_path`, and `GamePaths` > `Entry`, one per game folder;
//   src/config/ActiveSettings.cpp, GetMlcPath: an empty mlc_path is `mlc01` in that folder.
// - src/Cafe/TitleList/TitleList.cpp: ScanGamePath reads each game folder and every folder in it for .wud, .wux,
//   .iso, .wua and .wuhb files, `title.tmd` (a title in Nintendo's download format) and title folders (a folder with
//   `code`, `content` and `meta`, whose own three folders it doesn't read); RefreshWorkerThread and ScanMLCPath read
//   the title folders installed in `<mlc>\usr\title\<type>\<id>`. StoreCacheFile writes each title's `titleId`,
//   `name` and `path` to title_list_cache.xml.
// - src/Cafe/TitleList/TitleId.h: a title id's type is the low byte of its high half: 00 a game, 02 a demo, 0E an
//   update, 0C a DLC. src/Cafe/TitleList/ParsedMetaXml.h: a title folder's meta\meta.xml has `title_id` (hex) and
//   `longname_en`, its line breaks read as spaces.
// - src/config/LaunchSettings.cpp: `-g` (`--game`) is the game to start, `-f` (`--fullscreen`) starts it full
//   screen. src/gui/wxgui/MainWindow.cpp: a game started with -g has no game list beside it, and closing its window
//   (MainWindow::OnClose) shuts the game down and ends Cemu.
// - Installs: src/resource/installer.nsi lists it as "Cemu", in %LOCALAPPDATA%\Cemu. The release zip unpacks to
//   `Cemu_<version>` (.github/workflows/deploy_release.yml). Scoop's games bucket: cemu.json, cemu-dev.json
//   (https://github.com/ScoopInstaller/Games/tree/master/bucket). WinGet: Cemu.Cemu
//   (https://github.com/microsoft/winget-pkgs/tree/master/manifests/c/Cemu/Cemu).

use super::{ArtKey, Install, Profile, Rom, args, resolve};
use crate::error::Result;
use crate::files::{file_name, folder_key, on_a_drive};
use crate::stores::read;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub static PROFILE: Profile = Profile {
    key: "cemu",
    name: "Cemu",
    exes: &["cemu.exe"],
    listed_as: &["cemu"],
    folders: &["cemu", "cemu-dev", "cemu.cemu"],
    games,
    args: start,
    platform,
};

const PLATFORM: &str = "Wii U";
/// libretro's thumbnails for the Wii U (https://github.com/libretro-thumbnails/Nintendo_-_Wii_U).
const SYSTEM: &str = "Nintendo - Wii U";
/// The files ScanGamePath lists.
const FILES: &[&str] = &["wud", "wux", "iso", "wua", "wuhb"];

/// `-f -g "<game>"`.
fn start(_: &Install, rom: &Rom) -> String {
    args::join(&["-f", "-g", &rom.path.to_string_lossy()])
}

/// A game file Cemu takes, and the .rpx and .elf programs it starts too (MainWindow::FileLoad).
fn platform(path: &Path) -> Option<&'static str> {
    let x = super::extension(path)?;
    (FILES.contains(&x.as_str()) || x == "rpx" || x == "elf").then_some(PLATFORM)
}

fn games(install: &Install) -> Result<Vec<Rom>> {
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    games_with(install, appdata.as_deref())
}

/// The games, with `appdata` as %APPDATA%.
fn games_with(install: &Install, appdata: Option<&Path>) -> Result<Vec<Rom>> {
    let Some(home) = home(install, appdata) else { return Ok(Vec::new()) };
    let Some(settings) = read::text(&home.join("settings.xml"))? else { return Ok(Vec::new()) };
    // CemuConfig::Load reads the root's elements when the file has no `content`.
    let content = first(&settings, "content").unwrap_or_else(|| settings.clone());
    let game_paths: Vec<PathBuf> = first(&content, "GamePaths")
        .map(|list| {
            elements(&list, "Entry").into_iter().filter_map(|(_, p)| resolve(install.dir(), &unescape(&p))).collect()
        })
        .unwrap_or_default();
    let mlc =
        text_of(&content, "mlc_path").and_then(|p| resolve(install.dir(), &p)).unwrap_or_else(|| home.join("mlc01"));
    let known = Known::read(&home)?;

    let mut out = Vec::new();
    for path in scan(&game_paths) {
        if known.is_other(&path) {
            continue;
        }
        let meta = path.is_dir().then(|| Meta::read(&path)).flatten();
        if meta.as_ref().is_some_and(|m| !m.is_game()) {
            continue;
        }
        out.push(rom(path, &known, meta));
    }
    // Only the types a game list shows: games and demos, not their updates and DLC.
    for kind in ["00050000", "00050002"] {
        for title in crate::files::subdirs(&mlc.join(r"usr\title").join(kind)) {
            if is_title_folder(&title) {
                let meta = Meta::read(&title);
                out.push(rom(title, &known, meta));
            }
        }
    }
    Ok(out)
}

/// The folder Cemu keeps its files in for the exe of `install` (see the top of this file). None without %APPDATA%.
fn home(install: &Install, appdata: Option<&Path>) -> Option<PathBuf> {
    let dir = install.dir();
    if dir.join("portable").is_dir() {
        return Some(dir.join("portable"));
    }
    if dir.join("settings.xml").is_file() {
        return Some(dir.to_path_buf());
    }
    appdata.map(|a| a.join("Cemu"))
}

/// The `Rom` for a title at `path`: Cemu's own name for it, else its meta.xml's, else its file's.
fn rom(path: PathBuf, known: &Known, meta: Option<Meta>) -> Rom {
    let title = known.names.get(&folder_key(&path)).cloned().or_else(|| meta.and_then(|m| m.name));
    // A title in the download format is its folder's `title.tmd`: the folder's name is the game's.
    let file = if file_name(&path).eq_ignore_ascii_case("title.tmd") {
        path.parent().map(file_name).unwrap_or_default()
    } else {
        super::stem(&path)
    };
    let mut names = vec![file.clone()];
    if let Some(t) = title.as_ref().filter(|t| **t != file) {
        names.push(t.clone());
    }
    Rom {
        title,
        platform: Some(PLATFORM.into()),
        art: ArtKey { systems: vec![SYSTEM.into()], names, local: None },
        ..Rom::new(path, None)
    }
}

/// The game files and title folders in `dirs` and the folders in them, as ScanGamePath finds them, A to Z. Stops at
/// `MAX_FILES` games and `MAX_DEPTH` folders down, as `files_in` does, so a drive's root given as a game folder
/// can't take the scan for ever.
fn scan(dirs: &[PathBuf]) -> Vec<PathBuf> {
    const MAX_FILES: usize = 20_000;
    const MAX_FOLDERS: usize = 10_000;
    const MAX_DEPTH: usize = 8;
    let mut out = Vec::new();
    let mut stack: Vec<(PathBuf, usize)> = dirs.iter().filter(|d| on_a_drive(d)).map(|d| (d.clone(), 0)).collect();
    let mut seen = HashSet::new();
    while let Some((dir, depth)) = stack.pop() {
        if !seen.insert(folder_key(&dir)) {
            continue;
        }
        if seen.len() > MAX_FOLDERS {
            log::warn!("discovery cemu: more than {MAX_FOLDERS} folders in its game paths; the rest is left out");
            break;
        }
        let Ok(listing) = std::fs::read_dir(&dir) else { continue };
        let title_folder = is_title_folder(&dir);
        if title_folder {
            out.push(dir.clone());
        }
        for e in listing.flatten() {
            let Ok(kind) = e.file_type() else { continue };
            let path = e.path();
            if kind.is_dir() {
                let own = ["code", "content", "meta"].iter().any(|n| file_name(&path).eq_ignore_ascii_case(n));
                if depth < MAX_DEPTH && !(title_folder && own) {
                    stack.push((path, depth + 1));
                }
            } else if is_game_file(&path) {
                out.push(path);
            }
            if out.len() >= MAX_FILES {
                log::warn!("discovery cemu: more than {MAX_FILES} games in {}; the rest is left out", dir.display());
                break;
            }
        }
        if out.len() >= MAX_FILES {
            break;
        }
    }
    out.sort_by_cached_key(|p| folder_key(p));
    out
}

fn is_game_file(path: &Path) -> bool {
    file_name(path).eq_ignore_ascii_case("title.tmd")
        || super::extension(path).is_some_and(|x| FILES.contains(&x.as_str()))
}

/// A title kept as files: a folder with `code`, `content` and `meta` in it.
fn is_title_folder(dir: &Path) -> bool {
    ["code", "content", "meta"].iter().all(|n| dir.join(n).is_dir())
}

/// A title id's type is a game's or a demo's (see the top of this file).
fn is_game_id(id: u64) -> bool {
    matches!((id >> 32) & 0xFF, 0x00 | 0x02)
}

/// What title_list_cache.xml says of the titles Cemu has found, by path in `folder_key` spelling.
#[derive(Default)]
struct Known {
    /// The paths of games and demos.
    games: HashSet<String>,
    /// Their names.
    names: HashMap<String, String>,
    /// The paths of updates and DLC.
    others: HashSet<String>,
}

impl Known {
    fn read(home: &Path) -> Result<Self> {
        let mut known = Known::default();
        let Some(text) = read::text(&home.join("title_list_cache.xml"))? else { return Ok(known) };
        for (attrs, body) in elements(&text, "title") {
            let Some(id) = attribute(&attrs, "titleId").and_then(|v| u64::from_str_radix(&v, 16).ok()) else {
                continue;
            };
            let Some(path) = text_of(&body, "path").filter(|p| !p.is_empty()) else { continue };
            let key = folder_key(Path::new(&path));
            if !is_game_id(id) {
                known.others.insert(key);
                continue;
            }
            if let Some(name) = text_of(&body, "name").filter(|n| !n.is_empty()) {
                known.names.insert(key.clone(), name);
            }
            known.games.insert(key);
        }
        Ok(known)
    }

    /// Cemu found only an update or a DLC at `path`. A .wua file holds a game and its updates under one path.
    fn is_other(&self, path: &Path) -> bool {
        let key = folder_key(path);
        self.others.contains(&key) && !self.games.contains(&key)
    }
}

/// A title folder's meta\meta.xml.
struct Meta {
    id: Option<u64>,
    name: Option<String>,
}

impl Meta {
    fn read(title: &Path) -> Option<Self> {
        let text = read::detail_text(&title.join(r"meta\meta.xml"))?;
        let menu = first(&text, "menu")?;
        let id = text_of(&menu, "title_id").and_then(|v| u64::from_str_radix(v.trim(), 16).ok());
        let name = text_of(&menu, "longname_en")
            .map(|n| n.split(['\r', '\n']).map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" "))
            .filter(|n| !n.is_empty());
        Some(Meta { id, name })
    }

    fn is_game(&self) -> bool {
        self.id.is_none_or(is_game_id)
    }
}

/// The first `<tag>` in `xml`, its inside as written (for an element that holds others).
fn first(xml: &str, tag: &str) -> Option<String> {
    elements(xml, tag).into_iter().next().map(|(_, inside)| inside)
}

/// The text of the first `<tag>` in `xml`, with XML's escapes undone.
fn text_of(xml: &str, tag: &str) -> Option<String> {
    first(xml, tag).map(|t| unescape(&t))
}

/// Each `<tag ...>...</tag>` in `xml`, in order: its attributes and its inside, as written. An empty `<tag/>` has
/// nothing inside. Cemu writes these files with pugixml, one element per tag and no CDATA.
fn elements(xml: &str, tag: &str) -> Vec<(String, String)> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(at) = rest.find(&open) {
        let after = &rest[at + open.len()..];
        // `<titleId` is another tag than `<title`.
        if !after.starts_with(['>', '/', ' ', '\t', '\r', '\n']) {
            rest = after;
            continue;
        }
        let Some(end) = after.find('>') else { break };
        let attrs = &after[..end];
        if let Some(attrs) = attrs.strip_suffix('/') {
            out.push((attrs.into(), String::new()));
            rest = &after[end + 1..];
            continue;
        }
        let inside = &after[end + 1..];
        let Some(stop) = inside.find(&close) else { break };
        out.push((attrs.into(), inside[..stop].into()));
        rest = &inside[stop + close.len()..];
    }
    out
}

/// `name="value"` among an element's attributes.
fn attribute(attrs: &str, name: &str) -> Option<String> {
    attrs.split_whitespace().find_map(|a| {
        let value = a.strip_prefix(name)?.strip_prefix('=')?;
        Some(unescape(value.trim_matches(['"', '\''])))
    })
}

/// XML text with its five named escapes and its numbered ones (`&#233;`, `&#xE9;`) undone. A `&` that starts none
/// of them stays as it is.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        // The longest escape, `&#x10FFFF;`, has 8 characters between `&` and `;`.
        let semi = tail.char_indices().take(10).find(|(_, c)| *c == ';').map(|(i, _)| i);
        if let Some((c, semi)) = semi.and_then(|i| Some((entity(&tail[1..i])?, i))) {
            out.push(c);
            rest = &tail[semi + 1..];
        } else {
            out.push('&');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

/// The character an XML escape between `&` and `;` stands for.
fn entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{put, scratch};
    use super::*;
    use std::fmt::Write;

    fn install(dir: &Path) -> Install {
        Install { profile: &PROFILE, exe: put(&dir.join("Cemu.exe"), "MZ") }
    }

    fn settings(game_paths: &[&Path], mlc: &str) -> String {
        let entries = game_paths.iter().fold(String::new(), |mut out, p| {
            let _ = write!(out, "<Entry>{}</Entry>", p.display());
            out
        });
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<content>\n<logflag>0</logflag>\n\
             <mlc_path>{mlc}</mlc_path>\n<GamePaths>{entries}</GamePaths>\n\
             <GameCache><Entry><path>D:\\gone.wux</path></Entry></GameCache>\n</content>\n"
        )
    }

    fn meta(id: &str, name: &str) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<menu type=\"complex\" access=\"777\">\n\
             <title_id type=\"hexBinary\" length=\"8\">{id}</title_id>\n\
             <longname_en type=\"string\" length=\"512\">{name}</longname_en>\n</menu>\n"
        )
    }

    /// A title folder with its meta.xml.
    fn title(dir: &Path, id: &str, name: &str) -> PathBuf {
        put(&dir.join(r"code\app.rpx"), "x");
        put(&dir.join(r"content\data.bin"), "x");
        put(&dir.join(r"meta\meta.xml"), &meta(id, name));
        dir.to_path_buf()
    }

    fn names(roms: &[Rom]) -> Vec<(PathBuf, Option<String>)> {
        roms.iter().map(|r| (r.path.clone(), r.title.clone())).collect()
    }

    #[test]
    fn reads_a_portable_cemus_game_folders_and_installed_titles() {
        let root = scratch("cemu");
        let cemu = install(&root.join("Cemu_2.6"));
        let home = cemu.dir().join("portable");
        let games = root.join("Wii U Games");
        let disc = put(&games.join("Mario Kart 8 (USA).wux"), "x");
        put(&games.join("readme.txt"), "x");
        let folder =
            title(&games.join(r"Zelda [ALZP01]"), "0005000010143500", "The Legend of Zelda\nBreath of the Wild");
        // The negative controls: an update beside its game, by its meta.xml and by Cemu's cache.
        title(&games.join(r"Zelda Update"), "0005000E10143500", "The Legend of Zelda Update");
        put(&games.join(r"Zelda DLC\title.tmd"), "x");
        let nus = put(&games.join(r"Pikmin 3\title.tmd"), "x");
        let installed =
            title(&home.join(r"mlc01\usr\title\00050000\10145c00"), "0005000010145C00", "Super Mario 3D World");
        title(&home.join(r"mlc01\usr\title\0005000e\10145c00"), "0005000E10145C00", "Update");
        put(&home.join("settings.xml"), &settings(&[&games], ""));
        let cache = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<title_list>\n\
             <title titleId=\"000500001010ec00\" version=\"0\"><name>Mario Kart 8 &amp; Friends</name>\
             <format>1</format><path>{}</path></title>\n\
             <title titleId=\"0005000c1012bc00\" version=\"0\"><name>Pikmin DLC</name><path>{}</path></title>\n\
             </title_list>\n",
            disc.display(),
            games.join(r"Zelda DLC\title.tmd").display().to_string().replace('\\', "/"),
        );
        put(&home.join("title_list_cache.xml"), &cache);
        // An %APPDATA%\Cemu that names another folder: the portable one wins.
        put(&root.join(r"AppData\Cemu\settings.xml"), &settings(&[&root.join("elsewhere")], ""));

        let roms = games_with(&cemu, Some(&root.join("AppData"))).unwrap();
        assert_eq!(
            names(&roms),
            [
                (disc.clone(), Some("Mario Kart 8 & Friends".into())),
                (nus, None),
                (folder, Some("The Legend of Zelda Breath of the Wild".into())),
                (installed, Some("Super Mario 3D World".into())),
            ]
        );
        assert_eq!(roms[0].platform.as_deref(), Some("Wii U"));
        assert_eq!(roms[0].art.systems, ["Nintendo - Wii U"]);
        assert_eq!(roms[0].art.names, ["Mario Kart 8 (USA)", "Mario Kart 8 & Friends"]);
        assert_eq!(roms[1].art.names, ["Pikmin 3"], "a title.tmd is named after its folder");
        assert_eq!(start(&cemu, &roms[0]), format!("-f -g \"{}\"", disc.display()));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_installed_cemu_keeps_its_files_in_appdata() {
        let root = scratch("cemu-appdata");
        let cemu = install(&root.join(r"Program Files\Cemu"));
        let appdata = root.join("AppData");
        assert!(games_with(&cemu, Some(&appdata)).unwrap().is_empty(), "no settings.xml anywhere: no games");
        let games = root.join(r"My Games\Wii U");
        let disc = put(&games.join("Splatoon (Europe).wua"), "x");
        let mlc = root.join("Wii U MLC");
        let installed = title(&mlc.join(r"usr\title\00050002\10101010"), "0005000210101010", "Demo &lt;1&gt;");
        put(&appdata.join(r"Cemu\settings.xml"), &settings(&[&games], &mlc.display().to_string()));
        let roms = games_with(&cemu, Some(&appdata)).unwrap();
        assert_eq!(names(&roms), [(disc, None), (installed, Some("Demo <1>".into()))]);
        // A settings.xml beside the exe (Cemu before 2.0-89) wins: it names no game folder.
        put(&cemu.dir().join("settings.xml"), &settings(&[], ""));
        assert!(games_with(&cemu, Some(&appdata)).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn reads_only_the_tag_asked_for() {
        let xml = "<title_list><title titleId=\"0005000010101010\"><name>A&#233;&#x42; &bogus; &amp;amp;</name></title>\
                   <titleIdOther>x</titleIdOther><title titleId='0005000E10101010'/></title_list>";
        let found = elements(xml, "title");
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(attribute(&found[0].0, "titleId").as_deref(), Some("0005000010101010"));
        assert_eq!(text_of(&found[0].1, "name").as_deref(), Some("AéB &bogus; &amp;"));
        assert_eq!(first(&found[0].1, "name").as_deref(), Some("A&#233;&#x42; &bogus; &amp;amp;"), "as written");
        assert_eq!(attribute(&found[1].0, "titleId").as_deref(), Some("0005000E10101010"));
        assert!(is_game_id(0x0005_0000_1010_1010) && !is_game_id(0x0005_000E_1010_1010));
        assert_eq!(platform(Path::new(r"D:\Wii U\Game.WUX")), Some("Wii U"));
        assert_eq!(platform(Path::new(r"D:\Wii U\Game.nsp")), None);
    }
}
