// SPDX-License-Identifier: GPL-3.0-or-later
//! The player's own mods: one folder, `mods`, that every engine version loads (`SCUBA_MODS_DIR`).
//!
//! Until 2.1.10 the launcher put a mod menu in the engine's folder. A start takes its loader out ([`settle`]), so that
//! an engine version from then runs without it too.

use crate::home::Home;
use serde::Serialize;
use std::path::Path;

/// The loader of that menu, which Windows loads for the engine from the engine's own folder, and its SHA-256s. Another
/// file of that name is the player's and stays.
const LOADER: &str = "xinput1_4.dll";
const LOADERS: &[&str] = &[
    "ccc77abc8a6218f569892cdd03187a24827c39c20e79e6403f654e48fbc9dfdd",
    "5d413b7a489c162140555534951ed3c1959bf840bb6c35de3ae3737add4ab6fc",
];

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct State {
    /// The player's own mods in the folder: those of the switches (`modlist.rs`) are not among them.
    pub own: Vec<String>,
}

fn library(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|e| e.eq_ignore_ascii_case("asi") || e.eq_ignore_ascii_case("dll"))
}

/// What the engine loads from the folder: its `.asi` and `.dll` files, without our own color fix.
fn there(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut names: Vec<String> = entries.flatten().filter(|e| e.path().is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.retain(|n| library(n) && !n.eq_ignore_ascii_case(crate::scuba::FIX_DLL));
    names.sort();
    names
}

pub fn state(home: &Home) -> State {
    let ours = crate::modlist::laid_mods(home);
    let mut own = there(&home.mods());
    own.retain(|n| !ours.contains(&n.to_lowercase()));
    State { own }
}

/// What a session is noted with: how many mods it had, `None` without any.
pub fn noted(home: &Home) -> Option<String> {
    let n = there(&home.mods()).len();
    (n > 0).then(|| n.to_string())
}

/// Before a start: the earlier menu's loader out of the engine's folder. The rest of it does nothing without the
/// loader. One that cannot be taken out stops no start.
pub fn settle(engine: &Path) {
    let loader = engine.join(LOADER);
    if loader.is_file() && crate::update::sha256_file(&loader).is_ok_and(|sha| LOADERS.contains(&sha.as_str())) {
        let _ = std::fs::remove_file(loader);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;

    #[test]
    fn the_players_mods_are_what_the_folder_has_without_the_color_fix() {
        let s = Scratch::new("mods");
        assert_eq!((state(&s.0), noted(&s.0)), (State::default(), None), "no folder yet");
        std::fs::create_dir_all(s.0.mods().join("data")).unwrap();
        for name in ["trainer.dll", "Extra.ASI", "readme.txt", crate::scuba::FIX_DLL] {
            std::fs::write(s.0.mods().join(name), "x").unwrap();
        }
        assert_eq!(state(&s.0).own, ["Extra.ASI", "trainer.dll"]);
        assert_eq!(noted(&s.0).as_deref(), Some("2"));
    }

    #[test]
    fn only_the_earlier_menus_loader_is_taken_out() {
        let s = Scratch::new("mods-loader");
        let engine = s.0.root.join("v");
        settle(&engine);
        std::fs::create_dir_all(&engine).unwrap();
        std::fs::write(engine.join(LOADER), "the player's own").unwrap();
        settle(&engine);
        assert!(engine.join(LOADER).is_file());
        assert!(LOADERS.iter().all(|sha| sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))));
    }
}
