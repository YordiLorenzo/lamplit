// Cover, hero and logo art. Steam's own library cache first, then Steam's public store (no key needed) while the
// player lets Lamplit find art online. Games from other stores are matched to their Steam page by name
// (name_match.rs), so their names go to Steam's store search. The player can choose another app's art, or none, in
// Change art, and give a game files of their own, which show in place of Steam's (own_art.rs). Downloads and lookups
// are cached in the data folder (art\<appid>\ and art.json). An emulated game's name never goes to Steam: its art is
// RetroArch's thumbnails and libretro's (retro_art.rs), unless the player chose a Steam app's art, or none, in Change
// art.

use super::{Art, ArtChoice, Game};
use super::{name_match, own_art, retro_art};
use crate::data::{self, data_dir};
use crate::error::{Error, Result};
use crate::events::{self, Event};
use crate::files::{nonempty, write_atomic};
use crate::prefs;
use crate::stores::steam;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

/// How long a name that matched nothing, or art the store didn't have, waits before Lamplit asks again.
pub(super) const RETRY_SECS: u64 = 7 * 86_400;
const CDN: &str = "https://shared.steamstatic.com/store_item_assets/";
/// The most appids one GetItems call asks about. They travel in the URL, which servers cap at about 8 KB.
const ITEMS_PER_CALL: usize = 50;

#[derive(Default, Serialize, Deserialize)]
struct Db {
    /// Game id → Steam appid found by name (None = searched, nothing matched).
    lookups: HashMap<String, Lookup>,
    /// Appid → when its art was last fetched from the store.
    fetched: HashMap<u32, u64>,
}

#[derive(Serialize, Deserialize)]
struct Lookup {
    appid: Option<u32>,
    at: u64,
}

const DB: &str = "art.json";

fn load() -> Db {
    data::load_or_default(DB)
}

fn save(db: &Db) {
    if let Err(e) = data::save(DB, db) {
        log::warn!("art: can't save {DB}: {e}");
    }
}

/// The art Lamplit downloads, one folder per Steam app id.
fn downloads() -> PathBuf {
    data_dir().join("art")
}

/// Steam's own library art, one folder per app id.
fn steam_library_cache() -> Option<PathBuf> {
    steam::path().map(|root| root.join(r"appcache\librarycache"))
}

/// Lets the page load files from the folders art comes from: Lamplit's downloads, Steam's cache and the RetroArch
/// thumbnail folders `games` use. tauri.conf.json gives the asset protocol no folder at all; captures.rs opens only
/// the capture folders a game's menu needs. Runs with every scan, so a Steam installed while Lamplit runs, or a
/// RetroArch playlist added, is covered too.
pub fn open_folders_to_page(app: &AppHandle, games: &[Game]) -> tauri::Result<()> {
    let scope = app.asset_protocol_scope();
    scope.allow_directory(downloads(), true)?;
    if let Some(cache) = steam_library_cache() {
        scope.allow_directory(cache, true)?;
    }
    for folder in retro_art::retroarch_folders(games) {
        scope.allow_directory(folder, false)?;
    }
    Ok(())
}

fn art_dir(appid: u32) -> PathBuf {
    downloads().join(appid.to_string())
}

fn path_string(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// Steam keeps library art in `<cache>\<appid>\`, newer files in a hash subfolder. An empty file there shows nothing,
/// so Lamplit downloads its own copy instead.
fn steam_cache(cache: &Path, appid: u32) -> Art {
    let mut files: HashMap<String, PathBuf> = HashMap::new();
    let mut dirs = vec![cache.join(appid.to_string())];
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() {
                dirs.push(e.path());
            } else if meta.len() > 0 {
                files.insert(e.file_name().to_string_lossy().to_lowercase(), e.path());
            }
        }
    }
    let pick = |names: &[&str]| names.iter().find_map(|n| files.get(*n)).map(|p| path_string(p));
    Art {
        portrait: pick(&[
            "library_600x900_2x.jpg", "library_600x900.jpg", "library_capsule_2x.jpg", "library_capsule.jpg",
        ]),
        hero: pick(&["library_hero_2x.jpg", "library_hero.jpg"]),
        logo: pick(&["logo_2x.png", "logo.png"]),
    }
}

