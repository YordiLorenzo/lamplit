// When Lamplit hands the screen over to a game it has started, judged from the windows that opened since Play and the
// game's own. The game is up once a window of the game's processes covers the screen and draws (answers Windows) for
// a moment: a small splash, a store app's window (also one that opens maximised) or the desktop in between don't
// count. Any other window that stays may need the player (a launcher with a Play button, a sign-in, a licence
// question), so the starting screen points at it, and the player decides. Once the game has run a while with only
// windows of its own that don't cover the screen, the front one gets the screen: a launcher, or a game that runs in a
// window. A game added by hand or an emulated game doesn't wait for that: see `Handover::windowed`.

use crate::win::window::Rect;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How long a window of the game's must cover the screen and answer before it gets the screen: long enough to tell a
/// window that is up from one that blinks while the game sets its screen mode.
const UP_FOR: Duration = Duration::from_millis(500);
/// A window that stays this long, other than the game's over the screen, may need the player.
const NEEDS_YOU_AFTER: Duration = Duration::from_secs(5);
/// The game has run this long with only windows of its own that don't cover the screen: the front one gets it.
const SETTLE: Duration = Duration::from_secs(12);
/// A window covering this much of the screen covers it: a full-screen or borderless game's does, a splash doesn't.
const COVERS: f64 = 0.9;

/// A window, as one look at it found it.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub id: isize,
    /// One of the processes the watcher counts as the game's runs it.
    pub game: bool,
    /// Its process runs from the game's folders: the game's, or a helper of the game's such as Xbox's licence
    /// question.
    pub own: bool,
    pub covers: bool,
    /// It answered Windows, so its thread reads its messages and draws. Asked only of a window that may get the screen
    /// once it is up (see `Handover::windowed`).
    pub answers: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    Wait,
    /// Point the player at this window: it may need them. `own`: it is the game's or a helper's of the game's.
    Hint {
        id: isize,
        own: bool,
    },
    /// The screen goes to this window.
    HandOver(isize),
    /// The window pointed at has gone, and no other may need the player: the starting screen stops pointing at one.
    Gone,
}

/// What the looks at the windows have found so far.
#[derive(Default)]
pub struct Handover {
    first_seen: HashMap<isize, Instant>,
    covering_since: HashMap<isize, Instant>,
    /// The window the starting screen offers to show.
    offered: Option<isize>,
    running_since: Option<Instant>,
    /// Any window of the game's gets the screen once it is up, also one that doesn't cover the screen. For a game added
    /// by hand or an emulated game: what Lamplit started is the game, so its window is the game in a window (an
    /// emulator, an old game) or its own launcher, and the player wants it now. Kept behind the starting screen until
    /// SETTLE, an emulator added by hand sat hidden for 12 s on 2026-11-28, and the starting screen took the keyboard
    /// back from it, also after an Alt+Tab. A store's game, and a PC game found outside any store, covers the screen,
    /// and a small window of its own is mostly a splash.
    windowed: bool,
}

impl Handover {
    /// The handover of a launch; `windowed`: of a game added by hand or an emulated game (see `Handover::windowed`).
    pub fn new(windowed: bool) -> Self {
        Handover { windowed, ..Self::default() }
    }

