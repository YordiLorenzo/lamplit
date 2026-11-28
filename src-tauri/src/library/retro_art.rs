// Art for emulated games (docs/emulators.md, decision 10): the thumbnails RetroArch has downloaded for its playlists
// first, then libretro's thumbnails online while the player lets Lamplit find art online. A box art is the cover, an
// in-game snap (else the title screen) the background; libretro has no logos to download. The player's choice in
// Change art (Steam's art, or none) and their own files win over both (art.rs, own_art.rs).
//
// Sources:
// - RetroArch's gfx/gfx_thumbnail.c (https://github.com/libretro/RetroArch, master on 2026-11-28):
//   gfx_thumbnail_fill_content_img makes the characters &*/:`"<>?\| of a name `_` and adds `.png`;
//   gfx_thumbnail_set_content_playlist names a thumbnail after the playlist label, then the content's file name
//   without its extension, then the label up to " ("; gfx_thumbnail_update_path looks in
//   `<thumbnails>\<system>\Named_Boxarts`, `Named_Snaps` and `Named_Titles`.
// - libretro's docs, "Custom thumbnails" (https://docs.libretro.com/guides/roms-playlists-thumbnails/), state the
//   same character rule and the same three names.
// - RetroArch's tasks/task_pl_thumbnail_download.c and file_path_special.h: the server's files are
//   `https://thumbnails.libretro.com/<system>/<Named_*>/<name>.png`, the path URL-encoded, one request at a time.
// - The server is filled from libretro's GitHub repositories, one per system, laid out as `<Named_*>/<name>.png` on
//   the branch `master` (https://github.com/libretro-thumbnails/libretro-thumbnails, README, "Thumbnail Server", and
//   .gitmodules). On 2026-11-28 the server answered 404 for every file, also for ones in those repositories, so a
//   file the server lacks is asked for at raw.githubusercontent.com too.

use super::art::{self, RETRY_SECS};
use super::{Art, Game, Library, own_art};
use crate::data::{self, data_dir};
use crate::events::{self, Event};
use crate::files::{nonempty, on_a_drive, write_atomic};
use crate::prefs;
use crate::stores::emulators::ArtKey;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

const SERVER: &str = "https://thumbnails.libretro.com";
const GITHUB: &str = "https://raw.githubusercontent.com/libretro-thumbnails";

/// The characters libretro's rule makes `_` in a thumbnail's name.
const SCRUBBED: &[char] = &['&', '*', '/', ':', '`', '"', '<', '>', '?', '\\', '|'];

#[derive(Clone, Copy)]
enum Kind {
    Boxart,
    Snap,
    Title,
}

impl Kind {
    fn folder(self) -> &'static str {
        match self {
            Kind::Boxart => "Named_Boxarts",
            Kind::Snap => "Named_Snaps",
            Kind::Title => "Named_Titles",
        }
    }
}

const COVER: &[Kind] = &[Kind::Boxart];
const BACKGROUND: &[Kind] = &[Kind::Snap, Kind::Title];
const KINDS: &[Kind] = &[Kind::Boxart, Kind::Snap, Kind::Title];

#[derive(Default, Serialize, Deserialize)]
struct Db {
    /// The URL of each file that wasn't there → when that was found.
    missing: HashMap<String, u64>,
}

const DB: &str = "art-libretro.json";

fn load() -> Db {
    data::load_or_default(DB)
}

fn save(db: &Db) {
    if let Err(e) = data::save(DB, db) {
        log::warn!("art: can't save {DB}: {e}");
    }
}

/// Where downloads of libretro's thumbnails go, laid out as on its server: `<system>\<Named_*>\<name>.png`.
pub(super) fn root() -> PathBuf {
    data_dir().join("art").join("libretro")
}

/// Where `g`'s art may be when it is an emulated game that shows libretro's art: the player chose no other.
pub(super) fn key(g: &Game) -> Option<&ArtKey> {
    g.emulator.as_ref().filter(|_| g.art_choice.is_none()).map(|e| &e.art)
}

/// A name's thumbnail file, with libretro's rule.
fn thumbnail_file(name: &str) -> String {
    format!("{}.png", name.replace(SCRUBBED, "_"))
}

