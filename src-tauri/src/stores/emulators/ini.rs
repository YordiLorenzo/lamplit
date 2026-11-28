// INI files as Dolphin (Source/Core/Common/IniFile.cpp), PCSX2 (pcsx2/INISettingsInterface.cpp), DuckStation
// (src/util/ini_settings_interface.cpp) and PPSSPP (Common/Data/Format/IniFile.cpp) write them: `[Section]` lines,
// then `key = value` lines, and `;` at a line's start for a comment. A key written more than once is a list (PCSX2's
// and DuckStation's game folders). Section and key names compare without case, as these readers compare them.
// Values come as written, quotes and all: `resolve` takes the quotes off a path.

use super::{files_in, resolve};
use crate::files::folder_key;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The keys and values of `section`, in the file's order.
pub fn section<'a>(text: &'a str, section: &str) -> Vec<(&'a str, &'a str)> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            inside = name.trim().eq_ignore_ascii_case(section);
        } else if inside
            && !line.starts_with(';')
            && let Some((key, value)) = line.split_once('=')
        {
            out.push((key.trim(), value.trim()));
        }
    }
    out
}

/// Every value of `key` in `section`.
pub fn values<'a>(text: &'a str, name: &str, key: &str) -> Vec<&'a str> {
    section(text, name).into_iter().filter(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v).collect()
}

/// The first value of `key` in `section`.
pub fn value<'a>(text: &'a str, name: &str, key: &str) -> Option<&'a str> {
    values(text, name, key).into_iter().next()
}

/// A true value as Dolphin's TryParse (Common/StringUtil.cpp) reads one: "true" in any case, or 1.
pub fn is_true(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1")
}

/// The games of the `[GameList]` section PCSX2 and DuckStation keep alike (pcsx2/GameList.cpp, Refresh and
/// IsPathExcluded; DuckStation's src/core/game_list.cpp, GetScanDirectoryList and IsPathExcluded): the files of
/// `extensions` in the folders of `Paths`, and in the folders of `RecursivePaths` with their subfolders, but none whose
/// path starts with one of `ExcludedPaths` (the games the player took off the list). Relative folders are in `dir`.
pub fn game_list(text: &str, dir: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    let folders = |key| values(text, "GameList", key).into_iter().filter_map(|v| resolve(dir, v)).collect::<Vec<_>>();
    let excluded: Vec<String> = values(text, "GameList", "ExcludedPaths")
        .into_iter()
        .filter_map(|v| resolve(dir, v))
        .map(|p| folder_key(&p))
        .collect();
    let mut seen = HashSet::new();
    files_in(&folders("Paths"), false, extensions)
        .into_iter()
        .chain(files_in(&folders("RecursivePaths"), true, extensions))
        .filter(|path| {
            let key = folder_key(path);
            !excluded.iter().any(|e| key.starts_with(e.as_str())) && seen.insert(key)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests::{put, scratch};
    use super::*;

    const TEXT: &str = "[General]\r\nISOPaths = 2\r\nISOPath0 = \"D:\\Games\\GC\"\r\n; ISOPath1 = C:\\old\r\n\
                        [GameList]\nRecursivePaths = D:\\PS2\nrecursivepaths = E:\\PS2\nPaths=F:\\Loose\n[Other]\n\
                        Paths = G:\\Not this\n";

    #[test]
    fn reads_values_and_lists_from_their_section() {
        assert_eq!(value(TEXT, "general", "isopath0"), Some(r#""D:\Games\GC""#));
        assert_eq!(values(TEXT, "GameList", "RecursivePaths"), [r"D:\PS2", r"E:\PS2"]);
        assert_eq!(values(TEXT, "GameList", "Paths"), [r"F:\Loose"]);
        // The negative controls: a comment, a key of another section, a key that isn't there.
        assert_eq!(value(TEXT, "General", "ISOPath1"), None);
        assert_eq!(values(TEXT, "Other", "RecursivePaths"), Vec::<&str>::new());
        assert_eq!(value(TEXT, "GameList", "ISOPath0"), None);
        assert!(is_true(Some("True")) && is_true(Some("1")) && !is_true(Some("False")) && !is_true(None));
    }

    #[test]
    fn a_game_list_reads_its_folders_and_leaves_out_the_excluded_games() {
        let root = scratch("ini-gamelist");
        let flat = put(&root.join(r"Flat\Racer (USA).iso"), "x");
        let sub = put(&root.join(r"Flat\sub\Sub (USA).iso"), "x");
        let deep = put(&root.join(r"Deep\a\b\Ship (Europe).chd"), "x");
        let gone = put(&root.join(r"Deep\Excluded (USA).iso"), "x");
        put(&root.join(r"Deep\readme.txt"), "x");
        let text = format!(
            "[GameList]\nPaths = {flat}\nRecursivePaths = {deep}\nRecursivePaths = {flat}\nExcludedPaths = {gone}\n",
            flat = root.join("Flat").display(),
            deep = root.join("Deep").display(),
            gone = gone.display(),
        );
        // Flat is in both lists: read with its subfolders, and each of its games once.
        let games = game_list(&text, &root, &["iso", "chd"]);
        assert_eq!(games.len(), 3, "{games:?}");
        assert!(games.contains(&flat) && games.contains(&sub) && games.contains(&deep));
        assert!(!games.contains(&gone), "an excluded game is left out");
        // A section of another name lists nothing.
        assert!(game_list(&text.replace("[GameList]", "[UI]"), &root, &["iso", "chd"]).is_empty());
        let _ = std::fs::remove_dir_all(root);
    }
}
