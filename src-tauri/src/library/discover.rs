// Finds every installed game: each store's first, then the games the player added by hand, then the games the
// emulators keep, then games outside any store. Games are keyed by install folder (an emulated game's by its file), so
// a game found twice appears once (store entries win).

use super::{Game, Launch};
use crate::error::Result;
use crate::files::folder_key;
use crate::stores::emulators::{self, Summary};
use crate::stores::{self, Installed, Store};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Every game, with the `manual` ones the player added by hand, and every emulator found with its count. `emulators`:
/// the player's emulator choices.
pub fn discover_all(
    manual: Vec<Game>,
    previous: &[Game],
    emulators: &emulators::Settings,
) -> (Vec<Game>, Vec<Summary>) {
    let installed = &Installed::read();
    log::info!(
        "discovery: {} installed programs, {} exes in Windows' game list",
        installed.programs.len(),
        installed.game_exes.len()
    );

    // The stores and the emulators don't depend on each other, so they are read side by side.
    let (found, (emulated, summaries)): (Vec<Vec<Game>>, _) = std::thread::scope(|s| {
        let emulated = s.spawn(|| {
            let started = Instant::now();
            let found = emulators::games(installed, emulators, previous);
            log::info!("discovery emulators ({} ms): {} games", started.elapsed().as_millis(), found.0.len());
            found
        });
        let handles = stores::ALL.map(|store| {
            s.spawn(move || {
                let started = Instant::now();
                let games = keep_on_error(store, store.games(installed), previous);
                log::info!("discovery {} ({} ms): {}", store.key(), started.elapsed().as_millis(), names(&games));
                games
            })
        });
        let found = handles.into_iter().filter_map(|h| h.join().ok()).collect();
        (found, emulated.join().unwrap_or_default())
    });
    let mut games = Vec::new();
    // A game added by hand that a store has installed since is the store's; one in a folder Lamplit also finds
    // outside any store keeps the name and exe the player gave it.
    for g in found.into_iter().flatten().chain(manual).chain(emulated) {
        add(&mut games, g);
    }
    let roots: Vec<PathBuf> = installed.drives.iter().map(|d| d.join("Games")).collect();
    // An emulated game's folder is its file: as a claimed folder it would keep the scan out of the folder around it
    // (Downloads, say), and a PC game there would leave the row.
    let claimed: Vec<Game> = games.iter().filter(|g| g.emulator.is_none()).cloned().collect();
    let mut loose = stores::loose::games(&claimed, &installed.game_exes, &roots, &installed.programs);
    let exes: Vec<PathBuf> =
        summaries.iter().map(|s| PathBuf::from(&s.exe)).chain(emulators.added.iter().map(|a| a.exe.clone())).collect();
    without_emulators(&mut loose, &exes);
    log::info!("discovery outside stores: {}", names(&loose));
    for g in loose {
        add(&mut games, g);
    }
    stores::set_requirements(&mut games);
    (games, summaries)
}

/// Takes the emulators (`exes`) out of the games found outside any store: an emulator is a source of games, not one,
/// and its tile would open only its menu. Only the emulator's own folder goes, as the scan names a game's folder: a
/// game in a folder that also holds an emulator further down (Downloads, say) stays.
fn without_emulators(loose: &mut Vec<Game>, exes: &[PathBuf]) {
    let dirs: Vec<String> = exes.iter().map(|exe| folder_key(&stores::loose::game_folder(exe))).collect();
    let exes: Vec<String> = exes.iter().map(|exe| folder_key(exe)).collect();
    // Also one unpacked a folder deeper (D:\Games\RetroArch\RetroArch-Win64): the scan names it after the folder above,
    // but starts the emulator's exe.
    let starts_one = |g: &Game| matches!(&g.launch, Launch::Exe(exe) if exes.contains(&folder_key(exe)));
    loose.retain(|g| !dirs.contains(&folder_key(&g.dir)) && !starts_one(g));
}