/// The names to try, in turn. An empty one would ask for `.png`.
fn names(key: &ArtKey) -> impl Iterator<Item = &str> {
    key.names.iter().map(String::as_str).filter(|n| !n.trim().is_empty())
}

/// `name` as one part of a path on Windows, with the same `_` rule for what Windows can't take in a name (control
/// characters too), and `_` in front of a device name (`CON`, `NUL.png`), which Windows opens as the device. None for
/// a name that would climb out of its folder or name none ("..", "."), as a playlist's database name could.
/// Windows' rules: https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file
fn on_windows(name: &str) -> Option<String> {
    let safe: String = name.chars().map(|c| if SCRUBBED.contains(&c) || c.is_control() { '_' } else { c }).collect();
    if safe.trim_end_matches(['.', ' ']).is_empty() {
        return None;
    }
    let stem = safe.split('.').next().unwrap_or_default().trim_end().to_lowercase();
    let numbered =
        |prefix: &str| stem.strip_prefix(prefix).is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit());
    let device = matches!(stem.as_str(), "con" | "prn" | "aux" | "nul") || numbered("com") || numbered("lpt");
    Some(if device { format!("_{safe}") } else { safe })
}

/// One part of a URL's path, percent-encoded (RFC 3986, section 2.3): letters, digits and `-._~` stay, every other
/// byte of its UTF-8 becomes `%XX`. RetroArch's own encoder (libretro-common/net/net_http.c, net_http_urlencode_full)
/// leaves `#` as it is, which would end the path there.
fn encoded(part: &str) -> String {
    let mut out = String::with_capacity(part.len());
    for b in part.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// libretro's GitHub repository of `system`'s thumbnails: the system's name with spaces made `_` and what GitHub
/// doesn't take in a name left out ("Jump 'n Bump" is `Jump_n_Bump`), but for the four the list names otherwise.
/// Checked against all 124 systems in the .gitmodules of libretro-thumbnails on 2026-11-28.
fn repository(system: &str) -> String {
    const OTHER: &[(&str, &str)] = &[
        ("Atari - 8-bit Family", "Atari_-_8-bit"),
        ("NEC - PC-88", "NEC_-_PC-8001_-_PC-8801"),
        ("Nintendo - Nintendo 3DS (Digital)", "Nintendo_-_Nintendo_3DS_DLC"),
        ("Quake", "Quake1"),
    ];
    if let Some((_, repo)) = OTHER.iter().find(|(s, _)| *s == system) {
        return (*repo).to_string();
    }
    system
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('_'),
            c if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') => Some(c),
            _ => None,
        })
        .collect()
}

/// One of libretro's thumbnails: the URLs it may be at, in turn (its server, then its GitHub copy), and where its
/// download goes.
#[derive(Debug, PartialEq)]
struct Remote {
    urls: [String; 2],
    file: PathBuf,
}

/// The files of `kind` libretro may have for `key`, in the order they are tried: each system, each name.
fn remotes(root: &Path, key: &ArtKey, kind: Kind) -> Vec<Remote> {
    let mut out = Vec::new();
    for system in &key.systems {
        let Some(folder) = on_windows(system) else { continue };
        for name in names(key) {
            let file = thumbnail_file(name);
            let Some(saved) = on_windows(&file) else { continue };
            let (repo, kind, file) = (repository(system), kind.folder(), encoded(&file));
            out.push(Remote {
                urls: [
                    format!("{SERVER}/{}/{kind}/{file}", encoded(system)),
                    format!("{GITHUB}/{}/master/{kind}/{file}", encoded(&repo)),
                ],
                file: root.join(&folder).join(kind).join(saved),
            });
        }
    }
    out
}

/// The files of `kind` RetroArch may have downloaded for `key`, in the order it tries them. A thumbnails folder that
/// isn't on a drive is never read: Windows would sign in to that server with the player's account.
fn retroarch_files(key: &ArtKey, kind: Kind) -> Vec<PathBuf> {
    let Some(local) = key.local.as_deref().filter(|l| on_a_drive(l)) else { return Vec::new() };
    names(key).map(|n| local.join(kind.folder()).join(thumbnail_file(n))).collect()
}

