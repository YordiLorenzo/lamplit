// Azahar, and Lime3DS, the emulator Azahar continues: their game list is the games in the game folders the player
// added (the "Add New Game Directory" entries of the game list), each read with its subfolders when the player chose
// to. Both keep the same qt-config.ini and take the same command line, by their code below; Lime3DS's own folder in
// %APPDATA% is its name.
//
// Sources: Azahar's code (https://github.com/azahar-emu/azahar, master on 2026-11-28) and Lime3DS's last release,
// 2119.1 (https://github.com/Lime3DS/lime3ds-archive, tag 2119.1):
// - src/common/file_util.cpp, SetUserPath: on Windows the user folder is `user` beside the exe when it is there (the
//   portable one), else %APPDATA%\Azahar (src/common/common_paths.h, EMU_DATA_DIR; "Lime3DS" in Lime3DS), with the
//   config in its `config` folder (CONFIG_DIR).
// - src/citra_qt/configuration/config.h and config.cpp (src/lime_qt/ in Lime3DS): `qt-config.ini`, a QSettings INI
//   file; QtConfig::ReadPathValues reads the array `gamedirs` of the group Paths in UI, each with `path` and
//   `deep_scan`. QSettings writes them as `Paths\gamedirs\<n>\path` in [UI], and its values escaped
//   (https://github.com/qt/qtbase, src/corelib/io/qsettings.cpp, iniEscapedString). The entries INSTALLED and SYSTEM
//   stand for the titles installed in its emulated SD card and NAND, which Lamplit doesn't read.
// - src/citra_qt/game_list_worker.cpp, GameListWorker::run: a folder is read with its subfolders (256 deep) when
//   deep_scan is on, else only its own files. src/citra_qt/game_list.cpp: supported_file_extensions, the file types
//   it lists (Lime3DS lists fewer: no .bcci, .bcxi, .z3dsx, .zcci or .zcxi).
// - src/citra_qt/citra_qt.cpp, the GMainWindow constructor (src/lime_qt/lime_qt.cpp in Lime3DS): `-f`
//   (`--fullscreen`) starts the game full screen, and the last argument is the game. Azahar quits when its window is
//   closed (GMainWindow::closeEvent). Lime3DS 2118 and older took the game after `-g`, which is the GDB port from
//   2119 on; Lamplit starts Lime3DS as 2119 does.
// - src/citra_meta/CMakeLists.txt: azahar.exe (src/lime/CMakeLists.txt: lime3ds.exe); azahar-room.exe and
//   lime3ds-room.exe are its multiplayer room servers, not the emulator. src/installer/citra.nsi (lime3ds.nsi): the
//   installer lists it as "Azahar" ("Lime3DS"), or with " (User)" after it.
// - Scoop: the "azahar" and "lime3ds" manifests (https://github.com/ScoopInstaller/Games); WinGet: AzaharEmu.Azahar
//   and AzaharEmu.Azahar.MSYS2 (https://github.com/microsoft/winget-pkgs, manifests/a/AzaharEmu/Azahar). Their
//   archives unpack to azahar-windows-<build>-<version> and lime3ds-<version>-windows-<build>.

use super::{ArtKey, Install, Profile, Rom, args, extension, files_in, resolve};
use crate::error::Result;
use crate::files::file_name;
use crate::stores::read;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub static PROFILE: Profile = Profile {
    key: "azahar",
    name: "Azahar",
    exes: &["azahar.exe", "lime3ds.exe"],
    listed_as: &["azahar", "lime3ds"],
    folders: &["azahar", "lime3ds", "azaharemu.azahar", "azaharemu.azahar.msys2"],
    games,
    args: start,
    platform,
};

const AZAHAR_TYPES: &[&str] =
    &["3ds", "3dsx", "app", "axf", "bcci", "bcxi", "cci", "cxi", "elf", "z3dsx", "zcci", "zcxi"];
const LIME3DS_TYPES: &[&str] = &["3ds", "3dsx", "elf", "axf", "cci", "cxi", "app"];

/// `-f "<rom>"`.
fn start(_: &Install, rom: &Rom) -> String {
    args::join(&["-f", &rom.path.to_string_lossy()])
}

fn platform(path: &Path) -> Option<&'static str> {
    AZAHAR_TYPES.contains(&extension(path)?.as_str()).then_some("Nintendo 3DS")
}

fn is_lime3ds(install: &Install) -> bool {
    file_name(&install.exe).eq_ignore_ascii_case("lime3ds.exe")
}

