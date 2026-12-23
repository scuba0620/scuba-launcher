// SPDX-License-Identifier: GPL-3.0-or-later
//! Copies of the engine's settings file: the player's own, and one before each change a tool makes. A
//! restore keeps a copy of what was there first, so it can be undone the same way. The idea is that of
//! `store.rs` of the launcher that came with the engine (GPL-3.0-or-later).
//!
//! In `launcher\settings-snapshots`, each a `<id>.toml` (the file, byte for byte) with its `<id>.json`.

use crate::home::{self, Home};
use crate::settings;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use suspect_settings_core::toml::{UnifiedDoc, UnifiedValue};

/// Why a copy was made: the player asked ("own"), or before this change.
pub const KINDS: [&str; 3] = ["own", "restore", "settings"];
/// Of the copies made before a change, the newest that stay. The player's own all stay.
const KEPT: usize = 50;
const NOTE_LENGTH: usize = 80;
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub id: String,
    /// Seconds since 1970.
    pub made: u64,
    /// One of [`KINDS`].
    pub kind: String,
    /// The player's words.
    #[serde(default)]
    pub note: String,
    pub sha256: String,
    /// What a restore would change, against the settings as they are now.
    #[serde(skip_deserializing)]
    pub differs: Vec<Difference>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Difference {
    /// `graphics.upscaler`.
    pub key: String,
    /// Empty where the file says nothing: the engine's own value.
    pub now: String,
    pub then: String,
}

fn dir(home: &Home) -> PathBuf {
    home.launcher().join("settings-snapshots")
}

fn id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_digit() || b == b'-')
}

fn sha(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// Newest first, without what each differs in.
fn all(home: &Home) -> Vec<Snapshot> {
    let mut found: Vec<Snapshot> = std::fs::read_dir(dir(home))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter_map(|p| serde_json::from_slice::<Snapshot>(&std::fs::read(&p).ok()?).ok().filter(|s| p.file_stem().is_some_and(|n| n == s.id.as_str())))
        .filter(|s| id_ok(&s.id) && dir(home).join(format!("{}.toml", s.id)).is_file())
        .collect();
    let order = |id: &str| id.split('-').map(|n| n.parse().unwrap_or(0)).collect::<Vec<u64>>();
    found.sort_by_key(|s| std::cmp::Reverse(order(&s.id)));
    found
}

fn copied(home: &Home, s: &Snapshot) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(dir(home).join(format!("{}.toml", s.id))).map_err(|_| "no_snapshot")?;
    if sha(&bytes) != s.sha256 { Err("snapshot_changed".into()) } else { Ok(bytes) }
}

fn shown(v: &UnifiedValue) -> String {
    match v {
        UnifiedValue::Array(items) => items.iter().map(shown).collect::<Vec<_>>().join(", "),
        UnifiedValue::DateTime(text) => text.clone(),
        other => other.scalar_text().unwrap_or_else(|| "{...}".into()),
    }
}

fn differences(now: &UnifiedDoc, then: &UnifiedDoc) -> Vec<Difference> {
    let mut out = Vec::new();
    // What comes before the first section, and every section with options.
    for section in std::iter::once("").chain(settings::sections()) {
        let keys: std::collections::BTreeSet<&str> = now.section(section).chain(then.section(section)).map(|(k, _)| k).collect();
        for key in keys {
            let of = |doc: &UnifiedDoc| doc.get(section, key).map(shown).unwrap_or_default();
            let (now, then) = (of(now), of(then));
            if now != then {
                out.push(Difference { key: if section.is_empty() { key.into() } else { format!("{section}.{key}") }, now, then });
            }
        }
    }
    out
}

/// Newest first, each with what a restore would change.
pub fn list(home: &Home) -> Vec<Snapshot> {
    let now = settings::load(&settings::path(home)).ok();
    let mut found = all(home);
    for s in &mut found {
        let then = copied(home, s).ok().map(|b| settings::parse(&String::from_utf8_lossy(&b)));
        if let (Some(now), Some(then)) = (&now, then) {
            s.differs = differences(now, &then);
        }
    }
    found
}

/// Copies the settings file as it is. One made before a change is not made again when the newest copy
/// holds the same.
pub fn make(home: &Home, kind: &str, note: &str) -> Result<Snapshot, String> {
    if !KINDS.contains(&kind) {
        return Err("unknown".into());
    }
    let bytes = std::fs::read(settings::path(home)).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { "no_settings".to_string() } else { e.to_string() })?;
    let (before, sha256, made) = (all(home), sha(&bytes), home::now());
    if let Some(same) = before.first().filter(|s| kind != "own" && s.sha256 == sha256) {
        return Ok(same.clone());
    }
    let mut n = 0;
    let id = loop {
        let id = format!("{made}-{n}");
        if !dir(home).join(format!("{id}.toml")).exists() {
            break id;
        }
        n += 1;
    };
    let note = note.chars().filter(|c| !c.is_control()).take(NOTE_LENGTH).collect::<String>().trim().to_string();
    let snapshot = Snapshot { id, made, kind: kind.into(), note, sha256, differs: Vec::new() };
    home::write_atomic(&dir(home).join(format!("{}.toml", snapshot.id)), &bytes)?;
    home::write_atomic(&dir(home).join(format!("{}.json", snapshot.id)), serde_json::to_string_pretty(&snapshot).map_err(|e| e.to_string())?.as_bytes())?;
    for old in before.iter().filter(|s| s.kind != "own").skip(KEPT - 1) {
        let _ = remove(home, &old.id);
    }
    Ok(snapshot)
}

