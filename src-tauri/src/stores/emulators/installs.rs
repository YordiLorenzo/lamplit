// Where the known emulators are installed. Emulators come as installers and as portable folders, through Scoop and
// WinGet, or unpacked wherever the player chose, so Lamplit looks in every place Windows or a package manager records
// an install, and in the folders players keep them in (docs/emulators.md, "How an emulator is found"). A place that
// reads the registry or the environment hands what it read to a function of its own, which the tests call with
// scratch folders.

use super::{Install, PROFILES, Profile, Settings, files_in, shortcut};
use crate::files::{file_name, folder_key, local_app_data, on_a_drive, read_text, subdirs};
use crate::stores::Installed;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

/// Every known emulator's exe found on this PC, once each, and the known ones the player added by hand. The places
/// Windows records come first, then the package managers', then the common folders: an exe found in several keeps
/// the path the first one gives.
pub fn find(installed: &Installed, settings: &Settings) -> Vec<Install> {
    let mut exes = Vec::new();
    exes.extend(from_programs(installed));
    exes.extend(app_paths());
    exes.extend(installed.game_exes.iter().cloned());
    exes.extend(start_menu());
    exes.extend(scoop());
    exes.extend(winget());
    exes.extend(common_folders(&program_folders(), &installed.drives));
    exes.extend(settings.added.iter().map(|a| a.exe.clone()));
    installs(exes)
}

/// The exes among `exes` that are a known emulator's and exist, each as the exe it stands for (`real_exe`), once
/// per file, in their order. Two paths to one file count once: a Scoop shim and its exe, a WinGet link and its
/// target, a path through Scoop's `current` junction and one through the version folder it points to.
fn installs(exes: Vec<PathBuf>) -> Vec<Install> {
    let mut seen = HashSet::new();
    exes.into_iter()
        .filter(|exe| on_a_drive(exe))
        .map(real_exe)
        .filter_map(|exe| Some(Install { profile: super::profile_of(&exe)?, exe }))
        .filter(|i| on_a_drive(&i.exe) && i.exe.is_file())
        .filter(|i| std::fs::canonicalize(&i.exe).is_ok_and(|real| seen.insert(folder_key(&real))))
        .collect()
}

/// The exe that `exe` starts, whose folder is the emulator's: the target of a symbolic link (WinGet's `Links`), and
/// the exe of a Scoop shim. A shim is a small exe Scoop puts on the PATH, with `<name>.shim` beside it whose first
/// line is `path = "<exe>"` (lib/core.ps1, `shim` and `Get-ShimTarget`:
/// https://github.com/ScoopInstaller/Scoop/blob/master/lib/core.ps1).
fn real_exe(mut exe: PathBuf) -> PathBuf {
    if let Ok(target) = std::fs::read_link(&exe) {
        // A relative target is relative to the link's folder; `join` keeps an absolute one as it is.
        exe = exe.parent().map_or_else(|| target.clone(), |dir| dir.join(&target));
    }
    if on_a_drive(&exe)
        && let Some(target) = read_text(&exe.with_extension("shim")).as_deref().and_then(shim_target)
    {
        exe = target;
    }
    exe
}

/// The exe in a Scoop `.shim` file.
fn shim_target(text: &str) -> Option<PathBuf> {
    let value = text.lines().next()?.trim().strip_prefix("path")?.trim_start().strip_prefix('=')?;
    let path = value.trim().trim_matches('"');
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// The exes in `dir` and one folder down that are `profile`'s.
fn exes_in(dir: &Path, profile: &Profile) -> Vec<PathBuf> {
    std::iter::once(dir.to_path_buf())
        .chain(subdirs(dir))
        .flat_map(|d| profile.exes.iter().map(move |e| d.join(e)))
        .filter(|p| p.is_file())
        .collect()
}

/// Windows' installed-programs list (the Uninstall keys, read in stores/installed.rs): an entry whose name starts like
/// a known emulator's, by its icon's exe (`DisplayIcon`) or in its install folder (`InstallLocation`). NSIS, which
/// most emulator installers are made with, names the two "Path, filename and index of the icon" and "Installation
/// directory ($INSTDIR)" (https://nsis.sourceforge.io/Add_uninstall_information_to_Add/Remove_Programs); Windows
/// Installer writes InstallLocation from ARPINSTALLLOCATION
/// (https://learn.microsoft.com/en-us/windows/win32/msi/uninstall-registry-key).
fn from_programs(installed: &Installed) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for program in &installed.programs {
        let name = program.name.to_lowercase();
        for profile in PROFILES.iter().filter(|p| p.listed_as.iter().any(|l| name.starts_with(l))) {
            out.extend(program.exe.clone());
            if let Some(folder) = &program.folder {
                out.extend(exes_in(folder, profile));
            }
        }
    }
    out
}

