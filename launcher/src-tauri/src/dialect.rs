// SPDX-License-Identifier: GPL-3.0-or-later
//! How each installed engine is started. Versions stay side by side, and three ways of starting have
//! been shipped: the switches under their former names (before 1.1), the same switches as `SUSPECT_*`
//! with `settings.ini` (1.1 to 2.0.0-beta), and one settings file handed over with `--config`
//! (`suspect.toml`, every engine after 2.0.0-beta).

use crate::engine::{names_switches_suspect, version_key, Installed};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The settings file of each kind, as an install is noted with it ([`Installed::settings`]).
pub const TOML: &str = "suspect.toml";
pub const INI: &str = "settings.ini";
/// The last engine started with variables and `settings.ini`.
const LAST_INI: &str = "2.0.0-beta";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dialect {
    /// Before 1.1: the switches under their former names.
    Former,
    #[default]
    Switches,
    /// The settings travel in `suspect.toml`; a variable is an exception, not a setting.
    Toml,
}

impl Dialect {
    pub fn settings(self) -> &'static str {
        if self == Dialect::Toml { TOML } else { INI }
    }
}

pub fn of(i: &Installed) -> Dialect {
    match i.settings.as_str() {
        TOML => Dialect::Toml,
        INI => with_switches(&i.version),
        _ => by_version(&i.version),
    }
}

/// Whether a release of `version` is of the engines with `suspect.toml`.
pub fn later(version: &str) -> bool {
    by_version(version) == Dialect::Toml
}

fn with_switches(version: &str) -> Dialect {
    if names_switches_suspect(version) { Dialect::Switches } else { Dialect::Former }
}

/// For a version an earlier launcher installed, which noted nothing of its settings file.
fn by_version(version: &str) -> Dialect {
    // `2.0.0-beta-local-283ec7ed`: a folder without a note is named by its tag.
    let version = version.split("-local-").next().unwrap_or(version);
    if !version.starts_with(|c: char| c.is_ascii_digit()) {
        return with_switches(version);
    }
    let key = version_key(version);
    // No engine with switches was ever numbered below 1.0; a build of the repository may be.
    if key.0 == 0 || key > version_key(LAST_INI) { Dialect::Toml } else { with_switches(version) }
}

/// The settings file the program itself names, whatever its version says.
pub fn read_from(exe: &Path) -> &'static str {
    if names(exe, TOML.as_bytes()).unwrap_or(false) { TOML } else { INI }
}

fn names(file: &Path, word: &[u8]) -> std::io::Result<bool> {
    use std::io::Read;
    let mut from = std::fs::File::open(file)?;
    let mut buf = vec![0u8; 1 << 20];
    let mut kept = 0;
    loop {
        let n = from.read(&mut buf[kept..])?;
        if n == 0 {
            return Ok(false);
        }
        let end = kept + n;
        if buf[..end].windows(word.len()).any(|w| w[0] == word[0] && w == word) {
            return Ok(true);
        }
        // The end of this part may be the start of the word.
        kept = end.min(word.len() - 1);
        buf.copy_within(end - kept..end, 0);
    }
}

/// Ends of switches that every engine before 1.1 reads, whatever word is in front of them.
const FORMER: [&[u8]; 8] = [b"_CACHE_DIR", b"_DATA_DIR", b"_GAME_DIR", b"_DLSS_PATH", b"_STREAMLINE_DIR", b"_NV_VRAM_GUARD", b"_ASYNC_COMPUTE", b"_NO_MODS"];

/// The word an engine before 1.1 has in front of its switches (`<word>_GAME_DIR`), as its own program says it; ""
/// when that cannot be told. Each program is read once.
pub fn former_word(exe: &Path) -> String {
    static READ: Mutex<BTreeMap<PathBuf, String>> = Mutex::new(BTreeMap::new());
    let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
    read.entry(exe.to_path_buf()).or_insert_with(|| std::fs::read(exe).map(|b| word_in(&b)).unwrap_or_default()).clone()
}

