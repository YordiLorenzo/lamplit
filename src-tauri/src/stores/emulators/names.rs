// Names of emulated games as the cover row shows them. Game files and libretro's lists follow the No-Intro and Redump
// naming conventions (https://wiki.no-intro.org/index.php?title=Naming_Convention): the title, then tags in round or
// square brackets for the region, languages, revision, disc and dump ("Legend of Zelda, The - Ocarina of Time (USA)
// (Rev 1) [!]"), and an article moved to the end of the title.

use crate::stores::names::clean_name;

/// The title without its tags, with its article in front again: "The Legend of Zelda - Ocarina of Time".
pub fn clean(name: &str) -> String {
    let mut title = name.trim();
    while let Some(cut) = tag_start(title) {
        title = title[..cut].trim_end();
    }
    if title.is_empty() {
        title = name.trim();
    }
    // Only underscores stand for spaces: a one-word title is often the game's own spelling ("EarthBound").
    let title = clean_name(&title.replace('_', " "));
    article_in_front(&title)
}

/// Where the tag at the end of `title` starts: a group in round or square brackets.
fn tag_start(title: &str) -> Option<usize> {
    let close = title.chars().last()?;
    let open = match close {
        ')' => '(',
        ']' => '[',
        _ => return None,
    };
    let at = title.rfind(open)?;
    // A title in brackets alone isn't a tag of a title.
    (at > 0).then_some(at)
}

/// "Legend of Zelda, The - Ocarina of Time" → "The Legend of Zelda - Ocarina of Time".
fn article_in_front(title: &str) -> String {
    let (head, rest) = title.split_once(" - ").map_or((title, None), |(h, r)| (h, Some(r)));
    for article in ["The", "A", "An"] {
        if let Some(stem) = head.strip_suffix(&format!(", {article}")) {
            let head = format!("{article} {stem}");
            return rest.map_or(head.clone(), |r| format!("{head} - {r}"));
        }
    }
    title.into()
}

/// The title with the disc tag taken out, for telling the discs of one game: "Racer (USA) (Disc 2)" →
/// Some(("Racer (USA)", 2)). None for a file that names no disc.
pub fn without_disc(name: &str) -> Option<(String, u32)> {
    // ASCII lower case keeps every byte where it was, so its offsets cut `name` at the same places.
    let lower = name.to_ascii_lowercase();
    let at = lower.find("(disc ")?;
    let close = at + lower[at..].find(')')?;
    let number: u32 = lower[at + 6..close].split_whitespace().next()?.parse().ok()?;
    let rest = format!("{}{}", name[..at].trim_end(), &name[close + 1..]);
    Some((rest.split_whitespace().collect::<Vec<_>>().join(" "), number))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_off_region_and_dump_tags() {
        let cases = [
            ("Super Mario World (USA)", "Super Mario World"),
            ("Legend of Zelda, The - Ocarina of Time (USA) (Rev 1) [!]", "The Legend of Zelda - Ocarina of Time"),
            ("Final Fantasy X (Europe) (En,Fr,De)", "Final Fantasy X"),
            ("Racer (USA) (Disc 1)", "Racer"),
            ("Boy and His Blob, A (USA)", "A Boy and His Blob"),
            ("240p Test Suite (PD) [v1.15]", "240p Test Suite"),
            ("super_mario_world", "super mario world"),
            ("Pokemon - Red Version (USA, Europe) (SGB Enhanced)", "Pokemon - Red Version"),
        ];
        for (name, clean_title) in cases {
            assert_eq!(clean(name), clean_title, "{name}");
        }
    }

    #[test]
    fn leaves_titles_without_tags_as_they_are() {
        // The negative control: names with brackets or dashes that are part of the title.
        for name in
            ["Final Fantasy X-2", "Ys I & II", "Mega Man X", "(Untitled)", "Theme Park", "EarthBound", "DuckTales"]
        {
            assert_eq!(clean(name), name, "{name}");
        }
        assert_ne!(clean("Racer (USA)"), "Racer (USA)");
    }

    #[test]
    fn tells_a_disc_by_its_tag() {
        assert_eq!(without_disc("Racer (USA) (Disc 2)"), Some(("Racer (USA)".into(), 2)));
        assert_eq!(without_disc("Racer (Disc 1) (USA) [!]"), Some(("Racer (USA) [!]".into(), 1)));
        assert_eq!(without_disc("Racer (Disc 2 of 3)"), Some(("Racer".into(), 2)));
        assert_eq!(without_disc("Racer (USA)"), None);
        assert_eq!(without_disc("Disco Racer (USA)"), None);
        // Letters whose lower case is longer or shorter in bytes than they are.
        assert_eq!(without_disc("İnci (Disc 1).chd"), Some(("İnci.chd".into(), 1)));
        assert_eq!(without_disc("\u{212a}art (DISC 2)"), Some(("\u{212a}art".into(), 2)));
    }
}