/// App Paths, where an installer registers its exe for the Run box: the default value of `App Paths\<exe>` is the
/// exe's full path, in HKCU for the player and in HKLM for every account
/// (https://learn.microsoft.com/en-us/windows/win32/shell/app-registration). 32-bit installers write the same key:
/// Windows 7 and later share it between 32- and 64-bit programs
/// (https://learn.microsoft.com/en-us/windows/win32/winprog64/shared-registry-keys).
fn app_paths() -> Vec<PathBuf> {
    const KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths";
    let mut values = Vec::new();
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let Ok(root) = RegKey::predef(hive).open_subkey(KEY) else { continue };
        for exe in PROFILES.iter().flat_map(|p| p.exes) {
            values.extend(root.open_subkey(exe).and_then(|k| k.get_value::<String, _>("")));
        }
    }
    values.iter().filter_map(|v| app_path(v)).collect()
}

/// An App Paths value as a path, quotes off. Installers often write it as REG_EXPAND_SZ with `%ProgramFiles%` in it
/// (7 of the 14 in TOASTER's HKLM on 2026-11-28), and the registry gives such a value unexpanded.
fn app_path(value: &str) -> Option<PathBuf> {
    crate::win::captures::expand(value.trim().trim_matches('"')).ok()
}

/// Start menu shortcuts, the player's (FOLDERID_Programs, `%APPDATA%\Microsoft\Windows\Start Menu\Programs`) and
/// every account's (FOLDERID_CommonPrograms, the same path in `%ProgramData%`, which the docs call
/// `%ALLUSERSPROFILE%`: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid), with their folders.
fn start_menu() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let dirs: Vec<PathBuf> = [var("APPDATA"), var("ProgramData")]
        .into_iter()
        .flatten()
        .map(|d| d.join(r"Microsoft\Windows\Start Menu\Programs"))
        .collect();
    shortcuts_in(&dirs)
}

/// The files the shortcuts in `dirs` and their folders point to.
fn shortcuts_in(dirs: &[PathBuf]) -> Vec<PathBuf> {
    files_in(dirs, true, &["lnk"]).iter().filter_map(|l| shortcut::target(l)).collect()
}

/// Scoop's apps, `<root>\apps\<app>\current\` (`current` is a junction to the version in use), in the player's root
/// and in the root for every account. Scoop's lib/core.ps1 (`$scoopdir`, `$globaldir`, `$configFile`, `currentdir`:
/// https://github.com/ScoopInstaller/Scoop/blob/master/lib/core.ps1) takes the roots from `SCOOP` and
/// `SCOOP_GLOBAL`, else from `root_path` and `global_path` in its config file, else they are `%USERPROFILE%\scoop`
/// and `%ProgramData%\scoop`. The config file is `%XDG_CONFIG_HOME%\scoop\config.json`, else
/// `%USERPROFILE%\.config\scoop\config.json`. Scoop's installer writes the two settings there when the player puts
/// Scoop in another folder (install.ps1, `Add-DefaultConfig`: https://github.com/ScoopInstaller/Install).
fn scoop() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let config_home = var("XDG_CONFIG_HOME").or_else(|| var("USERPROFILE").map(|home| home.join(".config")));
    let config = config_home.and_then(|dir| read_text(&dir.join(r"scoop\config.json"))).unwrap_or_default();
    scoop_apps(&scoop_roots(var, &config))
}

/// Scoop's roots, from `var` (the environment) and `config` (the text of Scoop's config file).
fn scoop_roots(var: impl Fn(&str) -> Option<PathBuf>, config: &str) -> Vec<PathBuf> {
    let config: serde_json::Value = serde_json::from_str(config).unwrap_or_default();
    let setting = |key: &str| config.get(key)?.as_str().filter(|v| !v.is_empty()).map(PathBuf::from);
    let player = var("SCOOP").or_else(|| setting("root_path")).or_else(|| var("USERPROFILE").map(|h| h.join("scoop")));
    let every_account =
        var("SCOOP_GLOBAL").or_else(|| setting("global_path")).or_else(|| var("ProgramData").map(|p| p.join("scoop")));
    [player, every_account].into_iter().flatten().collect()
}