fn downloaded(appid: u32) -> Art {
    let dir = art_dir(appid);
    let have = |name: &str| {
        let p = dir.join(name);
        nonempty(&p).then(|| path_string(&p))
    };
    Art { portrait: have("portrait.jpg"), hero: have("hero.jpg"), logo: have("logo.png") }
}

/// The art on disk for `appid`: Steam's library cache (`cache`, when Steam is installed) first, then Lamplit's own.
fn local(cache: Option<&Path>, appid: u32) -> Art {
    let (a, b) = (cache.map(|c| steam_cache(c, appid)).unwrap_or_default(), downloaded(appid));
    Art { portrait: a.portrait.or(b.portrait), hero: a.hero.or(b.hero), logo: a.logo.or(b.logo) }
}

fn complete(art: &Art) -> bool {
    art.portrait.is_some() && art.hero.is_some() && art.logo.is_some()
}

/// Art already on disk, without touching the network, so the list shows at once.
pub fn from_disk(games: &mut [Game]) {
    let (db, cache, libretro) = (load(), steam_library_cache(), retro_art::root());
    for g in games {
        g.art = on_disk(g, &db, cache.as_deref(), &libretro);
    }
}

/// The art on disk `g` shows, with Steam's library cache in `cache` and libretro's downloads in `libretro`: an
/// emulated game's own (retro_art.rs), else Steam's for the app it shows, under the player's own files.
fn on_disk(g: &Game, db: &Db, cache: Option<&Path>, libretro: &Path) -> Art {
    let found = if let Some(key) = retro_art::key(g) {
        retro_art::on_disk(libretro, key)
    } else {
        let known = g.steam_appid.or_else(|| db.lookups.get(&g.id).and_then(|l| l.appid));
        shown_appid(g, known).map(|appid| local(cache, appid)).unwrap_or_default()
    };
    own_art::over(found, &g.own_art)
}

/// The Steam app whose art `g` shows: the one the player chose, none if they chose no art, else `known` (the game's
/// own, or the one found by name).
fn shown_appid(g: &Game, known: Option<u32>) -> Option<u32> {
    match g.art_choice {
        Some(ArtChoice::Steam(appid)) => Some(appid),
        Some(ArtChoice::None) => None,
        None => known,
    }
}

/// Details use a known Steam match even when the player has hidden the cover art.
pub(super) fn details_appid(g: &Game) -> Option<u32> {
    if let Some(ArtChoice::Steam(appid)) = g.art_choice {
        return Some(appid);
    }
    g.steam_appid.or_else(|| load().lookups.get(&g.id).and_then(|l| l.appid))
}

/// Fetches the art still missing from Steam's store, then the emulated games' from libretro (retro_art.rs), and puts
/// it in the library and tells the page, game by game.
pub fn fetch_missing(app: &AppHandle, games: &[Game]) {
    fetch_from_steam(app, games);
    retro_art::fetch_in_background(app, games);
}

fn fetch_from_steam(app: &AppHandle, games: &[Game]) {
    let mut store = SteamStore::new(app);
    let mut db = load();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let appids = appids_for(games, &mut db, &mut store, now);
    save(&db);

    let cache = steam_library_cache();
    let mut art: HashMap<u32, Art> = appids.iter().flatten().map(|&a| (a, local(cache.as_deref(), a))).collect();
    let mut need: HashSet<u32> = art
        .iter()
        .filter(|(a, have)| !complete(have) && db.fetched.get(a).is_none_or(|t| now.saturating_sub(*t) >= RETRY_SECS))
        .map(|(a, _)| *a)
        .collect();
    let (assets, answered) = store.assets(&need);

    for (g, appid) in games.iter().zip(appids) {
        let Some(appid) = appid else { continue };
        if need.remove(&appid) && store.online() {
            // Remember the attempt only when the store answered: until then the next scan tries again.
            if download(&mut store, appid, &art[&appid], assets.get(&appid)) && answered.contains(&appid) {
                db.fetched.insert(appid, now);
            }
            art.insert(appid, local(cache.as_deref(), appid));
        }
        let found = own_art::over(art[&appid].clone(), &g.own_art);
        if found != g.art && app.state::<super::Library>().set_art(g, &found) {
            events::emit(app, Event::Art { id: &g.id, art: &found });
        }
    }
    save(&db);
}

