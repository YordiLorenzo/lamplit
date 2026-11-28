// Dolphin: its game list is the files in the folders its Dolphin.ini names, and Dolphin tells a GameCube game from a
// Wii game by the file's header.
//
// Sources, Dolphin's code (https://github.com/dolphin-emu/dolphin, master at 44a1e00 on 2026-11-28):
// - Source/Core/UICommon/UICommon.cpp, SetUserDirectory: on Windows the user folder is `User` beside the exe when
//   `portable.txt` is there or HKCU\Software\Dolphin Emulator's LocalUserConfig is set, else that key's
//   UserConfigPath, else Documents\Dolphin Emulator when it exists, else %APPDATA%\Dolphin Emulator.
//   Common/CommonPaths.h: the settings are `Config\Dolphin.ini` in the user folder.
// - Core/Config/MainSettings.cpp, GetIsoPaths: `[General]` holds the number of game folders in `ISOPaths` and the
//   folders in `ISOPath0`, `ISOPath1`...; Core/Config/UISettings.cpp: `RecursiveISOPaths` reads their subfolders too.
// - UICommon/GameFileCache.cpp, FindAllGamePaths: the file types of its game list; DolphinQt/GameList/GameTracker.cpp
//   takes only `hif_000000.nfs` of a game's .nfs files.
// - DiscIO/Blob.cpp, CreateBlobReader: a compressed image starts with its format's magic word (CISOBlob.h,
//   CompressedBlob.h, TGCBlob.h, WbfsBlob.h, WIABlob.h, NFSBlob.h), else the file is a plain disc image.
//   DiscIO/Volume.cpp, TryCreateDisc, and DiscUtils.h: a Wii disc's header holds 0x5D1C9EA3 at 0x18, a GameCube
//   disc's 0xC2339F3D at 0x1C; TryCreateWAD: a WAD (a Wii channel) holds 0x00204973 or 0x00206962 at 0x02.
//   CompressedBlob.h and DolphinQt/ConvertDialog.cpp: a GCZ's `sub_type` is 1 for a Wii disc, 0 for a GameCube disc.
//   docs/WiaAndRvz.md: a WIA or RVZ file keeps the disc's header at 0x58. A WBFS or NFS file holds a Wii disc, a TGC
//   a GameCube disc. Core/Boot/DolReader.cpp and ElfReader.cpp: a DOL or ELF is a Wii program when its code holds
//   the instruction that sets HID4 (0x7C13FBA6 under the mask 0xFC1FFFFF).
// - DiscIO/GameModDescriptor.cpp: a .json is a game mod when its `type` is "dolphin-game-mod-descriptor" and its
//   `version` 1; `base-file` is the game it changes, relative to the .json, and `display-name` its title.
// - UICommon/CommandLineParse.cpp and DolphinQt/Main.cpp: `-b` (batch) hides the main window, and Dolphin quits when
//   the game stops (DolphinQt/MainWindow.cpp, OnStopComplete); `-e` names the file; `-C <System>.<Section>.<Key>=
//   <Value>` sets a setting for this run only, "Dolphin" being Dolphin.ini (Common/Config/Config.cpp).
//   MainSettings.cpp: `Display.Fullscreen`, and `Interface.ConfirmStop`, which asks before a stop.
//   DolphinQt/RenderWidget.cpp: closing the game's window stops the game.

use super::{Install, Profile, Rom, args, files_in, ini, resolve};
use crate::error::Result;
use crate::files::{file_name, on_a_drive, read_text};
use std::io::Read;
use std::path::{Path, PathBuf};
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

pub static PROFILE: Profile = Profile {
    key: "dolphin",
    name: "Dolphin",
    // The installer (Installer/Installer.nsi of 5.0) and the 7z builds (ScoopInstaller's games bucket, dolphin.json).
    exes: &["dolphin.exe"],
    // The installer's DisplayName, "Dolphin".
    listed_as: &["dolphin"],
    // Scoop's dolphin and dolphin-dev, WinGet's DolphinEmulator.Dolphin, and the 7z's Dolphin-x64 folder.
    folders: &["dolphin", "dolphin-dev", "dolphinemulator.dolphin"],
    games,
    args: start,
    platform: |path| console(path).map(Console::name),
};