/// The known emulators' exes in `<root>\apps\<app>\current\` for each of `roots`, `<app>` being an emulator's Scoop
/// name.
fn scoop_apps(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in roots {
        for profile in PROFILES {
            for app in profile.folders {
                out.extend(exes_in(&root.join("apps").join(app).join("current"), profile));
            }
        }
    }
    out
}

/// WinGet's portable packages. Each is unpacked in `Packages\<id>_<source>\` (PortableFlow.cpp,
/// `GetPortableProductCode`:
/// https://github.com/microsoft/winget-cli/blob/master/src/AppInstallerCLICore/Workflows/PortableFlow.cpp), with a
/// symbolic link to each of its commands in `Links`. The folders are `%LOCALAPPDATA%\Microsoft\WinGet` for the
/// player's packages and `%ProgramFiles%\WinGet` for every account's, with `%ProgramFiles(x86)%\WinGet\Packages` for
/// 32-bit ones (Runtime.cpp, `PortablePackageUserRoot`, `PortablePackageMachineRoot`, `PortableLinksUserLocation`:
/// https://github.com/microsoft/winget-cli/blob/master/src/AppInstallerCommonCore/Runtime.cpp). A package the player
/// put in another folder (`--location`, or the `portablePackageUserRoot` setting:
/// https://learn.microsoft.com/en-us/windows/package-manager/winget/settings) is found through its link.
fn winget() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let every_account = [var("ProgramFiles"), var("ProgramFiles(x86)")].into_iter().flatten().map(|p| p.join("WinGet"));
    let roots: Vec<PathBuf> =
        std::iter::once(local_app_data().join(r"Microsoft\WinGet")).chain(every_account).collect();
    winget_in(&roots)
}

/// The known emulators' exes in WinGet's folders `roots`: in a package folder whose id is an emulator's, and every
/// link in `Links`, which `installs` follows and keeps when it ends at a known emulator's exe.
fn winget_in(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in roots {
        for dir in subdirs(&root.join("Packages")) {
            let name = file_name(&dir).to_lowercase();
            // `<id>_<source>`, and both may hold a `_` themselves, so the id is matched as the start up to a `_`.
            let is = |id: &&str| name.strip_prefix(id).is_some_and(|rest| rest.starts_with('_'));
            for profile in PROFILES.iter().filter(|p| p.folders.iter().any(is)) {
                out.extend(exes_in(&dir, profile));
            }
        }
        let Ok(links) = std::fs::read_dir(root.join("Links")) else { continue };
        let mut links: Vec<PathBuf> = links.flatten().map(|e| e.path()).collect();
        links.sort();
        out.extend(links);
    }
    out
}

/// Program Files, 64- and 32-bit, and `%LOCALAPPDATA%\Programs`, where installers put programs
/// (FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86 and FOLDERID_UserProgramFiles:
/// https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid).
fn program_folders() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    [var("ProgramFiles"), var("ProgramFiles(x86)"), Some(local_app_data().join("Programs"))]
        .into_iter()
        .flatten()
        .collect()
}