fn games(install: &Install) -> Result<Vec<Rom>> {
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    games_with(install, appdata.as_deref())
}

/// The games in its game folders, with `appdata` as %APPDATA%.
fn games_with(install: &Install, appdata: Option<&Path>) -> Result<Vec<Rom>> {
    let portable = install.dir().join("user");
    let user = if read::is_dir(&portable)? {
        portable
    } else {
        let Some(appdata) = appdata else { return Ok(Vec::new()) };
        appdata.join(if is_lime3ds(install) { "Lime3DS" } else { "Azahar" })
    };
    let Some(text) = read::text(&user.join(r"config\qt-config.ini"))? else { return Ok(Vec::new()) };
    let types = if is_lime3ds(install) { LIME3DS_TYPES } else { AZAHAR_TYPES };
    let mut out = Vec::new();
    for (folder, deep) in game_dirs(&text) {
        // INSTALLED and SYSTEM aren't folders. A relative path is in Azahar's working folder, its own when Lamplit
        // starts it.
        if folder == "INSTALLED" || folder == "SYSTEM" {
            continue;
        }
        let Some(folder) = resolve(install.dir(), &folder) else { continue };
        for path in files_in(&[folder], deep, types) {
            let mut rom = Rom::new(path, Some("Nintendo 3DS"));
            rom.art = ArtKey {
                systems: vec!["Nintendo - Nintendo 3DS".into()],
                names: vec![super::stem(&rom.path)],
                local: None,
            };
            out.push(rom);
        }
    }
    Ok(out)
}

/// The game folders in qt-config.ini, each with whether its subfolders are read, in their order.
fn game_dirs(text: &str) -> Vec<(String, bool)> {
    let ui = section(text, "UI");
    let size = ui.get(r"Paths\gamedirs\size").and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
    (1..=size)
        .filter_map(|i| {
            let path = ui.get(&format!(r"Paths\gamedirs\{i}\path"))?.clone();
            let deep = ui.get(&format!(r"Paths\gamedirs\{i}\deep_scan")).is_some_and(|v| v == "true");
            Some((path, deep))
        })
        .collect()
}

/// The keys and values of `[name]` in a QSettings INI file, the values unescaped.
fn section(text: &str, name: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut current = "";
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('[') {
            current = rest.strip_suffix(']').unwrap_or(rest);
        } else if current == name
            && let Some((key, value)) = line.split_once('=')
        {
            out.insert(key.trim().to_string(), unescape(value));
        }
    }
    out
}