const EXTENSIONS: &[&str] =
    &["gcm", "tgc", "bin", "iso", "ciso", "gcz", "wbfs", "wia", "rvz", "nfs", "wad", "dol", "elf", "json"];

/// `-b -C Dolphin.Display.Fullscreen=True -C Dolphin.Interface.ConfirmStop=False -e "<rom>"`.
fn start(_: &Install, rom: &Rom) -> String {
    let rom = rom.path.to_string_lossy();
    let fullscreen = "Dolphin.Display.Fullscreen=True";
    args::join(&["-b", "-C", fullscreen, "-C", "Dolphin.Interface.ConfirmStop=False", "-e", &rom])
}

/// Where Dolphin may keep its user folder other than beside its exe.
#[derive(Default)]
struct Places {
    /// HKCU\Software\Dolphin Emulator's LocalUserConfig is set.
    local: bool,
    /// Its UserConfigPath.
    user_config_path: Option<PathBuf>,
    documents: Option<PathBuf>,
    appdata: Option<PathBuf>,
}

fn games(install: &Install) -> Result<Vec<Rom>> {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Dolphin Emulator").ok();
    let places = Places {
        local: key.as_ref().and_then(|k| k.get_value::<u32, _>("LocalUserConfig").ok()).is_some_and(|v| v != 0),
        user_config_path: key
            .and_then(|k| k.get_value::<String, _>("UserConfigPath").ok())
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .filter(|p| crate::files::on_a_drive(p)),
        documents: crate::win::captures::documents().ok(),
        appdata: std::env::var_os("APPDATA").map(PathBuf::from),
    };
    games_with(install, &places)
}

/// Dolphin's user folder, in SetUserDirectory's order.
fn user_dir(dir: &Path, places: &Places) -> PathBuf {
    let beside = dir.join("User");
    if places.local || dir.join("portable.txt").is_file() {
        return beside;
    }
    if let Some(path) = &places.user_config_path {
        return path.clone();
    }
    let documents = places.documents.as_ref().map(|d| d.join("Dolphin Emulator"));
    if let Some(d) = documents.filter(|d| d.is_dir()) {
        return d;
    }
    places.appdata.as_ref().map_or(beside, |a| a.join("Dolphin Emulator"))
}

fn games_with(install: &Install, places: &Places) -> Result<Vec<Rom>> {
    let dir = install.dir();
    let config = user_dir(dir, places).join(r"Config\Dolphin.ini");
    if !on_a_drive(&config) {
        return Ok(Vec::new());
    }
    let Some(text) = crate::stores::read::text(&config)? else { return Ok(Vec::new()) };
    let general = ini::section(&text, "General");
    let count: usize =
        general.iter().find(|(k, _)| k.eq_ignore_ascii_case("ISOPaths")).and_then(|(_, n)| n.parse().ok()).unwrap_or(0);
    // ISOPath<n> for each n below the count, read from the keys there are (a damaged count can't make a long loop).
    let mut numbered: Vec<(usize, PathBuf)> = general
        .iter()
        .filter_map(|(k, v)| {
            let number = k.get(..7).filter(|p| p.eq_ignore_ascii_case("ISOPath")).and(k.get(7..))?;
            let n: usize = number.parse().ok().filter(|n| *n < count)?;
            Some((n, resolve(dir, v)?))
        })
        .collect();
    numbered.sort_by_key(|(n, _)| *n);
    let folders: Vec<PathBuf> = numbered.into_iter().map(|(_, p)| p).collect();
    let recursive = ini::is_true(ini::value(&text, "General", "RecursiveISOPaths"));
    Ok(files_in(&folders, recursive, EXTENSIONS).into_iter().filter_map(rom).collect())
}