/// `dir` holds the folder or file `inner`.
fn holds(dir: &Path, inner: &Path) -> bool {
    folder_key(inner).starts_with(&format!("{}\\", folder_key(dir)))
}

fn keep_on_error(store: Store, found: Result<Vec<Game>>, previous: &[Game]) -> Vec<Game> {
    match found {
        Ok(games) => games,
        Err(e) => {
            let games: Vec<Game> = previous.iter().filter(|g| g.store == Some(store)).cloned().collect();
            log::warn!("discovery {}: {e}; keeping {} games from the previous scan", store.key(), games.len());
            games
        }
    }
}

fn names(games: &[Game]) -> String {
    let list: Vec<String> = games.iter().map(|g| format!("{} [{}]", g.name, g.dir.display())).collect();
    if list.is_empty() { "none".into() } else { list.join(", ") }
}

/// Brings the games added by hand among `games`, which a scan found, in line with `manual`, those the player has now. A
/// scan reads them before the stores, and the player may add or remove one meanwhile: a game added then would leave
/// the row until the next scan, and one removed would come back. `removed`: the exes of games the player added by
/// hand and removed again. Found outside any store (Windows' game list may have such an exe once it has run), they
/// stay off the row.
pub fn reconcile_manual(games: &mut Vec<Game>, manual: Vec<Game>, removed: &[PathBuf]) {
    games.retain(|g| !g.manual || manual.iter().any(|m| m.id == g.id));
    games.retain(|g| g.manual || g.store.is_some() || !removed.iter().any(|exe| holds(&g.dir, exe)));
    for mut g in manual {
        let key = folder_key(&g.dir);
        if !games.iter().any(|o| o.id == g.id || folder_key(&o.dir) == key) {
            stores::set_requirements(std::slice::from_mut(&mut g));
            games.push(g);
        }
    }
}