/// The art on disk for `key`: RetroArch's thumbnails first, then Lamplit's downloads in `root`.
pub(super) fn on_disk(root: &Path, key: &ArtKey) -> Art {
    let find = |kinds: &[Kind]| {
        let retroarch = kinds.iter().flat_map(|&k| retroarch_files(key, k));
        let downloaded = kinds.iter().flat_map(|&k| remotes(root, key, k).into_iter().map(|r| r.file));
        retroarch.chain(downloaded).find(|p| nonempty(p)).map(|p| p.to_string_lossy().into_owned())
    };
    Art { portrait: find(COVER), hero: find(BACKGROUND), logo: None }
}

/// RetroArch's thumbnail folders of `games`, for the page's asset scope: only the folders Lamplit reads files from,
/// without their subfolders, as for the capture folders (captures.rs).
pub(super) fn retroarch_folders(games: &[Game]) -> BTreeSet<PathBuf> {
    let locals = games.iter().filter_map(|g| g.emulator.as_ref()?.art.local.as_deref()).filter(|l| on_a_drive(l));
    locals.flat_map(|l| KINDS.iter().map(|k| l.join(k.folder()))).collect()
}

/// The answer to a request for one file: its bytes, Ok(None) when it isn't there.
type Reply = Result<Option<Vec<u8>>, ureq::Error>;

/// libretro's two hosts for one pass, one request at a time. `get` asks for one file, Ok(None) when it isn't there;
/// `allowed` says whether the player still lets Lamplit find art online. The first request that can't reach a host
/// ends the pass's requests to it, as for Steam's store (art.rs SteamStore): a dead connection costs one timeout, not
/// one per game, and the next scan tries again.
struct Server<G, A> {
    get: G,
    allowed: A,
    /// The hosts that couldn't be reached.
    offline: Vec<&'static str>,
    requests: usize,
    files: usize,
}

impl<G, A> Server<G, A>
where
    G: FnMut(&str) -> Reply,
    A: Fn() -> bool,
{
    fn new(get: G, allowed: A) -> Self {
        Server { get, allowed, offline: Vec::new(), requests: 0, files: 0 }
    }

    fn host(url: &str) -> &'static str {
        if url.starts_with(SERVER) { SERVER } else { GITHUB }
    }

    /// One of the hosts may still be asked.
    fn online(&self) -> bool {
        (self.allowed)() && self.offline.len() < 2
    }

    fn reaches(&self, url: &str) -> bool {
        self.online() && !self.offline.contains(&Self::host(url))
    }

    fn failed(&mut self, url: &str, e: &ureq::Error) {
        log::warn!("art: {url} failed: {e}");
        let host = Self::host(url);
        // Too many requests: GitHub limits clients without an account, and every further request would fail too.
        let limited = matches!(e, ureq::Error::StatusCode(429));
        if (art::unreachable(e) || limited) && !self.offline.contains(&host) {
            log::warn!("art: {host} can't be reached, so no more art from it until the next scan");
            self.offline.push(host);
        }
    }
}

/// A libretro pass runs: one at a time.
static FETCHING: AtomicBool = AtomicBool::new(false);

/// Fetches the emulated games' missing art from libretro on a thread of its own, unless a pass runs already (the next
/// scan's pass gets what it misses). A first pass over a big ROM collection makes thousands of requests, and the scan
/// waits for none of them: new installs and emulator switches reach the row meanwhile.
pub(super) fn fetch_in_background(app: &AppHandle, games: &[Game]) {
    let games: Vec<Game> = games.iter().filter(|g| key(g).is_some()).cloned().collect();
    if games.is_empty() || FETCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        fetch_missing(&app, &games);
        FETCHING.store(false, Ordering::SeqCst);
    });
}