/// The game at `path`, None when Dolphin's list would leave it out.
fn rom(path: PathBuf) -> Option<Rom> {
    let kind = super::extension(&path)?;
    if kind == "nfs" && !file_name(&path).eq_ignore_ascii_case("hif_000000.nfs") {
        return None;
    }
    if kind == "json" {
        let descriptor = game_mod(&path)?;
        let console = console(&descriptor.base)?;
        let mut rom = Rom::of(path, console.name(), console.system());
        rom.art.names.push(super::stem(&descriptor.base));
        rom.title = descriptor.title;
        return Some(rom);
    }
    let console = console(&path)?;
    Some(Rom::of(path, console.name(), console.system()))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Console {
    GameCube,
    Wii,
}

impl Console {
    fn name(self) -> &'static str {
        match self {
            Console::GameCube => "GameCube",
            Console::Wii => "Wii",
        }
    }

    /// libretro's name of the system (https://github.com/libretro-thumbnails/Nintendo_-_GameCube, Nintendo_-_Wii).
    fn system(self) -> &'static str {
        match self {
            Console::GameCube => "Nintendo - GameCube",
            Console::Wii => "Nintendo - Wii",
        }
    }
}

/// What the file at `path` is for, as Dolphin tells it (see the top of this file); None for a file Dolphin can't
/// start. A game mod is for its base game's console.
fn console(path: &Path) -> Option<Console> {
    match super::extension(path)?.as_str() {
        "wad" => wad(path),
        "dol" | "elf" => program(path),
        "json" => console(&game_mod(path)?.base),
        _ => disc(path),
    }
}

fn disc(path: &Path) -> Option<Console> {
    const CISO: u32 = 0x4F53_4943;
    const GCZ: u32 = 0xB10B_C001;
    const TGC: u32 = 0xA238_0FAE;
    const WBFS: u32 = 0x5346_4257;
    const WIA: u32 = 0x0141_4957;
    const RVZ: u32 = 0x015A_5652;
    const NFS: u32 = 0x5347_4745;
    let head = head(path, 0x8020)?;
    let header = match le32(&head, 0)? {
        CISO => 0x8000,
        GCZ => {
            return match le32(&head, 4)? {
                0 => Some(Console::GameCube),
                1 => Some(Console::Wii),
                _ => None,
            };
        }
        TGC => return Some(Console::GameCube),
        WBFS | NFS => return Some(Console::Wii),
        WIA | RVZ => 0x58,
        _ => 0,
    };
    if be32(&head, header + 0x18) == Some(0x5D1C_9EA3) {
        Some(Console::Wii)
    } else if be32(&head, header + 0x1C) == Some(0xC233_9F3D) {
        Some(Console::GameCube)
    } else {
        None
    }
}

fn wad(path: &Path) -> Option<Console> {
    let magic = be32(&head(path, 6)?, 2)?;
    matches!(magic, 0x0020_4973 | 0x0020_6962).then_some(Console::Wii)
}

/// A DOL or ELF. Dolphin looks for the HID4 instruction in the code sections; the whole file at every fourth byte is
/// close to that without parsing either format, as both keep their sections 4-byte aligned.
fn program(path: &Path) -> Option<Console> {
    let bytes = std::fs::read(path).ok()?;
    if super::extension(path).as_deref() == Some("elf") && !bytes.starts_with(b"\x7fELF") {
        return None;
    }
    let wii = bytes.chunks_exact(4).any(|w| u32::from_be_bytes([w[0], w[1], w[2], w[3]]) & 0xFC1F_FFFF == 0x7C13_FBA6);
    Some(if wii { Console::Wii } else { Console::GameCube })
}

/// A game mod's base game and title.
struct GameMod {
    base: PathBuf,
    title: Option<String>,
}

fn game_mod(path: &Path) -> Option<GameMod> {
    let json: serde_json::Value = serde_json::from_str(&read_text(path)?).ok()?;
    if json["type"] != "dolphin-game-mod-descriptor" || json["version"].as_f64() != Some(1.0) {
        return None;
    }
    let base = resolve(path.parent()?, json["base-file"].as_str()?)?;
    // A base game on a server is never read: Windows would sign in to it with the player's account. A mod of a mod
    // isn't one Dolphin starts (Core/Boot/Boot.cpp takes a disc or a program as the base).
    if !on_a_drive(&base) || super::extension(&base).as_deref() == Some("json") {
        return None;
    }
    let title = json["display-name"].as_str().filter(|t| !t.is_empty()).map(Into::into);
    Some(GameMod { base, title })
}