fn add(games: &mut Vec<Game>, g: Game) {
    let key = folder_key(&g.dir);
    if let Some(other) = games.iter().find(|o| folder_key(&o.dir) == key) {
        log::info!("discovery: {} ({}) skipped, its folder belongs to {}", g.name, g.id, other.name);
        return;
    }
    games.push(g);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_store_read_keeps_only_that_stores_previous_games() {
        let dir = std::env::temp_dir().join(format!("lamplit-test-discovery-read-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("games.json");
        let game = |store: Store, name: &str| {
            Game::new(
                format!("{}:{name}", store.key()),
                name.into(),
                Some(store),
                dir.join(name),
                Launch::Uri(format!("{}://{name}", store.key())),
            )
        };
        let previous = vec![game(Store::Epic, "Old"), game(Store::Steam, "Other")];
        let read = || -> Result<Vec<Game>> {
            let names: Vec<String> = serde_json::from_slice(&std::fs::read(&file)?)?;
            Ok(names.iter().map(|name| game(Store::Epic, name)).collect())
        };
        std::fs::write(&file, "[").unwrap();
        let kept = keep_on_error(Store::Epic, read(), &previous);
        assert_eq!(kept.len(), 1);
        assert!(kept[0] == previous[0]);
        assert!(keep_on_error(Store::Epic, read(), &[]).is_empty(), "the first scan has nothing to keep");
        std::fs::write(&file, "[]").unwrap();
        assert!(keep_on_error(Store::Epic, read(), &previous).is_empty(), "a good empty read removes old games");
        std::fs::write(&file, r#"["New"]"#).unwrap();
        let fresh = keep_on_error(Store::Epic, read(), &previous);
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].id, "epic:New");
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        assert_eq!(keep_on_error(Store::Epic, read(), &previous).len(), 1, "an I/O error also keeps the games");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_folder_found_twice_keeps_its_first_store() {
        // A game sold on Steam that runs through the EA app is found by both; Steam reads first.
        let game = |id: &str, store, dir: &str| {
            Game::new(id.into(), "Racer".into(), Some(store), PathBuf::from(dir), Launch::Uri(String::new()))
        };
        let mut games = Vec::new();
        add(&mut games, game("steam:1", Store::Steam, r"D:\SteamLibrary\steamapps\common\Racer"));
        add(&mut games, game("ea:racer", Store::Ea, r"d:\steamlibrary\steamapps\common\racer\"));
        add(&mut games, game("ea:other", Store::Ea, r"D:\EA Games\Other"));
        let ids: Vec<&str> = games.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, ["steam:1", "ea:other"]);
    }

    #[test]
    fn a_scan_keeps_up_with_games_added_or_removed_meanwhile() {
        let manual = |id: &str, dir: &str| {
            let exe = PathBuf::from(dir).join("game.exe");
            let mut g = Game::new(id.into(), id.into(), None, PathBuf::from(dir), Launch::Exe(exe));
            g.manual = true;
            g
        };
        let store_game = Game::new(
            "steam:1".into(),
            "Racer".into(),
            Some(Store::Steam),
            r"D:\Steam\Racer".into(),
            Launch::Uri(String::new()),
        );
        // The scan read Old before the player removed it, and missed New, which they added meanwhile.
        let mut games = vec![store_game, manual("manual:old", r"D:\Old")];
        let now = vec![manual("manual:new", r"D:\New"), manual("manual:racer", r"D:\Steam\Racer")];
        reconcile_manual(&mut games, now, &[]);
        // A game added by hand in a folder a store has since installed into stays the store's.
        let ids: Vec<&str> = games.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, ["steam:1", "manual:new"]);
    }

    #[test]
    fn an_emulators_folder_isnt_a_game_but_a_folder_around_it_can_be() {
        let found =
            |dir: &str| Game::new(format!("pc:{dir}"), dir.into(), None, dir.into(), Launch::Uri(String::new()));
        // Unpacked a folder deeper: the scan names it after the folder above, and starts the emulator's exe.
        let deeper = Game::new(
            "pc:pcsx2".into(),
            "PCSX2".into(),
            None,
            r"D:\Games\PCSX2".into(),
            Launch::Exe(r"D:\Games\PCSX2\pcsx2-v2.2.0-windows-x64-Qt\pcsx2-qt.exe".into()),
        );
        let mut loose =
            vec![found(r"D:\Games\RetroArch"), found(r"C:\Users\p\Downloads"), found(r"D:\Games\Racer"), deeper];
        let exes = [
            PathBuf::from(r"D:\Games\RetroArch\bin\retroarch.exe"),
            PathBuf::from(r"C:\Users\p\Downloads\ppsspp_win\PPSSPPWindows64.exe"),
            PathBuf::from(r"D:\Games\PCSX2\pcsx2-v2.2.0-windows-x64-Qt\pcsx2-qt.exe"),
        ];
        without_emulators(&mut loose, &exes);
        let ids: Vec<&str> = loose.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(ids, [r"C:\Users\p\Downloads", r"D:\Games\Racer"], "the game in Downloads would leave the row");
    }

    #[test]
    fn a_game_removed_by_hand_stays_off_once_windows_knows_its_exe() {
        // The player added Racer by hand, played it, so Windows' game list now has its exe, and removed it again.
        let exe = PathBuf::from(r"D:\Old Games\Racer\bin\Racer.exe");
        let mut games = stores::loose::games(&[], std::slice::from_ref(&exe), &[], &[]);
        let ids: Vec<&str> = games.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, [r"pc:d:\old games\racer"], "found outside any store");
        let store_game = |dir: &str| {
            Game::new("steam:1".into(), "Racer".into(), Some(Store::Steam), dir.into(), Launch::Uri(String::new()))
        };
        games.push(store_game(r"D:\Steam\Racer"));
        reconcile_manual(&mut games, Vec::new(), &[exe]);
        let ids: Vec<&str> = games.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, ["steam:1"]);
    }
}