/// Fetches the art still missing for the emulated games from libretro, after Steam's part (art.rs fetch_missing),
/// and puts it in the library and tells the page, game by game.
fn fetch_missing(app: &AppHandle, games: &[Game]) {
    // HTTPS only, redirects included: the answers become files the page shows.
    let agent: ureq::Agent = art::agent_config().https_only(true).build().into();
    let mut server = Server::new(|url: &str| art::image(&agent, url), || prefs::get(app).online_art);
    let mut db = load();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    fetch_games(&root(), games, &mut db, now, &mut server, |g, found| {
        if app.state::<Library>().set_art(g, &found) {
            events::emit(app, Event::Art { id: &g.id, art: &found });
        }
    });
    if server.requests > 0 {
        log::info!("art: libretro: {} files downloaded in {} requests", server.files, server.requests);
    }
    // What was missing longer ago is asked for again anyway, so the file keeps about a week's answers.
    db.missing.retain(|_, at| now.saturating_sub(*at) < RETRY_SECS);
    save(&db);
}

/// Fetches what each of `games` that shows libretro's art lacks into `root`, and hands `show` each game's art (under
/// the player's own files) that differs from what it showed.
fn fetch_games<G, A>(
    root: &Path,
    games: &[Game],
    db: &mut Db,
    now: u64,
    server: &mut Server<G, A>,
    mut show: impl FnMut(&Game, Art),
) where
    G: FnMut(&str) -> Reply,
    A: Fn() -> bool,
{
    for g in games {
        let Some(key) = key(g) else { continue };
        let have = on_disk(root, key);
        if have.portrait.is_some() && have.hero.is_some() {
            continue;
        }
        if !server.online() {
            return;
        }
        if have.portrait.is_none() {
            fetch_first(key, COVER, db, now, server, root);
        }
        if have.hero.is_none() {
            fetch_first(key, BACKGROUND, db, now, server, root);
        }
        let found = own_art::over(on_disk(root, key), &g.own_art);
        if found != g.art {
            show(g, found);
        }
    }
}