/// The first `n` bytes of the file, fewer for a shorter file.
fn head(path: &Path, n: u64) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    std::fs::File::open(path).ok()?.take(n).read_to_end(&mut out).ok()?;
    Some(out)
}

fn le32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{put, scratch};
    use super::*;

    fn write(path: &Path, bytes: &[u8]) -> PathBuf {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
        path.to_path_buf()
    }

    /// A disc image whose header, at `at`, holds the magic word of `console`, after `magic` (a format's own).
    fn image(magic: &[u8], at: usize, console: Console) -> Vec<u8> {
        let mut b = vec![0; at + 0x20];
        b[..magic.len()].copy_from_slice(magic);
        match console {
            Console::Wii => b[at + 0x18..at + 0x1C].copy_from_slice(&0x5D1C_9EA3_u32.to_be_bytes()),
            Console::GameCube => b[at + 0x1C..at + 0x20].copy_from_slice(&0xC233_9F3D_u32.to_be_bytes()),
        }
        b
    }

    fn install(dir: &Path) -> Install {
        Install { profile: &PROFILE, exe: put(&dir.join("Dolphin.exe"), "MZ") }
    }

    fn consoles(roms: &[Rom]) -> Vec<(String, &str)> {
        roms.iter().map(|r| (file_name(&r.path), r.platform.as_deref().unwrap_or_default())).collect()
    }

    #[test]
    fn reads_a_portable_dolphins_game_folders_and_tells_gamecube_from_wii() {
        let root = scratch("dolphin");
        let emu = root.join("Dolphin-x64");
        let dolphin = install(&emu);
        put(&emu.join("portable.txt"), "");
        let games = root.join("My Games");
        write(&games.join("Racer (USA).iso"), &image(b"", 0, Console::GameCube));
        write(&games.join("Party (Europe).rvz"), &image(b"RVZ\x01", 0x58, Console::Wii));
        write(&games.join("Fighter (USA).gcz"), &[0x01, 0xC0, 0x0B, 0xB1, 1, 0, 0, 0]);
        write(&games.join("Cube (Japan).gcz"), &[0x01, 0xC0, 0x0B, 0xB1, 0, 0, 0, 0]);
        write(&games.join("Sports (USA).wbfs"), b"WBFS\0\0\0\0");
        write(&games.join("Demo.ciso"), &image(b"CISO", 0x8000, Console::GameCube));
        write(&games.join(r"Shop\hif_000000.nfs"), b"EGGS");
        // The negative controls: a .iso that is no disc, a file type Dolphin doesn't list, the second part of an NFS
        // game, and a game in a subfolder while RecursiveISOPaths is off.
        write(&games.join("Not a disc.iso"), &[0; 0x40]);
        put(&games.join("readme.txt"), "x");
        write(&games.join(r"Shop\hif_000001.nfs"), b"EGGS");
        write(&games.join(r"Deeper\Hidden (USA).iso"), &image(b"", 0, Console::Wii));
        let ini = format!(
            "[General]\nISOPaths = 2\nISOPath0 = {}\nISOPath1 = {}\nRecursiveISOPaths = False\n",
            games.display(),
            games.join("Shop").display()
        );
        put(&emu.join(r"User\Config\Dolphin.ini"), &ini);
        let roms = games_with(&dolphin, &Places::default()).unwrap();
        assert_eq!(
            consoles(&roms),
            [
                ("Cube (Japan).gcz".into(), "GameCube"),
                ("Demo.ciso".into(), "GameCube"),
                ("Fighter (USA).gcz".into(), "Wii"),
                ("Party (Europe).rvz".into(), "Wii"),
                ("Racer (USA).iso".into(), "GameCube"),
                ("hif_000000.nfs".into(), "Wii"),
                ("Sports (USA).wbfs".into(), "Wii"),
            ]
        );
        let racer = roms.iter().find(|r| file_name(&r.path) == "Racer (USA).iso").unwrap();
        assert_eq!(racer.art.systems, ["Nintendo - GameCube"]);
        assert_eq!(racer.art.names, ["Racer (USA)"]);
        let line = start(&dolphin, racer);
        assert_eq!(
            line,
            format!(
                "-b -C Dolphin.Display.Fullscreen=True -C Dolphin.Interface.ConfirmStop=False -e \"{}\"",
                racer.path.display()
            )
        );
        // A count of one reads ISOPath0 alone.
        put(&emu.join(r"User\Config\Dolphin.ini"), &ini.replace("ISOPaths = 2", "ISOPaths = 1"));
        assert!(
            games_with(&dolphin, &Places::default()).unwrap().iter().all(|r| file_name(&r.path) != "hif_000000.nfs")
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_installed_dolphin_keeps_its_user_folder_where_set_user_directory_says() {
        let root = scratch("dolphin-installed");
        let dolphin = install(&root.join(r"Program Files\Dolphin"));
        let games = root.join("GC");
        write(&games.join(r"Sub\Racer (USA).gcm"), &image(b"", 0, Console::GameCube));
        let ini = format!("[General]\nISOPaths = 1\nISOPath0 = {}\nRecursiveISOPaths = True\n", games.display());
        let appdata = root.join("AppData");
        let documents = root.join("Documents");
        let mut places =
            Places { appdata: Some(appdata.clone()), documents: Some(documents.clone()), ..Places::default() };
        assert!(games_with(&dolphin, &places).unwrap().is_empty(), "no Dolphin.ini anywhere: no games");
        put(&appdata.join(r"Dolphin Emulator\Config\Dolphin.ini"), &ini);
        assert_eq!(games_with(&dolphin, &places).unwrap().len(), 1, "in %APPDATA%, read with its subfolders");
        // Documents\Dolphin Emulator, from before Dolphin moved to %APPDATA%, comes first when it is there.
        put(&documents.join(r"Dolphin Emulator\Config\Dolphin.ini"), "[General]\nISOPaths = 0\n");
        assert!(games_with(&dolphin, &places).unwrap().is_empty());
        // The registry's UserConfigPath comes before both.
        places.user_config_path = Some(appdata.join("Dolphin Emulator"));
        assert_eq!(games_with(&dolphin, &places).unwrap().len(), 1);
        // LocalUserConfig takes the User folder beside the exe, which has no Dolphin.ini here.
        places.local = true;
        assert!(games_with(&dolphin, &places).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_game_mod_and_homebrew_get_their_console_from_their_contents() {
        let root = scratch("dolphin-mod");
        let base = write(&root.join("Kart (USA).iso"), &image(b"", 0, Console::Wii));
        let text = r#"{"type": "dolphin-game-mod-descriptor", "version": 1, "base-file": "Kart (USA).iso",
            "display-name": "Kart Remix"}"#;
        let game = rom(put(&root.join("Kart Remix.json"), text)).unwrap();
        assert_eq!(game.platform.as_deref(), Some("Wii"));
        assert_eq!(game.title.as_deref(), Some("Kart Remix"));
        assert_eq!(game.art.names, ["Kart Remix", "Kart (USA)"]);
        // Any other JSON is no game, and neither is a mod whose base game is on a server.
        assert!(rom(put(&root.join("settings.json"), r#"{"type": "theme"}"#)).is_none());
        let remote =
            r#"{"type": "dolphin-game-mod-descriptor", "version": 1, "base-file": "\\\\nas\\games\\Kart.iso"}"#;
        assert!(rom(put(&root.join("Remote.json"), remote)).is_none());
        assert_eq!(console(&base), Some(Console::Wii));
        // Homebrew: the HID4 instruction makes it a Wii program.
        let wii = write(&root.join("boot.dol"), &[0, 0, 0, 0, 0x7C, 0x13, 0xFB, 0xA6]);
        let gamecube = write(&root.join("cube.dol"), &[0, 0, 0, 0, 0x7C, 0x13, 0xFB, 0xA7]);
        assert_eq!((console(&wii), console(&gamecube)), (Some(Console::Wii), Some(Console::GameCube)));
        assert_eq!(console(&write(&root.join("tool.elf"), b"MZ\0\0")), None, "an .elf that is no ELF");
        assert_eq!(console(&write(&root.join("Channel.wad"), &[0, 0x20, 0, 0x20, 0x49, 0x73])), Some(Console::Wii));
        let _ = std::fs::remove_dir_all(root);
    }
}