/// Each game's Steam appid: the one the player chose, else its own, else one an earlier scan found by name, else a
/// search now. A name that matched nothing is searched again after RETRY_SECS.
fn appids_for(games: &[Game], db: &mut Db, store: &mut SteamStore, now: u64) -> Vec<Option<u32>> {
    let mut appids = Vec::with_capacity(games.len());
    for g in games {
        if g.art_choice.is_some() {
            appids.push(shown_appid(g, None));
            continue;
        }
        // Retro titles match the wrong apps on Steam's store, so an emulated game's name never goes there.
        if g.emulator.is_some() {
            appids.push(None);
            continue;
        }
        let known = db.lookups.get(&g.id).filter(|l| l.appid.is_some() || now.saturating_sub(l.at) < RETRY_SECS);
        let appid = match (g.steam_appid, known) {
            (Some(a), _) => Some(a),
            (None, Some(l)) => l.appid,
            (None, None) if !store.online() => None,
            (None, None) => match store.search(&g.name) {
                Ok(found) => {
                    log::info!("art: {} → Steam appid {found:?}", g.name);
                    db.lookups.insert(g.id.clone(), Lookup { appid: found, at: now });
                    found
                }
                // Nothing is remembered, so the next scan tries again.
                Err(e) => {
                    store.failed(&format!("lookup for {}", g.name), &e);
                    None
                }
            },
        };
        appids.push(appid);
    }
    appids
}

/// Downloads the files `have` lacks. False when one may still come: a request failed, the pass stopped going online,
/// or a file couldn't be saved.
fn download(store: &mut SteamStore, appid: u32, have: &Art, assets: Option<&Assets>) -> bool {
    download_files(store, appid, candidate_urls(appid, have, assets))
}

/// Downloads each file from the first of its URLs the store has, as `download` does.
fn download_files(store: &mut SteamStore, appid: u32, files: Vec<(&str, Vec<String>)>) -> bool {
    let dir = art_dir(appid);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        log::warn!("art: can't make {}: {e}", dir.display());
        return false;
    }
    let mut settled = true;
    for (file, urls) in files {
        let mut got = None;
        for url in &urls {
            if !store.online() {
                return false;
            }
            match store.image(url) {
                Ok(Some(bytes)) => {
                    got = Some(bytes);
                    break;
                }
                Ok(None) => {}
                Err(e) => {
                    store.failed(url, &e);
                    settled = false;
                }
            }
        }
        match got {
            Some(bytes) => {
                if let Err(e) = write_atomic(&dir.join(file), &bytes) {
                    log::warn!("art: can't save {file} for appid {appid}: {e}");
                    settled = false;
                }
            }
            None => log::info!("art: no {file} for appid {appid}"),
        }
    }
    settled
}

/// The files to download for `appid` (those `have` lacks), each with the URLs to try in turn: the store's current
/// file, then the fixed paths older games still use.
fn candidate_urls(appid: u32, have: &Art, assets: Option<&Assets>) -> Vec<(&'static str, Vec<String>)> {
    let legacy = |file: &str| format!("{CDN}steam/apps/{appid}/{file}");
    let with_legacy =
        |current: Option<&String>, file: &str| current.cloned().into_iter().chain([legacy(file)]).collect();
    let mut out = Vec::new();
    if have.portrait.is_none() {
        out.push(("portrait.jpg", with_legacy(assets.and_then(|a| a.portrait.as_ref()), "library_600x900_2x.jpg")));
    }
    if have.hero.is_none() {
        out.push(("hero.jpg", with_legacy(assets.and_then(|a| a.hero.as_ref()), "library_hero.jpg")));
    }
    if have.logo.is_none() {
        out.push(("logo.png", vec![legacy("logo_2x.png"), legacy("logo.png")]));
    }
    out
}

/// A match on Steam's store the player can choose in Change art: an app, its name, and its cover when it has one.
#[derive(Serialize)]
pub struct Candidate {
    pub appid: u32,
    pub name: String,
    pub portrait: Option<String>,
}

