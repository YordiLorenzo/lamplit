// DuckStation: its game list is the files in the folders the `[GameList]` section of its settings.ini names.
//
// Sources, DuckStation's code (https://github.com/stenzek/duckstation, master at 47b2db4 on 2026-11-28):
// - src/core/core.cpp, SetDataRoot and GetBaseSettingsPath: portable when `portable.txt` or `settings.ini` is beside
//   the exe, its data then in the exe's folder; else in Documents\DuckStation when that exists (old installs), else
//   in %LOCALAPPDATA%\DuckStation. The settings are `settings.ini` in it.
// - src/core/game_list.cpp, GetScanDirectoryList: `[GameList]` `Paths` and `RecursivePaths`, lists of folders, and
//   `ExcludedPaths`; IsScannableFilename with src/core/system.cpp, IsDiscPath, IsExePath and IsPsfPath: the file types
//   it lists, all but .bin and .img, which come in through their .cue or .ccd. GetExeListEntry and GetPsfListEntry
//   list a program or a PSF only when its header is one (src/core/bios.cpp, IsValidPSExeHeader: "PS-X EXE";
//   src/core/bios.h, CPE_MAGIC; src/core/psf_loader.cpp: "PSF" and version 1).
// - src/duckstation-qt/qthost.cpp, ParseCommandLineParametersAndInitializeConfig and PrintCommandLineHelp: `-batch`
//   ends DuckStation when the game powers off, `-nogui` hides the main window, `-fullscreen`, and `--` before the
//   file. Its close confirmation (`Main.ConfirmPowerOff`, src/duckstation-qt/mainwindow.cpp, requestShutdown) has no
//   command-line switch.
// - The exes: src/installer/installer_params.h and dep/vsprops/BaseApplication.props (TargetName), with the SSE2
//   build of .github/workflows/windows-build.yml. The installer lists it as "DuckStation"
//   (src/installer/installer.cpp).

use super::{Install, Profile, Rom, args, ini};
use crate::error::Result;
use crate::files::on_a_drive;
use std::io::Read;
use std::path::{Path, PathBuf};

pub static PROFILE: Profile = Profile {
    key: "duckstation",
    name: "DuckStation",
    exes: &[
        "duckstation-qt-x64-releaseltcg.exe",
        "duckstation-qt-x64-releaseltcg-sse2.exe",
        "duckstation-qt-arm64-releaseltcg.exe",
    ],
    listed_as: &["duckstation"],
    // Scoop's duckstation and duckstation-preview, WinGet's Stenzek.DuckStation, and the zip's
    // duckstation-windows-x64-release folder.
    folders: &["duckstation", "duckstation-preview", "stenzek.duckstation"],
    games,
    args: start,
    platform: |path| super::extension(path).filter(|x| LOADABLE.contains(&x.as_str())).map(|_| PLATFORM),
};

const EXTENSIONS: &[&str] = &[
    "cue", "iso", "chd", "ecm", "mds", "pbp", "ccd", "m3u", "exe", "psexe", "ps-exe", "psx", "cpe", "elf", "psf",
    "minipsf",
];
/// What it starts (System::IsLoadablePath, but for its GPU dumps): its list's types, and a disc's .bin or .img.
const LOADABLE: &[&str] = &[
    "cue", "iso", "chd", "ecm", "mds", "pbp", "ccd", "m3u", "exe", "psexe", "ps-exe", "psx", "cpe", "elf", "psf",
    "minipsf", "bin", "img",
];
const PLATFORM: &str = "PlayStation";
/// libretro's name of the system (https://github.com/libretro-thumbnails/Sony_-_PlayStation).
const SYSTEM: &str = "Sony - PlayStation";

/// `-batch -nogui -fullscreen -- "<rom>"`.
fn start(_: &Install, rom: &Rom) -> String {
    args::join(&["-batch", "-nogui", "-fullscreen", "--", &rom.path.to_string_lossy()])
}

fn games(install: &Install) -> Result<Vec<Rom>> {
    let local = crate::files::local_app_data();
    games_with(install, crate::win::captures::documents().ok().as_deref(), Some(&local))
}