/// Puts a copy back, with one of the present file first. The game must be closed: the caller checks.
pub fn restore(home: &Home, id: &str) -> Result<(), String> {
    let wanted = all(home).into_iter().find(|s| s.id == id).ok_or("no_snapshot")?;
    let bytes = copied(home, &wanted)?;
    if settings::path(home).is_file() {
        make(home, "restore", "")?;
    }
    settings::put_back(home, &bytes)
}

pub fn remove(home: &Home, id: &str) -> Result<(), String> {
    if !id_ok(id) {
        return Err("no_snapshot".into());
    }
    // The list goes by the .json: with it gone the copy is no longer there for anyone.
    std::fs::remove_file(dir(home).join(format!("{id}.json"))).map_err(|_| "no_snapshot")?;
    let _ = std::fs::remove_file(dir(home).join(format!("{id}.toml")));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;

    fn put(home: &Home, text: &str) {
        std::fs::create_dir_all(home.data()).unwrap();
        std::fs::write(settings::path(home), text).unwrap();
    }
    fn now(home: &Home) -> String {
        std::fs::read_to_string(settings::path(home)).unwrap()
    }

    #[test]
    fn should_copy_and_put_back_the_file_byte_for_byte() {
        let s = Scratch::new("snapshots");
        assert_eq!(make(&s.0, "own", "x").unwrap_err(), "no_settings");
        let first = "# my notes\n[graphics]\nupscaler = \"dlss\"\n\n[suspect]\nmonitor = \"compact\"\n";
        put(&s.0, first);
        let kept = make(&s.0, "own", " before the trip\n ").unwrap();
        assert_eq!(kept.note, "before the trip");
        let second = "[graphics]\nupscaler = \"fsr\"\n\n[display]\nhdr = true\n";
        put(&s.0, second);
        let listed = list(&s.0);
        let d = |key: &str, now: &str, then: &str| Difference { key: key.into(), now: now.into(), then: then.into() };
        assert_eq!(listed[0].differs, [d("display.hdr", "true", ""), d("graphics.upscaler", "fsr", "dlss"), d("suspect.monitor", "", "compact")]);
        restore(&s.0, &kept.id).unwrap();
        assert_eq!(now(&s.0), first, "the player's comments too");
        // What was there before the restore is the newest copy: the same way back.
        let back = list(&s.0);
        assert_eq!((back.len(), back[0].kind.as_str()), (2, "restore"));
        restore(&s.0, &back[0].id).unwrap();
        assert_eq!(now(&s.0), second);
    }

    /// What F10 keeps of the title's own menu counts, and a restore is this window's own change.
    #[test]
    fn should_say_what_f10_changed_and_restore_as_any_change_here() {
        let s = Scratch::new("snapshots-f10");
        let home = &s.0;
        put(home, "[graphics]\nupscaler = \"dlss\"\n");
        let kept = make(home, "own", "").unwrap();
        put(home, "[graphics]\nupscaler = \"dlss\"\n[graphics.game]\nhud_scale = \"1.2\"\n");
        assert_eq!(list(home)[0].differs, [Difference { key: "graphics.game.hud_scale".into(), now: "1.2".into(), then: String::new() }]);
        settings::change(home, &[settings::Change { id: "graphics.vignette".into(), value: Some("off".into()) }]).unwrap();
        restore(home, &kept.id).unwrap();
        assert_eq!(settings::undo(home).unwrap_err(), "settings_no_undo", "the change of before is not of this file");
        let guard = settings::using(&settings::path(home));
        assert_eq!(restore(home, &kept.id).unwrap_err(), "settings_running");
        drop(guard);
    }

    #[test]
    fn should_not_restore_a_copy_that_was_changed_nor_another_file() {
        let s = Scratch::new("snapshots-changed");
        put(&s.0, "[graphics]\nhdr = true\n");
        let kept = make(&s.0, "own", "").unwrap();
        std::fs::write(dir(&s.0).join(format!("{}.toml", kept.id)), "[graphics]\nhdr = false\n").unwrap();
        assert_eq!(restore(&s.0, &kept.id).unwrap_err(), "snapshot_changed");
        for id in ["", "../../config", "1-0\\..", "99-0"] {
            assert_eq!(restore(&s.0, id).unwrap_err(), "no_snapshot");
            assert_eq!(remove(&s.0, id).unwrap_err(), "no_snapshot");
        }
        assert_eq!(now(&s.0), "[graphics]\nhdr = true\n");
        remove(&s.0, &kept.id).unwrap();
        assert!(list(&s.0).is_empty());
    }

    #[test]
    fn should_keep_the_players_own_and_the_newest_of_the_rest() {
        let s = Scratch::new("snapshots-many");
        put(&s.0, "[graphics]\nn = 0\n");
        let own = make(&s.0, "own", "").unwrap();
        for n in 1..=KEPT + 5 {
            put(&s.0, &format!("[graphics]\nn = {n}\n"));
            make(&s.0, "settings", "").unwrap();
            make(&s.0, "settings", "").unwrap();
        }
        let left = all(&s.0);
        assert_eq!(left.len(), KEPT + 1, "the same file is copied once, and the oldest go");
        assert_eq!(left.last().unwrap().id, own.id);
        assert_eq!(copied(&s.0, &left[0]).unwrap(), format!("[graphics]\nn = {}\n", KEPT + 5).as_bytes());
        assert_eq!(make(&s.0, "other", "").unwrap_err(), "unknown");
    }
}