/// What a Change art search finds on Steam's store for `query`, each with its cover, which is downloaded to where the
/// art of a chosen app goes.
pub fn candidates(app: &AppHandle, query: &str) -> Result<Vec<Candidate>> {
    let mut store = SteamStore::new(app);
    if !store.online() {
        return Err(offline());
    }
    let found = store.store_search(query).map_err(|e| unreached(&mut store, "search", &e))?;
    log::info!("art: Change art search for {query}: {} found", found.len());
    let (assets, _) = store.assets(&found.iter().map(|(appid, _)| *appid).collect());
    let cache = steam_library_cache();
    let mut out = Vec::with_capacity(found.len());
    for (appid, name) in found {
        let have = local(cache.as_deref(), appid);
        if have.portrait.is_none() && store.online() {
            let cover =
                candidate_urls(appid, &have, assets.get(&appid)).into_iter().filter(|(f, _)| *f == "portrait.jpg");
            download_files(&mut store, appid, cover.collect());
        }
        out.push(Candidate { appid, name, portrait: local(cache.as_deref(), appid).portrait });
    }
    Ok(out)
}

/// Downloads the art of `appid` that isn't on the PC yet, for the player who chose it in Change art. Steam may have
/// no hero or logo for an app; the game then shows what there is.
pub fn fetch(app: &AppHandle, appid: u32) -> Result<()> {
    let have = local(steam_library_cache().as_deref(), appid);
    if complete(&have) {
        return Ok(());
    }
    let mut store = SteamStore::new(app);
    if !store.online() {
        return Err(offline());
    }
    let (assets, _) = store.assets(&HashSet::from([appid]));
    download(&mut store, appid, &have, assets.get(&appid));
    if store.offline {
        return Err(Error::Player("Steam's store can't be reached, so that art can't be fetched now.".into()));
    }
    Ok(())
}

fn offline() -> Error {
    Error::Player("Find art online is off. Settings > System switches it on.".into())
}

/// The error the player reads when a request of Change art failed.
pub(super) fn unreached(store: &mut SteamStore, what: &str, e: &ureq::Error) -> Error {
    store.failed(what, e);
    Error::Player("Steam's store didn't answer. Try again in a moment.".into())
}

/// The apps in a store search answer, with their names, in the store's order.
fn parse_search(body: &serde_json::Value) -> Vec<(u32, String)> {
    body["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| Some((u32::try_from(i["id"].as_u64()?).ok()?, i["name"].as_str()?.to_string())))
        .collect()
}

/// A store item's art, as URLs.
#[derive(Debug, PartialEq)]
struct Assets {
    portrait: Option<String>,
    hero: Option<String>,
}

/// The art in a GetItems answer, by appid. Each item names its files and one URL pattern for them.
fn parse_store_items(body: &serde_json::Value) -> HashMap<u32, Assets> {
    let mut out = HashMap::new();
    for item in body["response"]["store_items"].as_array().into_iter().flatten() {
        let assets = &item["assets"];
        let (Some(appid), Some(format)) = (item["appid"].as_u64(), assets["asset_url_format"].as_str()) else {
            continue;
        };
        let url = |keys: &[&str]| {
            let file = keys.iter().find_map(|k| assets[*k].as_str())?;
            Some(format!("{CDN}{}", format.replace("${FILENAME}", file)))
        };
        out.insert(
            appid as u32,
            Assets {
                portrait: url(&["library_capsule_2x", "library_capsule"]),
                hero: url(&["library_hero_2x", "library_hero"]),
            },
        );
    }
    out
}

/// Steam's public store, for one pass. The first request that can't reach Steam (no network, DNS failing, no
/// connection) ends the pass's network work, so a dead connection costs one timeout rather than one per game; the
/// next scan tries again. Any other failure (an error from Steam, a download that stalls) affects only its own
/// request. The pass also stops going online once the player switches online art off.
pub(super) struct SteamStore {
    app: AppHandle,
    agent: ureq::Agent,
    /// The store's country (listings differ per country), from the player's Windows region.
    country: String,
    offline: bool,
}

/// The settings of the agents that fetch art: timeouts and Lamplit's user agent.
pub(super) fn agent_config() -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    ureq::Agent::config_builder()
        // Reaching an art server takes well under a second on a working network.
        .timeout_resolve(Some(Duration::from_secs(10)))
        .timeout_connect(Some(Duration::from_secs(10)))
        // A large image may take minutes while Steam downloads a game at full speed; one that sends nothing for
        // 20 s has stalled.
        .timeout_per_read(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_mins(5)))
        .user_agent(concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION")))
}