/// The folders players and installers put emulators in: `programs` (`program_folders`), and on each of `drives`
/// `Emulators`, `Games` and `Games\Emulators`. A folder in one of them whose name starts like a known emulator's
/// folder is looked into, and one folder below it.
fn common_folders(programs: &[PathBuf], drives: &[PathBuf]) -> Vec<PathBuf> {
    let on_drives = drives.iter().flat_map(|d| [d.join("Emulators"), d.join("Games"), d.join(r"Games\Emulators")]);
    let mut out = Vec::new();
    for place in programs.iter().cloned().chain(on_drives) {
        for dir in subdirs(&place) {
            let name = file_name(&dir).to_lowercase();
            for profile in PROFILES.iter().filter(|p| p.folders.iter().any(|f| name.starts_with(f))) {
                out.extend(exes_in(&dir, profile));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::shortcut::tests::shortcut;
    use super::super::tests::{put, scratch};
    use super::*;
    use crate::stores::installed::Program;
    use std::collections::HashMap;

    fn exes(installs: &[Install]) -> Vec<(&str, PathBuf)> {
        installs.iter().map(|i| (i.profile.key, i.exe.clone())).collect()
    }

    #[test]
    fn finds_an_emulator_in_a_players_folder_once() {
        let root = scratch("installs");
        let drive = root.join("D");
        let exe = put(&drive.join(r"Emulators\RetroArch-Win64\retroarch.exe"), "MZ");
        put(&drive.join(r"Emulators\Notes\retroarch.exe"), "MZ");
        let programs = root.join("Program Files");
        let installed = put(&programs.join(r"RetroArch\retroarch.exe"), "MZ");
        let found = common_folders(std::slice::from_ref(&programs), std::slice::from_ref(&drive));
        assert_eq!(found, [installed, exe.clone()], "a folder named otherwise isn't looked into");
        // Found twice (a common folder and Windows' game list), and a file that isn't an emulator's: one install.
        let other = put(&drive.join(r"Games\Racer\racer.exe"), "MZ");
        let all = installs(vec![
            exe.clone(),
            PathBuf::from(exe.to_string_lossy().to_uppercase()),
            other,
            drive.join("gone.exe"),
        ]);
        assert_eq!(exes(&all), [("retroarch", exe)]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn keeps_one_install_per_real_exe() {
        let root = scratch("installs-real-exes");
        let app = root.join(r"scoop\apps\retroarch");
        let version = put(&app.join(r"1.19.1\retroarch.exe"), "MZ");
        // Scoop's `current` is a junction to the version folder (core.ps1, `link_current`).
        let made = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(app.join("current"))
            .arg(app.join("1.19.1"))
            .output()
            .unwrap();
        assert!(made.status.success(), "mklink /J failed");
        let current = app.join(r"current\retroarch.exe");
        let shim = put(&root.join(r"scoop\shims\retroarch.exe"), "MZ");
        put(&root.join(r"scoop\shims\retroarch.shim"), &format!("path = \"{}\"\r\n", current.display()));
        let link = root.join(r"WinGet\Links\retroarch.exe");
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::windows::fs::symlink_file(&version, &link).unwrap();
        // Negative controls: another copy of the exe is an install of its own, and a shim that points to a server is
        // dropped, not followed.
        let copy = put(&root.join(r"Emulators\RetroArch\retroarch.exe"), "MZ");
        let far = put(&root.join(r"far\retroarch.exe"), "MZ");
        put(&root.join(r"far\retroarch.shim"), "path = \"\\\\nas\\emulators\\retroarch.exe\"\n");
        let found = installs(vec![shim, link.clone(), current.clone(), version.clone(), copy.clone(), far]);
        assert_eq!(exes(&found), [("retroarch", current), ("retroarch", copy)], "6 paths, 2 files");
        // A WinGet link alone stands for its target.
        assert_eq!(exes(&installs(vec![link])), [("retroarch", version)]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn reads_the_exe_of_a_scoop_shim() {
        assert_eq!(
            shim_target("path = \"C:\\Scoop\\apps\\x\\current\\x.exe\"\r\nargs = -f\r\n"),
            Some(r"C:\Scoop\apps\x\current\x.exe".into())
        );
        assert_eq!(shim_target("args = -f\npath = \"C:\\x.exe\"\n"), None, "path is the first line");
        assert_eq!(shim_target(""), None);
    }

    #[test]
    fn looks_into_an_installed_programs_folder_by_its_name() {
        let root = scratch("installs-programs");
        let exe = put(&root.join(r"RetroArch\retroarch.exe"), "MZ");
        let icon = root.join(r"Elsewhere\retroarch.exe");
        let program = |name: &str, folder: &Path, exe: Option<PathBuf>| Program {
            name: name.into(),
            folder: Some(folder.into()),
            exe,
        };
        let installed = Installed {
            drives: Vec::new(),
            programs: vec![
                program("RetroArch 1.19.1", &root.join("RetroArch"), Some(icon.clone())),
                // Named otherwise: its folder isn't looked into.
                program("Retro Racer", &root.join("RetroArch"), None),
            ],
            game_exes: Vec::new(),
        };
        assert_eq!(from_programs(&installed), [icon, exe]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn reads_app_paths_values_quoted_and_with_variables() {
        assert_eq!(
            app_path(r#""C:\Emulators\RetroArch\retroarch.exe""#),
            Some(r"C:\Emulators\RetroArch\retroarch.exe".into())
        );
        let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        assert_eq!(app_path(r"%SystemRoot%\RetroArch\retroarch.exe"), Some(windows.join(r"RetroArch\retroarch.exe")));
        // A name the environment doesn't hold stays as it is, and the path is then not on a drive.
        let unset = app_path(r"%LAMPLIT_NOT_SET%\retroarch.exe").unwrap();
        assert!(!on_a_drive(&unset), "{}", unset.display());
    }

    #[test]
    fn finds_an_emulator_by_its_start_menu_shortcut() {
        let root = scratch("installs-start-menu");
        let exe = put(&root.join(r"D\Emulators\Retro Arch\retroarch.exe"), "MZ");
        let programs = root.join("Programs");
        shortcut(&programs.join(r"Emulators\RetroArch\RetroArch.lnk"), &exe);
        put(&programs.join(r"Emulators\Broken.lnk"), "not a shortcut");
        put(&programs.join(r"Emulators\RetroArch.url"), "[InternetShortcut]\r\nURL=file:///C:/retroarch.exe\r\n");
        let found = shortcuts_in(std::slice::from_ref(&programs));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(std::fs::canonicalize(&found[0]).unwrap(), std::fs::canonicalize(&exe).unwrap());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn takes_scoops_roots_from_its_variables_then_its_config() {
        let env = |pairs: &[(&str, &str)]| {
            let map: HashMap<String, PathBuf> =
                pairs.iter().map(|(k, v)| ((*k).to_owned(), PathBuf::from(v))).collect();
            move |name: &str| map.get(name).cloned()
        };
        let defaults = [("USERPROFILE", r"C:\Users\p"), ("ProgramData", r"C:\ProgramData")];
        let config = r#"{"root_path": "D:\\Scoop", "global_path": "E:\\GlobalScoop", "last_update": "x"}"#;
        assert_eq!(
            scoop_roots(env(&defaults), ""),
            [PathBuf::from(r"C:\Users\p\scoop"), r"C:\ProgramData\scoop".into()]
        );
        assert_eq!(scoop_roots(env(&defaults), config), [PathBuf::from(r"D:\Scoop"), r"E:\GlobalScoop".into()]);
        let set = [defaults[0], defaults[1], ("SCOOP", r"F:\S"), ("SCOOP_GLOBAL", r"F:\G")];
        assert_eq!(scoop_roots(env(&set), config), [PathBuf::from(r"F:\S"), r"F:\G".into()]);
        // A config that isn't JSON is ignored.
        assert_eq!(scoop_roots(env(&defaults), "root_path=D:\\Scoop"), scoop_roots(env(&defaults), ""));
    }

    #[test]
    fn finds_an_emulator_in_scoops_current_folder() {
        let root = scratch("installs-scoop");
        let player = root.join("scoop");
        let every = root.join("global");
        let exe = put(&player.join(r"apps\retroarch\current\retroarch.exe"), "MZ");
        let global = put(&every.join(r"apps\retroarch\current\RetroArch-Win64\retroarch.exe"), "MZ");
        // An old version beside `current`, and an app of another name: neither is looked into.
        put(&player.join(r"apps\retroarch\1.18.0\retroarch.exe"), "MZ");
        put(&player.join(r"apps\retro\current\retroarch.exe"), "MZ");
        assert_eq!(scoop_apps(&[player, every]), [exe, global]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn finds_an_emulator_in_wingets_folders() {
        let root = scratch("installs-winget");
        let player = root.join("WinGet");
        let every = root.join("ProgramFiles-WinGet");
        let package = put(
            &player.join(
                r"Packages\Libretro.RetroArch_Microsoft.Winget.Source_8wekyb3d8bbwe\RetroArch-Win64\retroarch.exe",
            ),
            "MZ",
        );
        // A package whose id only starts like the emulator's: not looked into.
        put(
            &player.join(r"Packages\Libretro.RetroArchTools_Microsoft.Winget.Source_8wekyb3d8bbwe\retroarch.exe"),
            "MZ",
        );
        let elsewhere = put(&root.join(r"D\Tools\RetroArch\retroarch.exe"), "MZ");
        let link = every.join(r"Links\retroarch.exe");
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::windows::fs::symlink_file(&elsewhere, &link).unwrap();
        let found = winget_in(&[player, every]);
        assert_eq!(found, [package.clone(), link]);
        assert_eq!(exes(&installs(found)), [("retroarch", package), ("retroarch", elsewhere)]);
        let _ = std::fs::remove_dir_all(root);
    }
}