/// The games, with `documents` as the Documents folder and `local` as %LOCALAPPDATA%.
fn games_with(install: &Install, documents: Option<&Path>, local: Option<&Path>) -> Result<Vec<Rom>> {
    let dir = install.dir();
    let Some(config) = data_root(dir, documents, local).map(|root| root.join("settings.ini")) else {
        return Ok(Vec::new());
    };
    if !on_a_drive(&config) {
        return Ok(Vec::new());
    }
    let Some(text) = crate::stores::read::text(&config)? else { return Ok(Vec::new()) };
    let games = ini::game_list(&text, dir, EXTENSIONS).into_iter().filter(|p| listed(p));
    Ok(games.map(|path| Rom::of(path, PLATFORM, SYSTEM)).collect())
}

/// DuckStation's data folder, for its exe in `dir`.
fn data_root(dir: &Path, documents: Option<&Path>, local: Option<&Path>) -> Option<PathBuf> {
    if dir.join("portable.txt").is_file() || dir.join("settings.ini").is_file() {
        return Some(dir.to_path_buf());
    }
    let old = documents.map(|d| d.join("DuckStation")).filter(|d| d.is_dir());
    old.or_else(|| local.map(|l| l.join("DuckStation")))
}

/// A program or PSF file is listed only when its header says it is one; a disc image always.
fn listed(path: &Path) -> bool {
    let magic: &[u8] = match super::extension(path).as_deref() {
        Some("exe" | "psexe" | "ps-exe" | "psx") => b"PS-X EXE",
        Some("cpe") => b"CPE\x01",
        Some("elf") => b"\x7fELF",
        Some("psf" | "minipsf") => b"PSF\x01",
        _ => return true,
    };
    let mut head = Vec::new();
    std::fs::File::open(path).and_then(|f| f.take(8).read_to_end(&mut head)).is_ok() && head.starts_with(magic)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{put, scratch};
    use super::*;

    fn install(dir: &Path) -> Install {
        Install { profile: &PROFILE, exe: put(&dir.join("duckstation-qt-x64-ReleaseLTCG.exe"), "MZ") }
    }

    #[test]
    fn reads_a_portable_duckstations_game_list() {
        let root = scratch("duckstation");
        let emu = root.join("DuckStation");
        let duck = install(&emu);
        let games = root.join("PS1 Games");
        let cue = put(&games.join("Racer (USA).cue"), "FILE \"Racer (USA).bin\" BINARY\n");
        let demo = put(&games.join("Demo.psexe"), "PS-X EXE and the rest");
        let tune = put(&games.join("Tune.minipsf"), "PSF\x01");
        // The negative controls: a disc's .bin (its .cue is the game), a Windows program, a folder not in the list.
        put(&games.join("Racer (USA).bin"), "x");
        put(&games.join("ecm2bin.exe"), "MZ");
        put(&root.join(r"Other\Ship (Europe).chd"), "x");
        put(
            &emu.join("settings.ini"),
            &format!("[Main]\nConfirmPowerOff = true\n[GameList]\nPaths = {}\n", games.display()),
        );
        let roms = games_with(&duck, None, None).unwrap();
        assert_eq!(roms.iter().map(|r| r.path.clone()).collect::<Vec<_>>(), [demo, cue.clone(), tune]);
        assert_eq!(roms[1].platform.as_deref(), Some("PlayStation"));
        assert_eq!(roms[1].art.systems, ["Sony - PlayStation"]);
        assert_eq!(roms[1].art.names, ["Racer (USA)"]);
        assert_eq!(start(&duck, &roms[1]), format!("-batch -nogui -fullscreen -- \"{}\"", cue.display()));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_installed_duckstation_keeps_its_settings_in_local_app_data_or_old_documents() {
        let root = scratch("duckstation-installed");
        let duck = install(&root.join(r"Programs\DuckStation"));
        let (documents, local) = (root.join("Documents"), root.join("Local"));
        let games = root.join("PS1");
        put(&games.join(r"Sub\Racer (USA).chd"), "x");
        let ini = format!("[GameList]\nRecursivePaths = {}\n", games.display());
        assert!(games_with(&duck, Some(&documents), Some(&local)).unwrap().is_empty(), "no settings.ini anywhere");
        put(&local.join(r"DuckStation\settings.ini"), &ini);
        assert_eq!(games_with(&duck, Some(&documents), Some(&local)).unwrap().len(), 1);
        // An old install's Documents\DuckStation comes first when it is there.
        put(&documents.join(r"DuckStation\settings.ini"), "[GameList]\n");
        assert!(games_with(&duck, Some(&documents), Some(&local)).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(root);
    }
}
