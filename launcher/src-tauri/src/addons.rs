// SPDX-License-Identifier: GPL-3.0-or-later
//! The game's add-ons (Ultimate Edition, Vice City Pack) as the player's own game files show them.
//!
//! An add-on counts as installed only when its own package is there: a folder of the player's
//! game files with its own `MicrosoftGame.config` whose `Game/StoreId` is the add-on's store id.
//! The base game's files never count, whatever content they carry, and nothing is unlocked from
//! them. Only those found go to the engine (`SUSPECT_OWNED`, or `[addons]` of a later one's `suspect.toml`),
//! whose offline store (`xstore.rs`) then answers their licence as owned.
//!
//! This is not a licence check. The game runs without the store, so nothing here or in the engine
//! can ask whether the player bought an add-on: what is seen is that its files are present.
//! Nothing is read but the manifests, nothing is written, nothing is downloaded.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// The game's manifest beside its program, and each package's own.
const MANIFEST: &str = "MicrosoftGame.config";

/// The add-ons this window knows, and their store ids: those the engine names (`unified_config.rs`).
pub const KNOWN: &[(&str, Option<&str>)] = &[("ultimate", Some("9PN4LLBR8RCH")), ("vice_city", Some("9PLVSSH8849X"))];

/// How deep the game folder is looked into, and how many folders at most.
const DEPTH: usize = 2;
const MOST: usize = 4000;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Found {
    pub key: &'static str,
    /// "installed", "not_found" (its package is not in the game files) or "unknown_id" (it cannot
    /// be looked for: its store id is not known).
    pub state: &'static str,
    /// The package's folder, relative to the game folder's parent, when installed.
    pub folder: String,
}

/// The `Game/StoreId` of a manifest (the engine's `runtime.rs` reads the game's the same way).
fn store_id(text: &str) -> Option<String> {
    let mut path: Vec<&str> = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        rest = &rest[open..];
        let end = if rest.starts_with("<!--") { rest.find("-->").map(|e| e + 3) } else { rest.find('>').map(|e| e + 1) }?;
        let tag = &rest[1..end - 1];
        rest = &rest[end..];
        if tag.starts_with(['!', '?']) {
            continue;
        }
        if let Some(name) = tag.strip_prefix('/') {
            if let Some(at) = path.iter().rposition(|n| *n == name.trim()) {
                path.truncate(at);
            }
            continue;
        }
        let closed = tag.ends_with('/');
        path.push(tag.trim_end_matches('/').split_whitespace().next().unwrap_or(""));
        if path == ["Game", "StoreId"] && !closed {
            let body = rest[..rest.find('<').unwrap_or(rest.len())].trim();
            return (!body.is_empty()).then(|| body.to_ascii_uppercase());
        }
        if closed {
            path.pop();
        }
    }
    None
}

fn read_id(dir: &Path) -> Option<String> {
    let file = dir.join(MANIFEST);
    // A manifest is a few kilobytes; anything far larger is not one.
    std::fs::metadata(&file).ok().filter(|m| m.is_file() && m.len() <= 1 << 20)?;
    store_id(&std::fs::read_to_string(file).ok()?)
}

/// The folders whose manifest is looked at: inside the game folder (two levels) and the folders
/// beside it, where a package copied from a console sits. Links are not followed.
fn folders(game: &Path) -> Vec<PathBuf> {
    let subdirs = |dir: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect()
    };
    let mut out = Vec::new();
    let mut level = vec![game.to_path_buf()];
    for _ in 0..DEPTH {
        level = level.iter().flat_map(|d| subdirs(d)).take(MOST).collect();
        out.extend(level.iter().cloned());
    }
    if let Some(parent) = game.parent().filter(|p| p.parent().is_some()) {
        out.extend(subdirs(parent).into_iter().filter(|d| d != game));
    }
    out.truncate(MOST);
    out
}

/// What the player's game folder shows of each known add-on.
pub fn look(game_dir: &Path) -> Vec<Found> {
    let mut packages: Vec<(String, PathBuf)> = Vec::new();
    if crate::home::game_folder_ok(game_dir) {
        let base = read_id(game_dir);
        for dir in folders(game_dir) {
            // The base game's own manifest, wherever a copy of it is, is not an add-on.
            if let Some(id) = read_id(&dir).filter(|id| Some(id) != base.as_ref()) {
                packages.push((id, dir));
            }
        }
    }
    let shown = |dir: &Path| dir.strip_prefix(game_dir.parent().unwrap_or(game_dir)).unwrap_or(dir).display().to_string();
    KNOWN
        .iter()
        .map(|&(key, id)| match id {
            None => Found { key, state: "unknown_id", folder: String::new() },
            Some(id) => match packages.iter().find(|(p, _)| p.eq_ignore_ascii_case(id)) {
                Some((_, dir)) => Found { key, state: "installed", folder: shown(dir) },
                None => Found { key, state: "not_found", folder: String::new() },
            },
        })
        .collect()
}