/// What stands before the most of [`FORMER`], the longest of those. The names of a program follow each other without
/// a gap, so the end of another one may be in front of the word: every end of the capitals there is counted.
fn word_in(program: &[u8]) -> String {
    let mut before: BTreeMap<&[u8], BTreeSet<&[u8]>> = BTreeMap::new();
    for at in (0..program.len()).filter(|&i| program[i] == b'_') {
        let Some(end) = FORMER.iter().find(|end| program[at..].starts_with(end)) else { continue };
        let capitals = program[..at].iter().rev().take(32).take_while(|c| c.is_ascii_uppercase()).count();
        for letters in 3..=capitals {
            before.entry(&program[at - letters..at]).or_default().insert(end);
        }
    }
    let most = before.into_iter().filter(|(_, ends)| ends.len() >= 3).max_by_key(|(word, ends)| (ends.len(), word.len()));
    most.map(|(word, _)| String::from_utf8_lossy(word).into_owned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(version: &str) -> Dialect {
        of(&Installed { version: version.into(), ..Installed::default() })
    }

    #[test]
    fn engines_up_to_2_0_0_beta_keep_their_way_of_starting() {
        for v in ["1.0.0-alpha.1", "1.0.1", "1.0.1-local-283ec7ed", ""] {
            assert_eq!(version(v), Dialect::Former, "{v}");
        }
        for v in ["1.1.0-beta", "1.2.0", "1.2.1-beta.2.1", "2.0.0-beta", "2.0.0-beta-local-283ec7ed"] {
            assert_eq!(version(v), Dialect::Switches, "{v}");
        }
        for v in ["2.0.0-beta.2", "2.0.0-rc.1", "2.0.0", "2.1.0-local-283ec7ed", "0.1.0"] {
            assert_eq!(version(v), Dialect::Toml, "{v}");
        }
    }

    #[test]
    fn what_the_program_says_wins_over_its_version() {
        let noted = |settings: &str, v: &str| of(&Installed { version: v.into(), settings: settings.into(), ..Installed::default() });
        assert_eq!(noted(TOML, "2.0.0-beta"), Dialect::Toml);
        assert_eq!(noted(INI, "3.0.0"), Dialect::Switches);
        assert_eq!(noted(INI, "1.0.1"), Dialect::Former);
        assert_eq!((Dialect::Toml.settings(), Dialect::Former.settings()), (TOML, INI));
    }

    #[test]
    fn the_word_is_found_across_two_reads() {
        let s = crate::home::scratch::Scratch::new("dialect");
        let exe = s.0.root.join("a.exe");
        for at in [0, 100, (1 << 20) - 5, (1 << 20) + 3] {
            let mut bytes = vec![b's'; (1 << 20) + 200];
            bytes[at..at + TOML.len()].copy_from_slice(TOML.as_bytes());
            std::fs::write(&exe, &bytes).unwrap();
            assert_eq!(read_from(&exe), TOML, "at {at}");
        }
        std::fs::write(&exe, "suspect.ini settings.ini").unwrap();
        assert_eq!(read_from(&exe), INI);
        assert_eq!(read_from(&s.0.root.join("missing.exe")), INI);
    }

    /// As the names stand in a program: some alone, some after another, and a few of other things that end the same.
    #[test]
    fn the_word_of_the_former_switches_is_read_from_the_program() {
        let text = "x\0OLDER_CACHE_DIRtrueOLDER_DATA_DIROLDER_GAME_DIR\0VICTORY_GAME_DIR no OLDER_NO_MODSOLDER_DLSS_PATHOLDER_STREAMLINE_DIR";
        assert_eq!(word_in(text.as_bytes()), "OLDER");
        for none in ["", "x", "_GAME_DIR", "OLDER_GAME_DIR OLDER_DATA_DIR", "older_game_dir older_data_dir older_cache_dir", "AB_GAME_DIR AB_DATA_DIR AB_CACHE_DIR"] {
            assert_eq!(word_in(none.as_bytes()), "", "{none}");
        }
        let s = crate::home::scratch::Scratch::new("former");
        let exe = s.0.root.join("a.exe");
        assert_eq!(former_word(&exe), "", "no program there");
        let exe = s.0.root.join("b.exe");
        std::fs::write(&exe, text).unwrap();
        assert_eq!(former_word(&exe), "OLDER");
        std::fs::write(&exe, "x").unwrap();
        assert_eq!(former_word(&exe), "OLDER", "read once");
    }

    /// Reads a real engine from before 1.1 (VICTORY_SUSPECT_TEST_FORMER) and says its word (run with --ignored).
    #[test]
    #[ignore]
    fn reads_the_word_of_a_real_engine() {
        let word = former_word(Path::new(&std::env::var("VICTORY_SUSPECT_TEST_FORMER").unwrap()));
        println!("{word:?}");
        assert!(word.len() >= 3);
    }
}