    /// One look at the windows, front first. `game_runs`: the game's processes run.
    pub fn poll(&mut self, windows: &[Seen], game_runs: bool, now: Instant) -> Next {
        // The game's window over the screen, and the game's window that gets the screen once it draws: that one, or
        // any for a game in a window.
        let windowed = self.windowed;
        let over = |w: &Seen| w.game && w.covers;
        let up = |w: &Seen| w.game && (w.covers || windowed) && w.answers;
        self.first_seen.retain(|id, _| windows.iter().any(|w| w.id == *id));
        self.covering_since.retain(|id, _| windows.iter().any(|w| w.id == *id && up(w)));
        self.running_since = if game_runs { Some(self.running_since.unwrap_or(now)) } else { None };
        for w in windows {
            self.first_seen.entry(w.id).or_insert(now);
            if up(w) && now - *self.covering_since.entry(w.id).or_insert(now) >= UP_FOR {
                return Next::HandOver(w.id);
            }
        }
        // Only windows that don't cover the screen: one that does gets it once it draws, however long that takes, and
        // a splash next to it doesn't. A game in a window whose window never answered in time gets it here too.
        if self.running_since.is_some_and(|t| now - t >= SETTLE)
            && !windows.iter().any(over)
            && let Some(w) = windows.iter().find(|w| w.game && !w.covers)
        {
            return Next::HandOver(w.id);
        }
        // The newest window that may need the player, front first: one that opens over another (a sign-in over its
        // store app) is offered in its place, and once it goes, the one under it again.
        let needs_you = |w: &&Seen| !over(w) && now - self.first_seen[&w.id] >= NEEDS_YOU_AFTER;
        let newest = windows.iter().filter(needs_you).min_by_key(|w| Reverse(self.first_seen[&w.id]));
        if newest.map(|w| w.id) == self.offered {
            return Next::Wait;
        }
        self.offered = newest.map(|w| w.id);
        newest.map_or(Next::Gone, |w| Next::Hint { id: w.id, own: w.own })
    }

    /// Whether the starting screen keeps the keyboard, among `windows`: while it offers a window that may need the
    /// player, Enter and Escape are for its Show it and Cancel, not for that window, which the player can't see. Not
    /// while a window of the game's is over the screen: it may be setting its screen mode, which needs the foreground.
    pub fn keeps_keys(&self, windows: &[Seen]) -> bool {
        self.offered.is_some() && !windows.iter().any(|w| w.game && w.covers)
    }
}

