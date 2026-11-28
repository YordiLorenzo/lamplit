// Where the known emulators are installed. Emulators come as installers and as portable folders, through Scoop and
// WinGet, or unpacked wherever the player chose, so Lamplit looks in every place Windows or a package manager records
// an install, and in the folders players keep them in (docs/emulators.md, "How an emulator is found").

use super::{Install, PROFILES, Profile, Settings};
use crate::files::{file_name, folder_key, local_app_data, on_a_drive, subdirs};
use crate::stores::Installed;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

/// Every known emulator's exe found on this PC, once each, and the known ones the player added by hand.
pub fn find(installed: &Installed, settings: &Settings) -> Vec<Install> {
    let mut exes = Vec::new();
    exes.extend(from_programs(installed));
    exes.extend(app_paths());
    exes.extend(installed.game_exes.iter().cloned());
    exes.extend(scoop());
    exes.extend(winget());
    exes.extend(common_folders(&installed.drives));
    exes.extend(settings.added.iter().map(|a| a.exe.clone()));
    installs(exes)
}

/// The exes among `exes` that are a known emulator's and exist, once each, in their order.
fn installs(exes: Vec<PathBuf>) -> Vec<Install> {
    let mut seen = HashSet::new();
    exes.into_iter()
        .filter_map(|exe| Some(Install { profile: super::profile_of(&exe)?, exe }))
        .filter(|i| on_a_drive(&i.exe) && i.exe.is_file() && seen.insert(folder_key(&i.exe)))
        .collect()
}

/// The exes in `dir` and one folder down that are `profile`'s.
fn exes_in(dir: &Path, profile: &Profile) -> Vec<PathBuf> {
    std::iter::once(dir.to_path_buf())
        .chain(subdirs(dir))
        .flat_map(|d| profile.exes.iter().map(move |e| d.join(e)))
        .filter(|p| p.is_file())
        .collect()
}

/// Windows' installed-programs list: an entry whose name starts like a known emulator's, by its icon's exe or in its
/// install folder.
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

/// App Paths, where an installer registers its exe for the Run box: `App Paths\<exe>`'s default value.
fn app_paths() -> Vec<PathBuf> {
    const KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths";
    let mut out = Vec::new();
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let Ok(root) = RegKey::predef(hive).open_subkey(KEY) else { continue };
        for exe in PROFILES.iter().flat_map(|p| p.exes) {
            if let Ok(path) = root.open_subkey(exe).and_then(|k| k.get_value::<String, _>("")) {
                out.push(PathBuf::from(path.trim_matches('"')));
            }
        }
    }
    out
}

/// Scoop's apps: `<root>\apps\<app>\current\`, for the player's root (`SCOOP`, else `%USERPROFILE%\scoop`) and the
/// global one (`SCOOP_GLOBAL`, else `%ProgramData%\scoop`), as Scoop's docs place them
/// (https://github.com/ScoopInstaller/Scoop/wiki/Quick-Start).
fn scoop() -> Vec<PathBuf> {
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let roots = [
        env("SCOOP").or_else(|| env("USERPROFILE").map(|h| h.join("scoop"))),
        env("SCOOP_GLOBAL").or_else(|| env("ProgramData").map(|p| p.join("scoop"))),
    ];
    let mut out = Vec::new();
    for root in roots.into_iter().flatten() {
        for profile in PROFILES {
            for app in profile.folders {
                out.extend(exes_in(&root.join("apps").join(app).join("current"), profile));
            }
        }
    }
    out
}

/// WinGet's portable packages, unpacked into `%LOCALAPPDATA%\Microsoft\WinGet\Packages\<id>_<source>\`
/// (https://learn.microsoft.com/en-us/windows/package-manager/winget/#portable-applications... the folder WinGet's
/// portable installs use).
fn winget() -> Vec<PathBuf> {
    let packages = local_app_data().join(r"Microsoft\WinGet\Packages");
    let mut out = Vec::new();
    for dir in subdirs(&packages) {
        let name = file_name(&dir).to_lowercase();
        let id = name.split('_').next().unwrap_or_default();
        for profile in PROFILES.iter().filter(|p| p.folders.contains(&id)) {
            out.extend(exes_in(&dir, profile));
        }
    }
    out
}

/// The folders players and installers put emulators in: Program Files, `%LOCALAPPDATA%\Programs`, and on each fixed
/// drive `Emulators`, `Games` and `Games\Emulators`. A folder in one of them whose name starts like a known
/// emulator's folder is looked into, and one folder below it.
fn common_folders(drives: &[PathBuf]) -> Vec<PathBuf> {
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let mut places: Vec<PathBuf> =
        [env("ProgramFiles"), env("ProgramFiles(x86)"), Some(local_app_data().join("Programs"))]
            .into_iter()
            .flatten()
            .collect();
    for drive in drives {
        places.extend([drive.join("Emulators"), drive.join("Games"), drive.join(r"Games\Emulators")]);
    }
    let mut out = Vec::new();
    for place in places {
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
    use super::super::tests::{put, scratch};
    use super::*;

    #[test]
    fn finds_an_emulator_in_a_players_folder_once() {
        let root = scratch("installs");
        let drive = root.join("D");
        let exe = put(&drive.join(r"Emulators\RetroArch-Win64\retroarch.exe"), "MZ");
        put(&drive.join(r"Emulators\Notes\retroarch.exe"), "MZ");
        let found = common_folders(std::slice::from_ref(&drive));
        assert_eq!(found, std::slice::from_ref(&exe), "a folder named otherwise isn't looked into");
        // Found twice (a common folder and Windows' game list), and a file that isn't an emulator's: one install.
        let other = put(&drive.join(r"Games\Racer\racer.exe"), "MZ");
        let all = installs(vec![
            exe.clone(),
            PathBuf::from(exe.to_string_lossy().to_uppercase()),
            other,
            drive.join("gone.exe"),
        ]);
        assert_eq!(all.iter().map(|i| (i.profile.key, i.exe.clone())).collect::<Vec<_>>(), [("retroarch", exe)]);
        let _ = std::fs::remove_dir_all(root);
    }
}