/// A JPEG or PNG at `url`, Ok(None) when the server has no such file.
pub(super) fn image(agent: &ureq::Agent, url: &str) -> Result<Option<Vec<u8>>, ureq::Error> {
    let mut resp = match agent.get(url).call() {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(404 | 403 | 410)) => return Ok(None),
        Err(e) => return Err(e),
    };
    let bytes = resp.body_mut().with_config().limit(25 * 1024 * 1024).read_to_vec()?;
    let image = bytes.starts_with(&[0xFF, 0xD8]) || bytes.starts_with(&[0x89, b'P', b'N', b'G']);
    Ok(image.then_some(bytes))
}

impl SteamStore {
    pub(super) fn new(app: &AppHandle) -> Self {
        let agent = agent_config().build().into();
        SteamStore { app: app.clone(), agent, country: steam::store_country(), offline: false }
    }

    /// Steam has been reachable so far, and the player still lets Lamplit find art online.
    pub(super) fn online(&self) -> bool {
        !self.offline && prefs::get(&self.app).online_art
    }

    pub(super) fn failed(&mut self, what: &str, e: &ureq::Error) {
        log::warn!("art: {what} failed: {e}");
        if unreachable(e) && !self.offline {
            log::warn!("art: Steam can't be reached, so no more art until the next scan");
            self.offline = true;
        }
    }

    /// The game's Steam appid, Ok(None) when Steam has no such game.
    fn search(&self, name: &str) -> Result<Option<u32>, ureq::Error> {
        for q in name_match::queries(name) {
            if let Some(id) = name_match::best_match(name, &self.store_search(&q)?) {
                return Ok(Some(id));
            }
        }
        Ok(None)
    }

    /// The apps Steam's store search lists for `term`, with their names.
    fn store_search(&self, term: &str) -> Result<Vec<(u32, String)>, ureq::Error> {
        let body: serde_json::Value = self
            .agent
            .get("https://store.steampowered.com/api/storesearch/")
            .query("term", term)
            .query("l", "english")
            .query("cc", &self.country)
            .call()?
            .body_mut()
            .read_json()?;
        Ok(parse_search(&body))
    }

    pub(super) fn details(&self, appid: u32) -> Result<serde_json::Value, ureq::Error> {
        self.agent
            .get("https://store.steampowered.com/api/appdetails")
            .query("appids", appid.to_string())
            .query("l", "english")
            .call()?
            .body_mut()
            .read_json()
    }

    /// The art URLs of the `appids` Steam answered for, and those appids, from GetItems calls of ITEMS_PER_CALL each.
    fn assets(&mut self, appids: &HashSet<u32>) -> (HashMap<u32, Assets>, HashSet<u32>) {
        let (mut assets, mut answered) = (HashMap::new(), HashSet::new());
        let appids: Vec<u32> = appids.iter().copied().collect();
        for chunk in appids.chunks(ITEMS_PER_CALL) {
            if !self.online() {
                break;
            }
            match self.items(chunk) {
                Ok(found) => {
                    assets.extend(found);
                    answered.extend(chunk);
                }
                Err(e) => self.failed("store GetItems", &e),
            }
        }
        (assets, answered)
    }

    fn items(&self, appids: &[u32]) -> Result<HashMap<u32, Assets>, ureq::Error> {
        let input = serde_json::json!({
            "ids": appids.iter().map(|a| serde_json::json!({ "appid": a })).collect::<Vec<_>>(),
            "context": { "language": "english", "country_code": self.country },
            "data_request": { "include_assets": true },
        });
        let body: serde_json::Value = self
            .agent
            .get("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/")
            .query("input_json", input.to_string())
            .call()?
            .body_mut()
            .read_json()?;
        Ok(parse_store_items(&body))
    }

    /// A JPEG or PNG, Ok(None) when the store has no such file.
    pub(super) fn image(&self, url: &str) -> Result<Option<Vec<u8>>, ureq::Error> {
        image(&self.agent, url)
    }
}