/// Downloads the first of `kinds`' files libretro has for `key` into `root`. A URL that had no file less than
/// RETRY_SECS ago isn't asked again; one whose request failed is, on the next scan.
fn fetch_first<G, A>(key: &ArtKey, kinds: &[Kind], db: &mut Db, now: u64, server: &mut Server<G, A>, root: &Path)
where
    G: FnMut(&str) -> Reply,
    A: Fn() -> bool,
{
    for remote in kinds.iter().flat_map(|&k| remotes(root, key, k)) {
        for url in remote.urls {
            if db.missing.get(&url).is_some_and(|at| now.saturating_sub(*at) < RETRY_SECS) {
                continue;
            }
            if !server.online() {
                return;
            }
            if !server.reaches(&url) {
                continue;
            }
            server.requests += 1;
            match (server.get)(&url) {
                Ok(Some(bytes)) => {
                    let made = remote.file.parent().map_or(Ok(()), std::fs::create_dir_all);
                    match made.and_then(|()| write_atomic(&remote.file, &bytes)) {
                        Ok(()) => server.files += 1,
                        Err(e) => log::warn!("art: can't save {}: {e}", remote.file.display()),
                    }
                    return;
                }
                Ok(None) => {
                    db.missing.insert(url, now);
                }
                Err(e) => server.failed(&url, &e),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{ArtChoice, Launch, OwnArt};
    use crate::stores::emulators::Emulated;
    use crate::stores::emulators::tests::{put, scratch};
    use std::cell::RefCell;

    const SNES: &str = "Nintendo - Super Nintendo Entertainment System";
    const SNES_URL: &str = "Nintendo%20-%20Super%20Nintendo%20Entertainment%20System";
    const SNES_REPO: &str = "Nintendo_-_Super_Nintendo_Entertainment_System";

    fn art_key(names: &[&str], local: Option<PathBuf>) -> ArtKey {
        ArtKey { systems: vec![SNES.into()], names: names.iter().map(|&n| n.into()).collect(), local }
    }

    fn game(id: &str, key: ArtKey) -> Game {
        let mut g = Game::new(id.into(), id.into(), None, PathBuf::new(), Launch::Uri(String::new()));
        g.emulator = Some(Emulated { key: "retroarch".into(), name: "RetroArch".into(), platform: None, art: key });
        g
    }

    /// The server's URL and the GitHub copy's of a SNES thumbnail.
    fn snes(kind: &str, file: &str) -> [String; 2] {
        [format!("{SERVER}/{SNES_URL}/{kind}/{file}"), format!("{GITHUB}/{SNES_REPO}/master/{kind}/{file}")]
    }

    /// What the fake server answers for a URL. A URL it isn't given has no file there.
    #[derive(Clone, Copy)]
    enum Answer {
        File(&'static [u8]),
        /// An error from the host (503).
        Busy,
        /// The host can't be reached.
        Unreachable,
        /// Too many requests (429).
        Limited,
    }

    /// libretro's hosts, answering from a list and keeping the URLs asked for.
    struct Fake {
        answers: HashMap<String, Answer>,
        asked: RefCell<Vec<String>>,
    }

    impl Fake {
        fn new(answers: Vec<(String, Answer)>) -> Self {
            Fake { answers: answers.into_iter().collect(), asked: RefCell::default() }
        }

        fn server(&self, allowed: bool) -> Server<impl FnMut(&str) -> Reply, impl Fn() -> bool> {
            let get = move |url: &str| {
                self.asked.borrow_mut().push(url.to_string());
                match self.answers.get(url) {
                    Some(Answer::File(bytes)) => Ok(Some(bytes.to_vec())),
                    Some(Answer::Busy) => Err(ureq::Error::StatusCode(503)),
                    Some(Answer::Unreachable) => Err(ureq::Error::ConnectionFailed),
                    Some(Answer::Limited) => Err(ureq::Error::StatusCode(429)),
                    None => Ok(None),
                }
            };
            Server::new(get, move || allowed)
        }

        fn asked(&self) -> Vec<String> {
            self.asked.borrow_mut().drain(..).collect()
        }
    }

    #[test]
    fn names_follow_libretros_rule() {
        assert_eq!(thumbnail_file(r#"Q*Bert: "Qubes" <Mine> & Co/1?|\`"#), "Q_Bert_ _Qubes_ _Mine_ _ Co_1____.png");
        // Negative control: what the rule doesn't name stays as it is.
        assert_eq!(thumbnail_file("Tetris (World) (Rev 1) [!] #1 'em"), "Tetris (World) (Rev 1) [!] #1 'em.png");
    }

    #[test]
    fn urls_encode_each_part_of_the_path_on_both_hosts() {
        let key = art_key(&["Rock & Roll Racing (USA)", "Puyo #1 (Japan)", "Pokémon"], None);
        let urls: Vec<[String; 2]> =
            remotes(Path::new(r"C:\art"), &key, Kind::Boxart).into_iter().map(|r| r.urls).collect();
        assert_eq!(
            urls,
            [
                snes("Named_Boxarts", "Rock%20_%20Roll%20Racing%20%28USA%29.png"),
                snes("Named_Boxarts", "Puyo%20%231%20%28Japan%29.png"),
                snes("Named_Boxarts", "Pok%C3%A9mon.png"),
            ]
        );
        assert!(urls.iter().flatten().all(|u| u.starts_with("https://")));
        assert_eq!(
            snes("Named_Boxarts", "x")[1],
            concat!(
                "https://raw.githubusercontent.com/libretro-thumbnails/",
                "Nintendo_-_Super_Nintendo_Entertainment_System/master/Named_Boxarts/x"
            )
        );
        // The GitHub copies' names, from libretro-thumbnails' .gitmodules.
        assert_eq!(repository("Nintendo - Game Boy"), "Nintendo_-_Game_Boy");
        assert_eq!(repository("Jump 'n Bump"), "Jump_n_Bump");
        assert_eq!(repository("Sony - PlayStation 3 (Downloadable)"), "Sony_-_PlayStation_3_Downloadable");
        assert_eq!(repository("Philips - Videopac+"), "Philips_-_Videopac");
        assert_eq!(repository("Atari - 8-bit Family"), "Atari_-_8-bit");
    }

    #[test]
    fn downloads_are_laid_out_as_on_the_server() {
        let root = Path::new(r"C:\lamplit\art\libretro");
        let found = remotes(root, &art_key(&["Rock & Roll Racing (USA)"], None), Kind::Snap);
        assert_eq!(found[0].file, root.join(SNES).join("Named_Snaps").join("Rock _ Roll Racing (USA).png"));
        // A part Windows can't take gets the same rule, a device name a `_` in front; the URL keeps libretro's name.
        let odd = ArtKey {
            systems: vec!["Odd: System?".into(), "..".into(), "AUX".into()],
            names: vec!["Con".into(), " ".into()],
            local: None,
        };
        let found = remotes(root, &odd, Kind::Title);
        let files: Vec<&Path> = found.iter().map(|r| r.file.as_path()).collect();
        assert_eq!(
            files,
            [root.join(r"Odd_ System_\Named_Titles\_Con.png"), root.join(r"_AUX\Named_Titles\_Con.png")],
            "a system that climbs out of the folder, and an empty name, are left out"
        );
        assert_eq!(found[0].urls[0], format!("{SERVER}/Odd%3A%20System%3F/Named_Titles/Con.png"));
        assert_eq!(found[1].urls[1], format!("{GITHUB}/AUX/master/Named_Titles/Con.png"));
        assert_eq!(on_windows("Com1.png").as_deref(), Some("_Com1.png"));
        assert_eq!(on_windows("Commando (USA).png").as_deref(), Some("Commando (USA).png"));
        assert_eq!(on_windows("..."), None);
    }

    #[test]
    fn finds_retroarchs_thumbnails_by_kind_then_name() {
        let root = scratch("retro-art-local");
        let local = root.join(r"RetroArch\thumbnails").join(SNES);
        let downloads = root.join("libretro");
        let k =
            art_key(&["Q*Bert's Qubes (USA)", "Q-Bert's Qubes (USA) (1983)", "Q*Bert's Qubes"], Some(local.clone()));
        let at = |kind: &str, file: &str| local.join(kind).join(file);
        let shown = |p: &Path| Some(p.to_string_lossy().into_owned());
        assert_eq!(on_disk(&downloads, &k), Art::default());

        let short = put(&at("Named_Boxarts", "Q_Bert's Qubes.png"), "png");
        assert_eq!(on_disk(&downloads, &k).portrait, shown(&short));
        let file = put(&at("Named_Boxarts", "Q-Bert's Qubes (USA) (1983).png"), "png");
        assert_eq!(on_disk(&downloads, &k).portrait, shown(&file), "the file's name before the short name");
        let label = put(&at("Named_Boxarts", "Q_Bert's Qubes (USA).png"), "png");
        assert_eq!(on_disk(&downloads, &k).portrait, shown(&label), "the label first");

        let title = put(&at("Named_Titles", "Q_Bert's Qubes (USA).png"), "png");
        assert_eq!(on_disk(&downloads, &k).hero, shown(&title));
        let snap = put(&at("Named_Snaps", "Q_Bert's Qubes.png"), "png");
        assert_eq!(on_disk(&downloads, &k).hero, shown(&snap), "a snap, even by its short name, before a title");
        assert_eq!(on_disk(&downloads, &k).logo, None);

        // An empty file shows nothing, so the next name counts.
        put(&at("Named_Snaps", "Q_Bert's Qubes (USA).png"), "");
        assert_eq!(on_disk(&downloads, &k).hero, shown(&snap));

        // Lamplit's downloads come after RetroArch's own.
        let got = put(&downloads.join(SNES).join(r"Named_Boxarts\Q_Bert's Qubes (USA).png"), "png");
        assert_eq!(on_disk(&downloads, &k).portrait, shown(&label));
        for f in [&short, &file, &label] {
            std::fs::remove_file(f).unwrap();
        }
        assert_eq!(on_disk(&downloads, &k).portrait, shown(&got));

        // Negative control: a box art doesn't become the background, and another game's isn't picked.
        let mario = put(&at("Named_Boxarts", "Super Mario World (USA).png"), "png");
        assert_eq!(on_disk(&downloads, &art_key(&["Super Mario World (USA)"], Some(local.clone()))).hero, None);
        assert_ne!(on_disk(&downloads, &k).portrait, shown(&mario));
        // A thumbnails folder on a server is never read.
        let nas = art_key(&["A"], Some(PathBuf::from(r"\\nas\thumbnails\SNES")));
        assert!(retroarch_files(&nas, Kind::Boxart).is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_page_may_read_retroarchs_thumbnail_folders_only() {
        let local = PathBuf::from(r"D:\RetroArch\thumbnails").join(SNES);
        let games = [
            game("a", art_key(&["A"], Some(local.clone()))),
            game("b", art_key(&["B"], Some(local.clone()))),
            game("c", art_key(&["C"], Some(PathBuf::from(r"\\nas\thumbnails\SNES")))),
        ];
        let folders: Vec<PathBuf> = retroarch_folders(&games).into_iter().collect();
        assert_eq!(folders, [local.join("Named_Boxarts"), local.join("Named_Snaps"), local.join("Named_Titles")]);
    }

    #[test]
    fn downloads_the_first_file_libretro_has_and_shows_it() {
        let root = scratch("retro-art-fetch");
        let g = game("racer", art_key(&["Racer (USA)", "Racer (USA) [!]"], None));
        let [box_server, box_github] = snes("Named_Boxarts", "Racer%20%28USA%29%20%5B%21%5D.png");
        let [title_server, _] = snes("Named_Titles", "Racer%20%28USA%29.png");
        // The server lacks the box art, which its GitHub copy has.
        let fake = Fake::new(vec![(box_github.clone(), Answer::File(b"box")), (title_server, Answer::File(b"title"))]);
        let mut db = Db::default();
        let mut shown = Vec::new();
        let mut server = fake.server(true);
        fetch_games(&root, std::slice::from_ref(&g), &mut db, 1_000, &mut server, |g, art| {
            shown.push((g.id.clone(), art));
        });
        assert_eq!((server.requests, server.files), (9, 2));
        let asked: Vec<String> = [
            snes("Named_Boxarts", "Racer%20%28USA%29.png").to_vec(),
            vec![box_server, box_github],
            snes("Named_Snaps", "Racer%20%28USA%29.png").to_vec(),
            snes("Named_Snaps", "Racer%20%28USA%29%20%5B%21%5D.png").to_vec(),
            snes("Named_Titles", "Racer%20%28USA%29.png")[..1].to_vec(),
        ]
        .concat();
        assert_eq!(fake.asked(), asked);
        let cover = root.join(SNES).join(r"Named_Boxarts\Racer (USA) [!].png");
        let title = root.join(SNES).join(r"Named_Titles\Racer (USA).png");
        assert_eq!(std::fs::read(&cover).unwrap(), b"box");
        let art = Art {
            portrait: Some(cover.to_string_lossy().into()),
            hero: Some(title.to_string_lossy().into()),
            logo: None,
        };
        assert_eq!(shown, [("racer".to_string(), art.clone())]);
        assert_eq!(on_disk(&root, &g.emulator.as_ref().unwrap().art), art);

        // With all of it on disk nothing is asked for again, and nothing new is shown.
        let mut again = Vec::new();
        let shown_game = Game { art: art.clone(), ..g.clone() };
        fetch_games(&root, &[shown_game], &mut db, 2_000, &mut fake.server(true), |_, art| again.push(art));
        assert!(fake.asked().is_empty() && again.is_empty());

        // The player's own cover shows over libretro's.
        let own = OwnArt { portrait: Some("mine.png".into()), ..OwnArt::default() };
        let other = Game { own_art: own, ..game("other", art_key(&["Other (USA)"], None)) };
        let snap = Fake::new(vec![(snes("Named_Snaps", "Other%20%28USA%29.png")[0].clone(), Answer::File(b"snap"))]);
        let mut seen = Vec::new();
        fetch_games(&root, &[other], &mut db, 2_000, &mut snap.server(true), |_, art| seen.push(art));
        assert_eq!(seen[0].portrait.as_deref(), Some("mine.png"));
        assert!(seen[0].hero.as_deref().is_some_and(|h| h.ends_with(r"Named_Snaps\Other (USA).png")));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_missing_file_is_asked_for_again_after_seven_days() {
        let root = scratch("retro-art-retry");
        let g = game("gone", art_key(&["Gone (USA)"], None));
        let fake = Fake::new(Vec::new());
        let mut db = Db::default();
        let t0 = 1_000_000;
        fetch_games(&root, std::slice::from_ref(&g), &mut db, t0, &mut fake.server(true), |_, _| {});
        assert_eq!(fake.asked().len(), 6, "box art, snap and title, on both hosts");
        assert_eq!(db.missing.len(), 6);
        fetch_games(&root, std::slice::from_ref(&g), &mut db, t0 + RETRY_SECS - 1, &mut fake.server(true), |_, _| {});
        assert!(fake.asked().is_empty(), "remembered for a week");
        fetch_games(&root, std::slice::from_ref(&g), &mut db, t0 + RETRY_SECS, &mut fake.server(true), |_, _| {});
        assert_eq!(fake.asked().len(), 6, "asked again");

        // An error from a host is no answer: the next pass asks again.
        let [snap, _] = snes("Named_Snaps", "Gone%20%28USA%29.png");
        let busy = Fake::new(vec![(snap.clone(), Answer::Busy)]);
        let mut db = Db::default();
        fetch_games(&root, std::slice::from_ref(&g), &mut db, t0, &mut busy.server(true), |_, _| {});
        assert_eq!(busy.asked().len(), 6, "a 503 ends only its own request");
        assert!(!db.missing.contains_key(&snap) && db.missing.len() == 5);
        fetch_games(&root, std::slice::from_ref(&g), &mut db, t0 + 1, &mut busy.server(true), |_, _| {});
        assert_eq!(busy.asked(), [snap]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_failed_connection_ends_the_pass_on_that_host_and_find_art_online_off_on_both() {
        let root = scratch("retro-art-offline");
        let games = [game("a", art_key(&["A"], None)), game("b", art_key(&["B"], None))];
        let urls = |host: usize| {
            ["A", "B"]
                .into_iter()
                .flat_map(move |n| KINDS.iter().map(move |k| snes(k.folder(), &format!("{n}.png"))[host].clone()))
        };
        // The server can't be reached: one try, then only the GitHub copy is asked.
        let server_down = Fake::new(urls(0).map(|u| (u, Answer::Unreachable)).collect());
        let mut db = Db::default();
        fetch_games(&root, &games, &mut db, 0, &mut server_down.server(true), |_, _| {});
        let asked = server_down.asked();
        assert_eq!(asked.len(), 1 + 6, "{asked:?}");
        assert!(asked[1..].iter().all(|u| u.starts_with(GITHUB)));
        // No network at all: one timeout per host, not one per game.
        let dead = Fake::new(urls(0).chain(urls(1)).map(|u| (u, Answer::Unreachable)).collect());
        let mut db = Db::default();
        fetch_games(&root, &games, &mut db, 0, &mut dead.server(true), |_, _| {});
        assert_eq!(dead.asked().len(), 2);
        assert!(db.missing.is_empty());

        // GitHub limits clients without an account: once it says so, the pass stops asking it.
        let limited = Fake::new(urls(0).chain(urls(1)).map(|u| (u, Answer::Limited)).collect());
        let mut db = Db::default();
        fetch_games(&root, &games, &mut db, 0, &mut limited.server(true), |_, _| {});
        assert_eq!(limited.asked().len(), 2, "every request after a 429 would fail too");
        assert!(db.missing.is_empty(), "a 429 says nothing about the file");

        let off = Fake::new(Vec::new());
        fetch_games(&root, &games, &mut db, 0, &mut off.server(false), |_, _| {});
        assert!(off.asked().is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_game_with_art_the_player_chose_is_left_to_steam() {
        let root = scratch("retro-art-chosen");
        let mut steam = game("steam", art_key(&["A"], None));
        steam.art_choice = Some(ArtChoice::Steam(1_091_500));
        let mut none = game("none", art_key(&["B"], None));
        none.art_choice = Some(ArtChoice::None);
        let not_emulated = Game::new("epic:x".into(), "X".into(), None, PathBuf::new(), Launch::Uri(String::new()));
        let fake = Fake::new(Vec::new());
        fetch_games(&root, &[steam, none, not_emulated], &mut Db::default(), 0, &mut fake.server(true), |_, _| {});
        assert!(fake.asked().is_empty());
        let _ = std::fs::remove_dir_all(root);
    }
}
