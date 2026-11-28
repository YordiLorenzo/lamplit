// Command lines for emulators. Windows hands a program its command line as one string, and the program splits it
// into arguments by the C runtime's rules (Microsoft's "Parsing C command-line arguments",
// https://learn.microsoft.com/en-us/cpp/c-language/parsing-c-command-line-arguments): spaces split, double quotes
// group, and backslashes count only right before a double quote. A game's path holds spaces, and a folder's path
// may end in a backslash, which would swallow the closing quote.

/// `arg` as one argument on a command line: as it is when it needs no quotes, else in double quotes, with the
/// backslashes before a quote (or the closing one) doubled and its own quotes escaped.
pub fn quote(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
        return arg.into();
    }
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut backslashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.extend(std::iter::repeat_n('\\', backslashes));
                out.push(c);
                backslashes = 0;
            }
        }
    }
    out.extend(std::iter::repeat_n('\\', backslashes * 2));
    out.push('"');
    out
}

/// Several arguments on one command line.
pub fn join<S: AsRef<str>>(args: &[S]) -> String {
    args.iter().map(|a| quote(a.as_ref())).collect::<Vec<_>>().join(" ")
}

/// The command line the player typed for an emulator added by hand, with the game's path in place of `{rom}`. A
/// `{rom}` the player put in quotes themselves gets the path as one quoted argument all the same. Without `{rom}`,
/// the path comes last.
pub fn fill(template: &str, rom: &str) -> String {
    let template = template.trim();
    if template.is_empty() {
        return quote(rom);
    }
    let quoted = quote(rom);
    if !template.contains("{rom}") {
        return format!("{template} {quoted}");
    }
    template.replace("\"{rom}\"", "{rom}").replace("{rom}", &quoted)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How the C runtime splits a command line into arguments (the rules `quote` writes for).
    fn split(line: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut chars = line.chars().peekable();
        loop {
            while chars.peek().is_some_and(|c| *c == ' ' || *c == '\t') {
                chars.next();
            }
            if chars.peek().is_none() {
                return out;
            }
            let (mut arg, mut quoted) = (String::new(), false);
            while let Some(&c) = chars.peek() {
                if (c == ' ' || c == '\t') && !quoted {
                    break;
                }
                chars.next();
                if c == '\\' {
                    let mut n = 1;
                    while chars.peek() == Some(&'\\') {
                        chars.next();
                        n += 1;
                    }
                    if chars.peek() == Some(&'"') {
                        arg.extend(std::iter::repeat_n('\\', n / 2));
                        if n % 2 == 1 {
                            chars.next();
                            arg.push('"');
                        }
                    } else {
                        arg.extend(std::iter::repeat_n('\\', n));
                    }
                } else if c == '"' {
                    quoted = !quoted;
                } else {
                    arg.push(c);
                }
            }
            out.push(arg);
        }
    }

    #[test]
    fn paths_with_spaces_quotes_and_trailing_backslashes_stay_one_argument() {
        let paths = [
            r"D:\ROMs\Racer.iso", r"D:\ROMs\PS2\Final Fantasy X (USA).iso", r"D:\PS3\Game Folder\",
            r#"D:\Odd\Say "hi" \"#, r"\\?\D:\Long path\x.chd", "",
        ];
        for path in paths {
            assert_eq!(split(&quote(path)), [path], "{}", quote(path));
        }
        let line = join(&["-f", "-L", r"C:\RetroArch\cores\snes9x_libretro.dll", r"D:\ROMs\SNES\Super Game (USA).sfc"]);
        assert_eq!(
            split(&line),
            ["-f", "-L", r"C:\RetroArch\cores\snes9x_libretro.dll", r"D:\ROMs\SNES\Super Game (USA).sfc"]
        );
        assert_eq!(quote(r"D:\ROMs\plain.iso"), r"D:\ROMs\plain.iso", "no quotes where none are needed");
    }

    #[test]
    fn a_trailing_backslash_in_plain_quotes_would_swallow_the_quote() {
        // The check `quote` is there for must fail on the naive form.
        let naive = format!("\"{}\" -f", r"D:\PS3\Game Folder\");
        assert_ne!(split(&naive), [r"D:\PS3\Game Folder\", "-f"]);
        assert_eq!(split(&format!("{} -f", quote(r"D:\PS3\Game Folder\"))), [r"D:\PS3\Game Folder\", "-f"]);
    }

    #[test]
    fn the_players_arguments_get_the_game_in_place_of_rom() {
        let rom = r"D:\ROMs\N64\Racer (USA).z64";
        assert_eq!(split(&fill("", rom)), [rom]);
        assert_eq!(split(&fill("--fullscreen {rom}", rom)), ["--fullscreen", rom]);
        assert_eq!(split(&fill("--fullscreen \"{rom}\" --exit", rom)), ["--fullscreen", rom, "--exit"]);
        assert_eq!(split(&fill("-f -c config.ini", rom)), ["-f", "-c", "config.ini", rom]);
        assert_eq!(split(&fill("-rom={rom}", rom)), [format!("-rom={rom}")]);
    }
}