/// Whether a window at `window` covers the screen `screen`.
pub fn covers(window: Rect, screen: Rect) -> bool {
    let area = |r: Rect| f64::from((r.right - r.left).max(0)) * f64::from((r.bottom - r.top).max(0));
    let inside = Rect {
        left: window.left.max(screen.left),
        top: window.top.max(screen.top),
        right: window.right.min(screen.right),
        bottom: window.bottom.min(screen.bottom),
    };
    area(screen) > 0.0 && area(inside) >= area(screen) * COVERS
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPLASH: isize = 1;
    const GAME: isize = 2;
    const STEAM: isize = 3;

    fn seen(id: isize, game: bool, covers: bool) -> Seen {
        Seen { id, game, own: game, covers, answers: true }
    }

    /// Looks every 250 ms from `from` to `to` seconds with the windows `windows` gives for each moment, as the watcher
    /// does until it hands the screen over, and returns what it found, with when.
    fn run(
        h: &mut Handover,
        t0: Instant,
        (from, to): (f64, f64),
        mut windows: impl FnMut(f64) -> (Vec<Seen>, bool),
    ) -> Vec<(f64, Next)> {
        let mut found = Vec::new();
        let mut t = from;
        while t <= to {
            let (w, runs) = windows(t);
            let next = h.poll(&w, runs, t0 + Duration::from_secs_f64(t));
            let over = matches!(next, Next::HandOver(_));
            if next != Next::Wait {
                found.push((t, next));
            }
            if over {
                break;
            }
            t += 0.25;
        }
        found
    }

    #[test]
    fn a_splash_then_a_gap_then_the_game_over_the_whole_screen() {
        // As Call of Duty started on 2026-10-27: a splash, a moment with no window, then the game over the screen.
        let (t0, mut h) = (Instant::now(), Handover::default());
        let found = run(&mut h, t0, (0.0, 8.0), |t| {
            let windows = if t < 2.5 {
                vec![seen(SPLASH, true, false)]
            } else if t < 3.5 {
                vec![]
            } else {
                vec![seen(GAME, true, true)]
            };
            (windows, true)
        });
        assert_eq!(found, [(4.0, Next::HandOver(GAME))]);
    }

    #[test]
    fn a_window_that_covers_the_screen_but_doesnt_draw_yet_waits() {
        let (t0, mut h) = (Instant::now(), Handover::default());
        let found = run(&mut h, t0, (0.0, 3.0), |t| (vec![Seen { answers: t >= 2.0, ..seen(GAME, true, true) }], true));
        assert_eq!(found, [(2.5, Next::HandOver(GAME))]);
    }

    #[test]
    fn a_window_that_waits_for_the_player_is_pointed_at_then_gets_the_screen() {
        // A launcher with a Play button, or a licence question, of the game's own.
        let (t0, mut h) = (Instant::now(), Handover::default());
        let found = run(&mut h, t0, (0.0, 14.0), |t| (vec![seen(SPLASH, true, false)], t >= 1.0));
        assert_eq!(found, [(5.0, Next::Hint { id: SPLASH, own: true }), (13.0, Next::HandOver(SPLASH))]);
    }

    #[test]
    fn a_game_outside_any_store_in_a_window_gets_the_screen_once_it_is_up() {
        // An emulator added by hand, as PPSSPP on 2026-11-28: its window opened half a second after Play, a third of
        // the screen, and stayed behind the starting screen until 12 s.
        let (t0, mut h) = (Instant::now(), Handover::new(true));
        let found = run(&mut h, t0, (0.0, 14.0), |t| {
            (if t < 0.5 { Vec::new() } else { vec![Seen { answers: t >= 1.0, ..seen(GAME, true, false) }] }, true)
        });
        assert_eq!(found, [(1.5, Next::HandOver(GAME))], "the player would see the starting screen, not the game");
    }

    #[test]
    fn a_game_in_a_window_that_never_answers_in_time_still_gets_the_screen_after_a_while() {
        // Its thread busy loading: it doesn't answer Windows within 100 ms. The player is pointed at it, and it gets
        // the screen when the game has run 12 s, as before a game added by hand got its window at once.
        let (t0, mut h) = (Instant::now(), Handover::new(true));
        let found = run(&mut h, t0, (0.0, 14.0), |_| (vec![Seen { answers: false, ..seen(GAME, true, false) }], true));
        assert_eq!(found, [(5.0, Next::Hint { id: GAME, own: true }), (12.0, Next::HandOver(GAME))]);
    }

    #[test]
    fn another_programs_window_is_only_pointed_at() {
        // A store app's window that stays: Lamplit points at it, but it gets the screen only when the player asks.
        let (t0, mut h) = (Instant::now(), Handover::default());
        let found = run(&mut h, t0, (0.0, 30.0), |_| (vec![seen(STEAM, false, false)], false));
        assert_eq!(found, [(5.0, Next::Hint { id: STEAM, own: false })]);
    }

    #[test]
    fn the_starting_screen_keeps_the_keyboard_while_it_offers_a_window() {
        let (t0, mut h) = (Instant::now(), Handover::default());
        let launcher = vec![seen(STEAM, false, false)];
        assert!(!h.keeps_keys(&launcher), "nothing offered yet");
        let found = run(&mut h, t0, (0.0, 5.0), |_| (launcher.clone(), false));
        assert_eq!(found, [(5.0, Next::Hint { id: STEAM, own: false })]);
        assert!(h.keeps_keys(&launcher), "Enter and Escape would reach the window it offers, unseen");
        // A window of the game's over the screen may be setting its screen mode: it keeps the foreground.
        let loading = [launcher[0], Seen { answers: false, ..seen(GAME, true, true) }];
        assert!(!h.keeps_keys(&loading));
    }

    #[test]
    fn the_window_offered_goes_and_no_other_may_need_the_player() {
        // The store app's window the player was pointed at closes.
        let (t0, mut h) = (Instant::now(), Handover::default());
        let found = run(&mut h, t0, (0.0, 30.0), |t| {
            (if t < 12.0 { vec![seen(STEAM, false, false)] } else { Vec::new() }, false)
        });
        assert_eq!(found, [(5.0, Next::Hint { id: STEAM, own: false }), (12.0, Next::Gone)]);
    }

    #[test]
    fn the_window_offered_goes_and_the_one_before_it_is_offered_again() {
        // A store app's window, then its sign-in in front of it, which the player closes: the store app's window may
        // still need them.
        const SIGN_IN: isize = 4;
        let (t0, mut h) = (Instant::now(), Handover::default());
        let found = run(&mut h, t0, (0.0, 30.0), |t| {
            let mut windows = vec![seen(STEAM, false, false)];
            if (3.0..10.0).contains(&t) {
                windows.insert(0, seen(SIGN_IN, false, false));
            }
            (windows, false)
        });
        let offered = |id| Next::Hint { id, own: false };
        assert_eq!(found, [(5.0, offered(STEAM)), (8.0, offered(SIGN_IN)), (10.0, offered(STEAM))]);
    }

    #[test]
    fn a_game_over_the_screen_that_doesnt_draw_yet_waits_past_the_settling_time() {
        // A game that takes over 12 s to set itself up, its window over the screen and not answering meanwhile.
        let (t0, mut h) = (Instant::now(), Handover::default());
        let found =
            run(&mut h, t0, (0.0, 16.0), |t| (vec![Seen { answers: t >= 15.0, ..seen(GAME, true, true) }], true));
        assert_eq!(found, [(15.5, Next::HandOver(GAME))]);
    }

    #[test]
    fn a_splash_next_to_a_game_over_the_screen_that_doesnt_draw_yet_doesnt_get_the_screen() {
        // The splash stays in front while the game's window behind it, over the screen, sets itself up for 15 s.
        let (t0, mut h) = (Instant::now(), Handover::default());
        let found = run(&mut h, t0, (0.0, 16.0), |t| {
            (vec![seen(SPLASH, true, false), Seen { answers: t >= 15.0, ..seen(GAME, true, true) }], true)
        });
        assert_eq!(found, [(5.0, Next::Hint { id: SPLASH, own: true }), (15.5, Next::HandOver(GAME))]);
    }

    #[test]
    fn a_store_app_opening_over_the_screen_is_pointed_at_not_handed_the_screen() {
        // The store app opens maximised while the game shows a small splash; then the game covers the screen.
        let (t0, mut h) = (Instant::now(), Handover::default());
        let found = run(&mut h, t0, (0.0, 10.0), |t| {
            let mut windows = vec![seen(STEAM, false, true)];
            if t < 2.5 {
                windows.push(seen(SPLASH, true, false));
            } else if t >= 6.0 {
                windows.insert(0, seen(GAME, true, true));
            }
            (windows, true)
        });
        assert_eq!(found, [(5.0, Next::Hint { id: STEAM, own: false }), (6.5, Next::HandOver(GAME))]);
    }

    #[test]
    fn a_window_that_blinks_over_the_screen_starts_again() {
        // The game sets its screen mode: its window covers the screen, then for a moment doesn't, then does again.
        let (t0, mut h) = (Instant::now(), Handover::default());
        let found = run(&mut h, t0, (0.0, 2.0), |t| (vec![seen(GAME, true, !(0.25..0.5).contains(&t))], true));
        assert_eq!(found, [(1.0, Next::HandOver(GAME))]);
    }

    #[test]
    fn covering_the_screen() {
        let screen = Rect { left: 0, top: 0, right: 3840, bottom: 2160 };
        assert!(covers(screen, screen));
        // A borderless window a little larger than the screen, as some games make.
        assert!(covers(Rect { left: -8, top: -8, right: 3848, bottom: 2168 }, screen));
        // A splash in the middle, and a window on another monitor.
        assert!(!covers(Rect { left: 1600, top: 900, right: 2240, bottom: 1260 }, screen));
        assert!(!covers(Rect { left: 3840, top: 0, right: 7680, bottom: 2160 }, screen));
        assert!(!covers(screen, Rect::default()));
    }
}
