// A game on several discs, or in several files, shows once. A .m3u playlist lists a game's discs (RetroArch's "M3U
// Playlist" docs, https://docs.libretro.com/library/beetle_psx_hw/#m3u-multi-disc-support, and DuckStation's and
// PCSX2's game lists take it the same way), a .cue sheet names the .bin tracks of one disc
// (https://en.wikipedia.org/wiki/Cue_sheet_(computing)), and a .gdi the tracks of a Dreamcast disc. What such a file
// names is part of it, not a game of its own. Without a .m3u, the files that differ only in their "(Disc N)" tag are
// one game, which starts from its first disc.

use super::Rom;
use super::names::without_disc;
use crate::files::{folder_key, read_text};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// `roms` with each game once (see the top of this file), in their order.
pub fn group(roms: Vec<Rom>) -> Vec<Rom> {
    let named: HashSet<String> = roms.iter().flat_map(|r| named_by(&r.path)).map(|p| folder_key(&p)).collect();
    let roms: Vec<Rom> = roms.into_iter().filter(|r| !named.contains(&folder_key(&r.path))).collect();

    // The discs of one game, by their folder and their name without the disc tag.
    let disc_of = |r: &Rom| {
        let stem = r.path.file_stem()?.to_string_lossy().into_owned();
        let (rest, n) = without_disc(&stem)?;
        let folder = r.path.parent().map(folder_key).unwrap_or_default();
        Some(((folder, rest.to_lowercase()), n, rest))
    };
    let mut first: HashMap<(String, String), (u32, usize)> = HashMap::new();
    for (i, r) in roms.iter().enumerate() {
        if let Some((key, n, _)) = disc_of(r) {
            let lowest = first.entry(key).or_insert((n, i));
            if n < lowest.0 {
                *lowest = (n, i);
            }
        }
    }
    roms.into_iter()
        .enumerate()
        .filter_map(|(i, mut r)| {
            let Some((key, _, rest)) = disc_of(&r) else { return Some(r) };
            if first[&key].1 != i {
                return None;
            }
            // libretro's thumbnails name some games without their disc.
            if !r.art.names.contains(&rest) {
                r.art.names.push(rest);
            }
            Some(r)
        })
        .collect()
}

/// The files a .m3u, .cue or .gdi file names, next to it; nothing for any other file.
fn named_by(path: &Path) -> Vec<PathBuf> {
    let Some(kind) = super::extension(path) else { return Vec::new() };
    if !matches!(kind.as_str(), "m3u" | "cue" | "gdi") {
        return Vec::new();
    }
    let (Some(dir), Some(text)) = (path.parent(), read_text(path)) else { return Vec::new() };
    text.lines()
        .filter_map(|line| file_in(&kind, line.trim()))
        .filter_map(|name| crate::files::inside(dir, &name))
        .collect()
}

/// The file one line of a .m3u, .cue or .gdi names.
fn file_in(kind: &str, line: &str) -> Option<String> {
    match kind {
        // A .m3u line is a path; # starts a comment or a directive.
        "m3u" => (!line.is_empty() && !line.starts_with('#')).then(|| line.replace('/', "\\")),
        // FILE "Racer (Track 1).bin" BINARY
        "cue" => {
            let rest = line.strip_prefix("FILE ").or_else(|| line.strip_prefix("file "))?.trim();
            let name = match rest.strip_prefix('"') {
                Some(quoted) => quoted.split('"').next()?,
                None => rest.split_whitespace().next()?,
            };
            Some(name.into())
        }
        // 3 45000 4 2352 "track03.bin" 0, after the first line, which counts the tracks.
        "gdi" => {
            let fields: Vec<&str> = line.splitn(5, ' ').collect();
            if fields.len() < 5 || fields[0].parse::<u32>().is_err() {
                return None;
            }
            let rest = fields[4].trim();
            let name = match rest.strip_prefix('"') {
                Some(quoted) => quoted.split('"').next()?,
                None => rest.split_whitespace().next()?,
            };
            Some(name.into())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{put, scratch};
    use super::*;

    fn roms(paths: &[PathBuf]) -> Vec<Rom> {
        paths.iter().map(|p| Rom::new(p.clone(), Some("PlayStation"))).collect()
    }

    fn paths(roms: &[Rom]) -> Vec<&Path> {
        roms.iter().map(|r| r.path.as_path()).collect()
    }

    #[test]
    fn a_m3u_stands_for_the_discs_it_lists() {
        let dir = scratch("discs-m3u");
        let d1 = put(&dir.join("Racer (USA) (Disc 1).cue"), "FILE \"Racer (USA) (Disc 1).bin\" BINARY\n");
        let b1 = put(&dir.join("Racer (USA) (Disc 1).bin"), "");
        let d2 = put(&dir.join("Racer (USA) (Disc 2).chd"), "");
        let m3u =
            put(&dir.join("Racer (USA).m3u"), "# discs\r\nRacer (USA) (Disc 1).cue\r\nRacer (USA) (Disc 2).chd\r\n");
        let other = put(&dir.join("Other (Europe).chd"), "");
        let found = group(roms(&[b1, d1, d2, m3u.clone(), other.clone()]));
        assert_eq!(paths(&found), [m3u.as_path(), other.as_path()]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn discs_without_a_m3u_start_from_the_first() {
        let dir = scratch("discs-tags");
        let d2 = put(&dir.join("Racer (USA) (Disc 2).chd"), "");
        let d1 = put(&dir.join("Racer (USA) (Disc 1).chd"), "");
        let elsewhere = put(&dir.join(r"Other folder\Racer (USA) (Disc 2).chd"), "");
        let alone = put(&dir.join("Solo (Japan).chd"), "");
        let found = group(roms(&[d2, d1.clone(), elsewhere.clone(), alone.clone()]));
        assert_eq!(paths(&found), [d1.as_path(), elsewhere.as_path(), alone.as_path()]);
        assert_eq!(found[0].art.names, ["Racer (USA)"]);
        // The negative control: two different games stay two.
        let one = put(&dir.join("Racer 2 (USA) (Disc 1).chd"), "");
        assert_eq!(group(roms(&[found[0].path.clone(), one])).len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_cue_and_a_gdi_hide_their_tracks() {
        let dir = scratch("discs-cue");
        let cue = put(&dir.join("Racer.cue"), "FILE Racer.bin BINARY\n  TRACK 01 MODE2/2352\n");
        let bin = put(&dir.join("Racer.bin"), "");
        let gdi = put(&dir.join("Ship.gdi"), "3\n1 0 4 2352 track01.bin 0\n2 450 0 2352 \"track 02.raw\" 0\n");
        let t1 = put(&dir.join("track01.bin"), "");
        let t2 = put(&dir.join("track 02.raw"), "");
        let found = group(roms(&[cue.clone(), bin, gdi.clone(), t1, t2]));
        assert_eq!(paths(&found), [cue.as_path(), gdi.as_path()]);
        // A sheet can't name a file outside its folder.
        assert!(file_in("m3u", r"..\..\Windows\x.exe").and_then(|n| crate::files::inside(&dir, &n)).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