/// The store ids of the add-ons found, for `SUSPECT_OWNED` (`None`: none). It goes to the engines up to
/// 2.0.0-beta, which were only ever given the Ultimate Edition Upgrade's.
pub fn owned(found: &[Found]) -> Option<String> {
    let ids: Vec<&str> = found.iter().filter(|f| f.state == "installed" && f.key == "ultimate").filter_map(|f| KNOWN.iter().find(|k| k.0 == f.key)?.1).collect();
    (!ids.is_empty()).then(|| ids.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;

    const BASE: &str = "<?xml version=\"1.0\"?>\n<Game configVersion=\"1\">\n  <!-- <StoreId>9PN4LLBR8RCH</StoreId> -->\n  <TitleId>1234ABCD</TitleId>\n  <StoreId>9NBASEGAME01</StoreId>\n</Game>\n";

    fn package(id: &str) -> String {
        format!("<Game configVersion=\"1\"><Identity Name=\"Example.Addon\" Publisher=\"CN=Example\"/><StoreId> {} </StoreId></Game>", id.to_ascii_lowercase())
    }
    fn put(dir: &Path, text: &str) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(MANIFEST), text).unwrap();
    }
    fn game(s: &Scratch) -> PathBuf {
        let dir = s.0.root.join("Games").join("Game");
        put(&dir, BASE);
        std::fs::write(dir.join(crate::home::GAME_EXE), b"").unwrap();
        dir
    }
    fn states(found: &[Found]) -> Vec<(&str, &str)> {
        found.iter().map(|f| (f.key, f.state)).collect()
    }

    #[test]
    fn should_read_only_the_games_own_store_id() {
        assert_eq!(store_id(BASE).as_deref(), Some("9NBASEGAME01"), "not the one in the comment");
        assert_eq!(store_id(&package("9pn4llbr8rch")).as_deref(), Some("9PN4LLBR8RCH"));
        assert_eq!(store_id("<Other><StoreId>X</StoreId></Other>"), None, "another root");
        assert_eq!(store_id("<Game><Inner><StoreId>X</StoreId></Inner></Game>"), None, "deeper");
        assert_eq!(store_id("<Game><StoreId/></Game>"), None);
        assert_eq!(store_id("not xml"), None);
    }

    #[test]
    fn should_find_nothing_in_the_base_games_files_alone() {
        let s = Scratch::new("addons-base");
        let dir = game(&s);
        // A copy of the base manifest elsewhere in the game files is still the base game.
        put(&dir.join("Content").join("copy"), BASE);
        let found = look(&dir);
        assert_eq!(states(&found), [("ultimate", "not_found"), ("vice_city", "not_found")]);
        assert_eq!(owned(&found), None);
    }

    #[test]
    fn should_find_an_add_on_by_its_own_package_inside_or_beside_the_game() {
        let s = Scratch::new("addons-found");
        let dir = game(&s);
        put(&dir.join("DLC").join("Ultimate"), &package("9PN4LLBR8RCH"));
        let found = look(&dir);
        assert_eq!(states(&found), [("ultimate", "installed"), ("vice_city", "not_found")]);
        assert_eq!(found[0].folder, Path::new("Game").join("DLC").join("Ultimate").display().to_string());
        assert_eq!(owned(&found).as_deref(), Some("9PN4LLBR8RCH"));

        let s = Scratch::new("addons-beside");
        let dir = game(&s);
        put(&s.0.root.join("Games").join("Upgrade"), &package("9PN4LLBR8RCH"));
        put(&s.0.root.join("Games").join("Other"), &package("9NOTOURS0000"));
        assert_eq!(states(&look(&dir))[0], ("ultimate", "installed"));
    }

    #[test]
    fn should_not_look_past_its_depth_nor_without_the_game() {
        let s = Scratch::new("addons-deep");
        let dir = game(&s);
        put(&dir.join("a").join("b").join("c"), &package("9PN4LLBR8RCH"));
        assert_eq!(states(&look(&dir))[0], ("ultimate", "not_found"), "three levels down");
        std::fs::remove_file(dir.join(crate::home::GAME_EXE)).unwrap();
        put(&dir.join("DLC"), &package("9PN4LLBR8RCH"));
        assert_eq!(states(&look(&dir))[0], ("ultimate", "not_found"), "not a game folder");
        assert_eq!(states(&look(Path::new(""))), [("ultimate", "not_found"), ("vice_city", "not_found")]);
    }

    /// The ids are the ones the engine gives its offline store for each add-on.
    #[test]
    fn should_use_the_store_ids_the_engine_names() {
        let hle = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine/crates/suspect-hle/src");
        let read = |name: &str| std::fs::read_to_string(hle.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(read("modules/xstore.rs").contains("std::env::var(\"SUSPECT_OWNED\")"));
        let settings = read("settings/unified_config.rs");
        for (option, key) in [("ultimate_edition", "ultimate"), ("vice_city_pack", "vice_city")] {
            let id = KNOWN.iter().find(|k| k.0 == key).unwrap().1.unwrap();
            let at = settings.find(&format!("doc.get_bool(\"addons\", \"{option}\")")).unwrap_or_else(|| panic!("{option}"));
            assert!(settings[at..at + 160].contains(&format!("add_owned(\"{id}\")")), "{option}: {id}");
        }
    }
}