/// The request never reached the server: no network, no DNS, or no connection. Every other error concerns one
/// request.
pub(super) fn unreachable(e: &ureq::Error) -> bool {
    use std::io::ErrorKind;
    match e {
        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed => true,
        ureq::Error::Timeout(t) => matches!(t, ureq::Timeout::Resolve | ureq::Timeout::Connect),
        // What a connect that fails at once reports.
        ureq::Error::Io(e) => matches!(
            e.kind(),
            ErrorKind::ConnectionRefused
                | ErrorKind::HostUnreachable
                | ErrorKind::NetworkUnreachable
                | ErrorKind::NetworkDown
                | ErrorKind::AddrNotAvailable
        ),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Launch;
    use serde_json::json;

    #[test]
    fn only_a_failed_connection_ends_the_pass() {
        assert!(unreachable(&ureq::Error::HostNotFound));
        assert!(unreachable(&ureq::Error::Timeout(ureq::Timeout::Connect)));
        assert!(unreachable(&ureq::Error::Io(std::io::ErrorKind::NetworkUnreachable.into())));
        // A slow or broken download is that file's problem; the other games still get their art.
        assert!(!unreachable(&ureq::Error::Timeout(ureq::Timeout::PerRead)));
        assert!(!unreachable(&ureq::Error::Timeout(ureq::Timeout::Global)));
        assert!(!unreachable(&ureq::Error::BodyStalled));
        assert!(!unreachable(&ureq::Error::Io(std::io::ErrorKind::ConnectionReset.into())));
        assert!(!unreachable(&ureq::Error::StatusCode(503)));
    }

    #[test]
    fn a_choice_wins_over_the_games_own_art() {
        let mut g = Game::new("epic:x".into(), "X".into(), None, PathBuf::new(), Launch::Uri(String::new()));
        assert_eq!(shown_appid(&g, Some(70)), Some(70));
        g.art_choice = Some(ArtChoice::Steam(1_091_500));
        assert_eq!(shown_appid(&g, Some(70)), Some(1_091_500));
        g.art_choice = Some(ArtChoice::None);
        assert_eq!(shown_appid(&g, Some(70)), None);
        // No art: nothing on disk is looked at, whatever the game's own appid.
        g.art = Art { portrait: Some("old.jpg".into()), hero: None, logo: None };
        from_disk(std::slice::from_mut(&mut g));
        assert_eq!(g.art, Art::default());
        // But a file of the player's own still shows.
        g.own_art.logo = Some("logo.png".into());
        from_disk(std::slice::from_mut(&mut g));
        assert_eq!(g.art, Art { logo: Some("logo.png".into()), ..Art::default() });
    }

    #[test]
    fn an_emulated_game_shows_retroarchs_art_unless_the_player_chose_other() {
        use crate::stores::emulators::tests::{put, scratch};
        use crate::stores::emulators::{ArtKey, Emulated};
        let root = scratch("art-emulated");
        let (cache, libretro) = (root.join("librarycache"), root.join("libretro"));
        let local = root.join(r"RetroArch\thumbnails\Sega - Mega Drive - Genesis");
        let shown = |p: PathBuf| Some(p.to_string_lossy().into_owned());
        let boxart = put(&local.join(r"Named_Boxarts\Racer (USA).png"), "png");
        let snap = put(&local.join(r"Named_Snaps\Racer (USA).png"), "png");
        // An app id no real Steam app has, so Lamplit's own downloads on this PC can't count.
        let appid = 4_000_000_007_u32;
        let steam = Art {
            portrait: shown(put(&cache.join(format!(r"{appid}\library_600x900_2x.jpg")), "jpg")),
            hero: shown(put(&cache.join(format!(r"{appid}\library_hero.jpg")), "jpg")),
            logo: shown(put(&cache.join(format!(r"{appid}\logo.png")), "png")),
        };
        let mut g = Game::new("emu:x".into(), "Racer".into(), None, PathBuf::new(), Launch::Uri(String::new()));
        let key = ArtKey {
            systems: vec!["Sega - Mega Drive - Genesis".into()],
            names: vec!["Racer (USA)".into()],
            local: Some(local),
        };
        g.emulator = Some(Emulated { key: "retroarch".into(), name: "RetroArch".into(), platform: None, art: key });
        // Even with a Steam app id of its own (negative control: a game outside any emulator would show Steam's).
        g.steam_appid = Some(appid);
        let db = Db::default();
        let retroarch = Art { portrait: shown(boxart), hero: shown(snap), logo: None };
        assert_eq!(on_disk(&g, &db, Some(&cache), &libretro), retroarch);
        assert_eq!(on_disk(&Game { emulator: None, ..g.clone() }, &db, Some(&cache), &libretro), steam);
        g.art_choice = Some(ArtChoice::Steam(appid));
        assert_eq!(on_disk(&g, &db, Some(&cache), &libretro), steam, "a chosen Steam app shows its art");
        g.art_choice = Some(ArtChoice::None);
        assert_eq!(on_disk(&g, &db, Some(&cache), &libretro), Art::default(), "no art");
        g.art_choice = None;
        g.own_art.portrait = Some("mine.png".into());
        assert_eq!(on_disk(&g, &db, Some(&cache), &libretro), Art { portrait: Some("mine.png".into()), ..retroarch });
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn details_use_the_chosen_app_or_the_games_own_even_without_cover_art() {
        let mut g = Game::new("steam:70".into(), "Half-Life".into(), None, PathBuf::new(), Launch::Uri(String::new()));
        g.steam_appid = Some(70);
        assert_eq!(details_appid(&g), Some(70));
        g.art_choice = Some(ArtChoice::Steam(1_245_620));
        assert_eq!(details_appid(&g), Some(1_245_620));
        g.art_choice = Some(ArtChoice::None);
        assert_eq!(details_appid(&g), Some(70));
    }

    #[test]
    fn search_answers_list_apps_in_order() {
        let body = json!({ "total": 3, "items": [
            { "type": "app", "name": "Cyberpunk 2077", "id": 1_091_500, "tiny_image": "x" },
            { "type": "app", "name": "No id" },
            { "type": "app", "name": "Cyberpunk 2077: Phantom Liberty", "id": 2_138_330 },
        ] });
        assert_eq!(
            parse_search(&body),
            vec![(1_091_500, "Cyberpunk 2077".into()), (2_138_330, "Cyberpunk 2077: Phantom Liberty".into())]
        );
        assert!(parse_search(&json!({ "total": 0 })).is_empty());
    }

    #[test]
    fn candidates_reach_the_page_as_in_their_fixture() {
        let found = [
            Candidate {
                appid: 1_091_500,
                name: "Cyberpunk 2077".into(),
                portrait: Some(r"C:\Users\player\AppData\Local\lamplit\art\1091500\portrait.jpg".into()),
            },
            Candidate { appid: 2_138_330, name: "Cyberpunk 2077: Phantom Liberty".into(), portrait: None },
        ];
        assert_eq!(serde_json::to_value(found).unwrap(), ipc_fixture!("art-candidates"));
    }

    #[test]
    fn store_items_give_art_urls() {
        let body = json!({ "response": { "store_items": [
            { "appid": 10, "assets": {
                "asset_url_format": "steam/apps/10/abc/${FILENAME}?t=1",
                "library_capsule": "library_600x900.jpg",
                "library_capsule_2x": "library_600x900_2x.jpg",
                "library_hero": "library_hero.jpg",
            } },
            // Only the 1x files.
            { "appid": 20, "assets": { "asset_url_format": "steam/apps/20/${FILENAME}", "library_capsule": "c.jpg" } },
            // No assets at all: Steam knows the app but has no art for it.
            { "appid": 30 },
        ] } });
        let found = parse_store_items(&body);
        assert_eq!(
            found[&10],
            Assets {
                portrait: Some(format!("{CDN}steam/apps/10/abc/library_600x900_2x.jpg?t=1")),
                hero: Some(format!("{CDN}steam/apps/10/abc/library_hero.jpg?t=1")),
            }
        );
        assert_eq!(found[&20], Assets { portrait: Some(format!("{CDN}steam/apps/20/c.jpg")), hero: None });
        assert!(!found.contains_key(&30));
        assert!(parse_store_items(&json!({})).is_empty());
    }

    #[test]
    fn only_missing_files_are_fetched_newest_url_first() {
        let assets = Assets { portrait: Some("https://cdn/p.jpg".into()), hero: None };
        let have = Art { portrait: None, hero: None, logo: Some("logo.png".into()) };
        assert_eq!(
            candidate_urls(7, &have, Some(&assets)),
            vec![
                ("portrait.jpg", vec!["https://cdn/p.jpg".into(), format!("{CDN}steam/apps/7/library_600x900_2x.jpg")]),
                ("hero.jpg", vec![format!("{CDN}steam/apps/7/library_hero.jpg")]),
            ]
        );
        let none = Art::default();
        let urls: Vec<&str> = candidate_urls(7, &none, None).iter().map(|(file, _)| *file).collect();
        assert_eq!(urls, ["portrait.jpg", "hero.jpg", "logo.png"]);
    }
}