/// A value as QSettings writes it (iniEscapedString): in double quotes when it holds `;`, `,` or `=` or ends in a
/// space, with `\\`, `\"`, `\xHHHH` and C's letter escapes (`\n`).
fn unescape(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.trim().chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {}
            '\\' => match chars.next() {
                Some('x') => {
                    let mut code = 0;
                    while let Some(d) = chars.peek().and_then(|d| d.to_digit(16)) {
                        code = code * 16 + d;
                        chars.next();
                    }
                    out.extend(char::from_u32(code));
                }
                Some('a') => out.push('\x07'),
                Some('b') => out.push('\x08'),
                Some('f') => out.push('\x0c'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('v') => out.push('\x0b'),
                Some(other) => out.push(other),
                None => {}
            },
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::tests::{put, scratch};
    use super::*;

    fn install(dir: &Path, exe: &str) -> Install {
        Install { profile: &PROFILE, exe: put(&dir.join(exe), "MZ") }
    }

    /// qt-config.ini as Azahar writes it: the special folders first, then two of the player's.
    fn config(flat: &Path, deep: &Path) -> String {
        let q = |p: &Path| p.to_string_lossy().replace('\\', "/");
        [
            "[Controls]",
            "profile=0",
            "",
            "[UI]",
            r"Paths\gamedirs\1\deep_scan=false",
            r"Paths\gamedirs\1\deep_scan\default=true",
            r"Paths\gamedirs\1\expanded=true",
            r"Paths\gamedirs\1\path=INSTALLED",
            r"Paths\gamedirs\2\path=SYSTEM",
            r"Paths\gamedirs\3\deep_scan=false",
            format!(r"Paths\gamedirs\3\path={}", q(flat)).as_str(),
            r"Paths\gamedirs\4\deep_scan=true",
            r"Paths\gamedirs\4\deep_scan\default=false",
            format!(r#"Paths\gamedirs\4\path="{}""#, q(deep)).as_str(),
            r"Paths\gamedirs\size=4",
            "fullscreen=false",
        ]
        .join("\n")
    }

    /// Two game folders: one read flat, one with its subfolders; a name with `,` is quoted by QSettings.
    fn folders(root: &Path) -> (PathBuf, PathBuf, Vec<PathBuf>) {
        let flat = root.join("3DS");
        let deep = root.join("More, 3DS");
        let a = put(&flat.join("Racer (USA).3ds"), "x");
        put(&flat.join(r"sub\Hidden (USA).3ds"), "x");
        put(&flat.join("notes.txt"), "x");
        let b = put(&deep.join(r"RPG\Quest (Europe).cci"), "x");
        let c = put(&deep.join("Packed (Japan).zcci"), "x");
        (flat, deep, vec![a, c, b])
    }

    #[test]
    fn reads_a_portable_azahars_game_folders() {
        let root = scratch("azahar");
        let azahar = install(&root.join("azahar-windows-msvc-2127.0.1"), "azahar.exe");
        let (flat, deep, files) = folders(&root);
        put(&azahar.dir().join(r"user\config\qt-config.ini"), &config(&flat, &deep));
        let roms = games_with(&azahar, None).unwrap();
        assert_eq!(roms.iter().map(|r| r.path.clone()).collect::<Vec<_>>(), files);
        assert_eq!(roms[0].platform.as_deref(), Some("Nintendo 3DS"));
        assert_eq!(roms[0].art.systems, ["Nintendo - Nintendo 3DS"]);
        assert_eq!(roms[0].art.names, ["Racer (USA)"]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_installed_azahar_or_lime3ds_keeps_its_config_in_appdata() {
        let root = scratch("azahar-appdata");
        let appdata = root.join("AppData");
        let (flat, deep, files) = folders(&root);
        let azahar = install(&root.join(r"Program Files\Azahar"), "azahar.exe");
        assert!(games_with(&azahar, Some(&appdata)).unwrap().is_empty(), "no qt-config.ini: no games");
        put(&appdata.join(r"Lime3DS\config\qt-config.ini"), &config(&flat, &deep));
        assert!(games_with(&azahar, Some(&appdata)).unwrap().is_empty(), "Lime3DS's folder isn't Azahar's");
        let lime = install(&root.join(r"Program Files\Lime3DS"), "lime3ds.exe");
        // Lime3DS doesn't list .zcci files.
        let roms = games_with(&lime, Some(&appdata)).unwrap();
        assert_eq!(roms.iter().map(|r| r.path.clone()).collect::<Vec<_>>(), [files[0].clone(), files[2].clone()]);
        put(&appdata.join(r"Azahar\config\qt-config.ini"), &config(&flat, &deep));
        assert_eq!(games_with(&azahar, Some(&appdata)).unwrap().len(), 3);
        // A `user` folder beside the exe makes it portable: %APPDATA% isn't read then.
        std::fs::create_dir_all(azahar.dir().join("user")).unwrap();
        assert!(games_with(&azahar, Some(&appdata)).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn reads_qsettings_values_and_only_the_game_folders() {
        assert_eq!(unescape(r#""D:/Games, 3DS""#), "D:/Games, 3DS");
        assert_eq!(unescape(r"C:\\Users\\x\xe9t\x20"), "C:\\Users\\xét ");
        // The same keys outside [UI] aren't the game list.
        assert!(game_dirs("[Paths]\nPaths\\gamedirs\\1\\path=D:/3DS\nPaths\\gamedirs\\size=1\n").is_empty());
        assert_eq!(
            game_dirs("[UI]\nPaths\\gamedirs\\1\\path=D:/3DS\nPaths\\gamedirs\\size=1\n"),
            [("D:/3DS".into(), false)]
        );
    }

    #[test]
    fn starts_one_game_full_screen() {
        let azahar = Install { profile: &PROFILE, exe: PathBuf::from(r"C:\Program Files\Azahar\azahar.exe") };
        let rom = Rom::new(PathBuf::from(r"D:\My Games\3DS\Racer (USA).3ds"), Some("Nintendo 3DS"));
        assert_eq!(start(&azahar, &rom), r#"-f "D:\My Games\3DS\Racer (USA).3ds""#);
        assert_eq!(platform(Path::new(r"D:\3DS\Racer.CCI")), Some("Nintendo 3DS"));
        assert_eq!(platform(Path::new(r"D:\3DS\Racer.cia")), None, "a .cia is installed, not started");
    }
}
