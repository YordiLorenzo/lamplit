// PCSX2: its lane fills this in from the emulator's own docs or code (docs/emulators.md). Until then it has no exe
// names, so it is never found.

use super::Profile;

pub static PROFILE: Profile = Profile {
    key: "pcsx2",
    name: "PCSX2",
    exes: &[],
    listed_as: &[],
    folders: &[],
    games: |_| Ok(Vec::new()),
    args: |_, _| String::new(),
    platform: |_| None,
};
