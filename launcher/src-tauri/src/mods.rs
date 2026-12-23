// SPDX-License-Identifier: GPL-3.0-or-later
//! The mods of a normal start: the menu in the game ("SUSPECT Menu", which is VISE's, for story mode) and the
//! player's own, one folder of ours, `mods`, that every engine version loads (`SUSPECT_MODS_DIR`).
//!
//! VISE is inside this program (`shared/vise.rs`) and goes into the folder of the engine that plays. While the
//! switch is on (it is, unless the player turns it off) a start puts it there when it is missing or parked; with
//! the switch off it is parked, by the rules of `community.rs`. Neither ever stops a start: what could not be done
//! is noted for the Mods page and tried again at the next one.
//!
//! Earlier launchers put another menu in `mods`, which would load beside VISE's. It is taken out once ([`retire`]):
//! moved below the home's `backups`, never deleted.

use crate::home::{self, Config, Home};
use crate::{community, shared_vise};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// VISE's menu as it is called here; a session is noted with it.
pub const MENU: &str = "SUSPECT Menu";
/// What an earlier launcher left in the data folder of its menu: after a first line of its own, the SHA-256 of each
/// library it put in `mods`.
const NOTE: &str = "victory-suspect.txt";
/// The plugin host it brought, which also loads the player's own `.asi` files of the folder.
const HOST: &str = "ViceHook.dll";
/// The end of the name under which a library of the player's own waited while one of those had its name.
const WAITS: &str = ".yours";

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct State {
    /// The player's own mods in the folder.
    pub own: Vec<String>,
    /// Why the last start of the engine chosen could not do with the menu what the switch says ("": it could).
    pub problem: String,
}

fn is(name: &str, ext: &str) -> bool {
    Path::new(name).extension().is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

fn library(name: &str) -> bool {
    is(name, "asi") || is(name, "dll")
}

fn files(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut names: Vec<String> = entries.flatten().filter(|e| e.path().is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// What the engine loads from the folder: its `.asi` and `.dll` files, without our own color fix.
fn there(dir: &Path) -> Vec<String> {
    files(dir).into_iter().filter(|n| library(n) && !n.eq_ignore_ascii_case(crate::scuba::FIX_DLL)).collect()
}

pub fn state(home: &Home, cfg: &Config) -> State {
    let dir = home.mods();
    let (earlier, _) = put_in(&dir, &noted_folders(&dir));
    let note = std::fs::read_to_string(problem_file(home)).unwrap_or_default();
    let now = crate::engine::chosen(home, cfg).map(|i| asked(&i.tag, cfg));
    let problem = note.split_once('\n').filter(|(of, _)| Some(*of) == now.as_deref()).map(|(_, why)| why.trim().to_string());
    State { own: there(&dir).into_iter().filter(|n| !earlier.contains(n)).collect(), problem: problem.unwrap_or_default() }
}

/// What a session is noted with ("SUSPECT Menu + 2": the menu in the engine's folder and two mods of the player's),
/// `None` when nothing would load.
pub fn noted(home: &Home, engine: &Path) -> Option<String> {
    match (community::vise_on(engine), there(&home.mods()).len()) {
        (true, 0) => Some(MENU.into()),
        (true, n) => Some(format!("{MENU} + {n}")),
        (false, 0) => None,
        (false, n) => Some(n.to_string()),
    }
}

/// Before a start: an earlier menu out of `mods`, and VISE's as the switch says. While the earlier one cannot be moved
/// VISE stays as it is, so that no start puts two menus side by side.
pub fn settle(home: &Home, cfg: &Config) {
    let Some(version) = crate::engine::chosen(home, cfg) else { return };
    let note = problem_file(home);
    match retire(home).and_then(|()| menu(&home.versions().join(&version.tag), cfg.mod_menu)) {
        Ok(()) => drop(std::fs::remove_file(note)),
        Err(why) => drop(home::write_atomic(&note, format!("{}\n{why}", asked(&version.tag, cfg)).as_bytes())),
    }
}

/// In a file, because a start without the window (`--play`) has nobody else to tell.
fn problem_file(home: &Home) -> PathBuf {
    home.launcher().join("menu-problem.txt")
}

/// What a problem is of: with another engine or the switch the other way it is none any more.
fn asked(tag: &str, cfg: &Config) -> String {
    format!("{tag} {}", if cfg.mod_menu { "on" } else { "off" })
}

/// VISE in an engine's folder: in place, or parked while nothing else there needs it.
fn menu(engine: &Path, on: bool) -> Result<(), String> {
    if !on {
        return if community::vise_on(engine) { community::sleep_vise(engine) } else { Ok(()) };
    }
    if shared_vise::ready(engine) {
        return Ok(());
    }
    shared_vise::install(engine).map_err(|e| format!("vise_shared:{e}"))
}

// ---- the menu of an earlier launcher ----

/// The data folders of an earlier menu: directly in `mods`, not links, with the note of the launcher that put it there.
fn noted_folders(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries.flatten().map(|e| e.path()).filter(|p| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()) && p.join(NOTE).is_file()).collect()
}

/// The libraries of `mods` that those notes name, going by what is in them: one the player changed or put there is
/// none of them. With them, whether everything could be read: what one that could not is stays unknown.
fn put_in(dir: &Path, folders: &[PathBuf]) -> (Vec<String>, Result<(), String>) {
    let (mut names, mut hashes, mut read) = (Vec::new(), Vec::new(), Ok(()));
    if folders.is_empty() {
        return (names, read);
    }
    for folder in folders {
        match std::fs::read(folder.join(NOTE)) {
            Ok(note) => hashes.extend(String::from_utf8_lossy(&note).lines().skip(1).map(|l| l.trim().to_ascii_lowercase())),
            Err(e) => read = Err(e.to_string()),
        }
    }
    for name in there(dir) {
        match crate::update::sha256_file(&dir.join(&name)) {
            Ok(sha) if hashes.contains(&sha) => names.push(name),
            Ok(_) => {}
            Err(e) => read = Err(e),
        }
    }
    (names, read)
}

/// The names of the player's own libraries that wait.
fn waiting(dir: &Path) -> Vec<String> {
    files(dir).iter().filter_map(|n| n.strip_suffix(WAITS)).filter(|n| library(n)).map(str::to_string).collect()
}

/// Moves an earlier menu out of `mods`, all of it to one new folder of the backups, and gives the player's own
/// libraries that waited their names back. The host stays while the player has other plugins for it and no host of
/// their own waits. The data folder goes last: as long as it is there, the next start does the rest.
fn retire(home: &Home) -> Result<(), String> {
    let dir = home.mods();
    let folders = noted_folders(&dir);
    if folders.is_empty() {
        return Ok(());
    }
    let ((mut names, read), waits) = (put_in(&dir, &folders), waiting(&dir));
    let others = there(&dir).iter().filter(|n| !names.contains(n)).chain(&waits).any(|n| is(n, "asi"));
    if others && !waits.iter().any(|n| n.eq_ignore_ascii_case(HOST)) {
        names.retain(|n| !n.eq_ignore_ascii_case(HOST));
    }
    // What needs the host goes before it.
    names.sort_by_key(|n| is(n, "dll"));
    let to = backup(home);
    let away = |from: &Path| std::fs::rename(from, to.join(from.file_name().unwrap_or_default())).map_err(|e| e.to_string());
    let done = std::fs::create_dir_all(&to)
        .map_err(|e| e.to_string())
        .and_then(|()| {
            let moved = names.iter().try_for_each(|n| away(&dir.join(n)));
            // Whatever else went wrong, the player's own do not wait for it.
            give_back(&dir, &waits).map_err(|e| e.to_string()).and(moved)
        })
        .and(read)
        .and_then(|()| folders.iter().try_for_each(|f| away(f)));
    // An empty one only: Windows refuses the others.
    let _ = std::fs::remove_dir(&to);
    done.map_err(|e| format!("mods:{e}"))
}

/// A folder of the backups that is not there yet.
fn backup(home: &Home) -> PathBuf {
    let first = home.root.join("backups").join(format!("old-menu-{}", home::now()));
    let more = (2..).map(|n| first.with_file_name(format!("{}-{n}", first.file_name().unwrap_or_default().to_string_lossy())));
    std::iter::once(first.clone()).chain(more).find(|p| !p.exists()).unwrap_or(first)
}

fn give_back(dir: &Path, waits: &[String]) -> std::io::Result<()> {
    let back = |name: &String| {
        let to = dir.join(name);
        if to.exists() { Ok(()) } else { std::fs::rename(dir.join(format!("{name}{WAITS}")), to) }
    };
    // Each is tried; the first that failed is told.
    waits.iter().map(back).fold(Ok(()), |all, one| all.and(one))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;
    use sha2::Digest;
    use std::collections::BTreeMap;

    fn sha(text: &str) -> String {
        hex::encode(sha2::Sha256::digest(text))
    }
    fn write(dir: &Path, name: &str, text: &str) {
        let file = dir.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    /// Every file below `dir` with its bytes.
    fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        let mut all = BTreeMap::new();
        let mut todo = vec![dir.to_path_buf()];
        while let Some(d) = todo.pop() {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                if e.path().is_dir() {
                    todo.push(e.path());
                } else {
                    all.insert(e.path().strip_prefix(dir).unwrap().display().to_string().replace('\\', "/"), std::fs::read(e.path()).unwrap());
                }
            }
        }
        all
    }
    fn names(dir: &Path) -> Vec<String> {
        tree(dir).into_keys().collect()
    }
    /// `mods` as an earlier launcher left it with its menu on.
    fn earlier(home: &Home) -> PathBuf {
        let dir = home.mods();
        write(&dir, "OldMenu.asi", "its menu");
        write(&dir, "ViceHook.dll", "its host");
        write(&dir, "OldMenu/settings.ini", "the player's settings");
        write(&dir, "OldMenu/victory-suspect.txt", &[sha("the zip"), sha("its menu"), sha("its host")].join("\n"));
        dir
    }
    fn backups(home: &Home) -> Vec<PathBuf> {
        std::fs::read_dir(home.root.join("backups")).into_iter().flatten().flatten().map(|e| e.path()).collect()
    }
    /// The settings of a player with one engine, and its folder.
    fn playing(home: &Home) -> (Config, PathBuf) {
        let root = home.versions().join("v2.0.0");
        write(&root, home::ENGINE_EXE, "x");
        (Config { selected: "v2.0.0".into(), mod_menu: true, ..Config::default() }, root)
    }

    #[test]
    fn an_earlier_menu_is_taken_out_once_and_kept() {
        let s = Scratch::new("menu-retired");
        assert_eq!((retire(&s.0), s.0.mods().exists()), (Ok(()), false), "nothing is made without one");
        let dir = earlier(&s.0);
        assert!(state(&s.0, &Config::default()).own.is_empty(), "it is not shown as the player's");
        retire(&s.0).unwrap();
        assert!(names(&dir).is_empty() && !dir.join("OldMenu").exists());
        let kept = backups(&s.0);
        assert_eq!(kept.len(), 1);
        assert!(kept[0].file_name().unwrap().to_string_lossy().starts_with("old-menu-"));
        assert_eq!(names(&kept[0]), ["OldMenu.asi", "OldMenu/settings.ini", "OldMenu/victory-suspect.txt", "ViceHook.dll"]);
        assert_eq!(std::fs::read_to_string(kept[0].join("OldMenu/settings.ini")).unwrap(), "the player's settings");
        // The next start has nothing more to do, whatever the player puts there meanwhile.
        write(&dir, "OldMenu.asi", "its menu");
        let before = tree(&s.0.root);
        retire(&s.0).unwrap();
        assert_eq!(tree(&s.0.root), before);
        // Another one in the same second gets a folder of its own.
        earlier(&s.0);
        std::fs::create_dir_all(backup(&s.0)).unwrap();
        retire(&s.0).unwrap();
        assert!(names(&dir).is_empty() && backups(&s.0).iter().filter(|b| names(b).len() == 4).count() == 2);
    }

    /// Its libraries went when it was turned off; its settings stayed.
    #[test]
    fn a_menu_that_was_off_leaves_its_folder() {
        let s = Scratch::new("menu-retired-off");
        let dir = earlier(&s.0);
        std::fs::remove_file(dir.join("OldMenu.asi")).unwrap();
        std::fs::remove_file(dir.join("ViceHook.dll")).unwrap();
        retire(&s.0).unwrap();
        assert!(names(&dir).is_empty());
        assert_eq!(names(&backups(&s.0)[0]), ["OldMenu/settings.ini", "OldMenu/victory-suspect.txt"]);
    }

    #[test]
    fn the_players_own_files_stay_as_they_are() {
        let s = Scratch::new("menu-own");
        let dir = earlier(&s.0);
        // Changed since it was put there; a library of the same words under another name is not: it is that library.
        write(&dir, "OldMenu.asi", "changed by the player");
        for (name, text) in [("trainer.asi", "x"), ("helper.dll", "x"), ("readme.txt", "its menu"), ("victory-suspect.txt", "not in a folder"), ("Trainer/data.ini", "x"), ("Trainer/deep/victory-suspect.txt", "-")] {
            write(&dir, name, text);
        }
        let mut wanted = tree(&dir);
        wanted.retain(|n, _| !n.starts_with("OldMenu/"));
        retire(&s.0).unwrap();
        assert_eq!(tree(&dir), wanted, "all but the folder of the earlier menu");
        assert_eq!(state(&s.0, &Config::default()).own, ["OldMenu.asi", "ViceHook.dll", "helper.dll", "trainer.asi"]);
    }

    #[test]
    fn a_library_that_waited_gets_its_name_back() {
        let s = Scratch::new("menu-yours");
        let dir = earlier(&s.0);
        for (name, text) in [("OldMenu.asi.yours", "own menu"), ("ViceHook.dll.yours", "own host"), ("trainer.asi", "x"), ("trainer.asi.yours", "an older one"), ("notes.txt.yours", "x")] {
            write(&dir, name, text);
        }
        retire(&s.0).unwrap();
        assert_eq!(names(&dir), ["OldMenu.asi", "ViceHook.dll", "notes.txt.yours", "trainer.asi", "trainer.asi.yours"]);
        let text = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
        assert_eq!((text("OldMenu.asi"), text("ViceHook.dll"), text("trainer.asi")), ("own menu".into(), "own host".into(), "x".into()));
        assert_eq!(names(&backups(&s.0)[0]).len(), 4, "the earlier ones are kept apart");
    }

    #[test]
    fn the_host_stays_for_the_players_other_plugins() {
        for (own, stays) in [("trainer.asi", true), ("OldMenu.asi.yours", true), ("helper.dll", false)] {
            let s = Scratch::new("menu-host");
            let dir = earlier(&s.0);
            write(&dir, own, "x");
            retire(&s.0).unwrap();
            assert_eq!(dir.join("ViceHook.dll").is_file(), stays, "{own}");
            assert!(dir.join(own.trim_end_matches(".yours")).is_file() && !dir.join("OldMenu").exists(), "{own}");
        }
    }

    #[test]
    fn a_menu_that_cannot_be_moved_stops_no_start() {
        use std::os::windows::fs::OpenOptionsExt;
        let s = Scratch::new("menu-stuck");
        let (cfg, root) = playing(&s.0);
        let dir = earlier(&s.0);
        write(&dir, "OldMenu.asi.yours", "own menu");
        // No folder can be made where a file is: nothing is touched, VISE neither.
        write(&s.0.root, "backups", "a file");
        let before = tree(&dir);
        settle(&s.0, &cfg);
        assert_eq!((tree(&dir), names(&root)), (before, vec![home::ENGINE_EXE.to_string()]));
        assert!(state(&s.0, &cfg).problem.starts_with("mods:"), "{:?}", state(&s.0, &cfg));
        std::fs::remove_file(s.0.root.join("backups")).unwrap();
        // Another program holds one of the two libraries: the note stays, and the next start does the rest.
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(dir.join("ViceHook.dll")).unwrap();
        settle(&s.0, &cfg);
        assert!(dir.join("OldMenu/victory-suspect.txt").is_file() && !shared_vise::ready(&root));
        assert_eq!(state(&s.0, &cfg).own, ["OldMenu.asi", "ViceHook.dll"], "what cannot be read is not known to be the earlier launcher's");
        assert_eq!(std::fs::read_to_string(dir.join("OldMenu.asi")).unwrap(), "own menu", "it does not wait for the rest");
        drop(held);
        settle(&s.0, &cfg);
        assert_eq!(names(&dir), ["OldMenu.asi", "ViceHook.dll"], "the player's own, and the host it needs");
        assert!(shared_vise::ready(&root) && state(&s.0, &cfg).problem.is_empty());
    }

    #[test]
    fn the_menu_goes_in_once_and_follows_the_switch() {
        let s = Scratch::new("menu-switch");
        let (mut cfg, root) = playing(&s.0);
        settle(&s.0, &cfg);
        assert!(shared_vise::ready(&root) && community::overview(&root).licences);
        assert_eq!((noted(&s.0, &root).as_deref(), state(&s.0, &cfg)), (Some("SUSPECT Menu"), State::default()));
        write(&s.0.mods(), "own.asi", "x");
        assert_eq!(noted(&s.0, &root).as_deref(), Some("SUSPECT Menu + 1"));
        write(&root, "vise.ini", "the player's settings");
        let before = tree(&root);
        settle(&s.0, &cfg);
        assert_eq!(tree(&root), before, "in place already: nothing is written");
        cfg.mod_menu = false;
        settle(&s.0, &cfg);
        assert!(!community::vise_on(&root) && !root.join("xinput1_4.dll").exists());
        assert_eq!((noted(&s.0, &root).as_deref(), state(&s.0, &cfg).problem.as_str()), (Some("1"), ""));
        let parked = tree(&root);
        settle(&s.0, &cfg);
        assert_eq!(tree(&root), parked, "off already");
        cfg.mod_menu = true;
        settle(&s.0, &cfg);
        assert!(shared_vise::ready(&root));
        assert_eq!(std::fs::read_to_string(root.join("vise.ini")).unwrap(), "the player's settings");
    }

    #[test]
    fn a_file_of_the_players_own_in_its_place_stops_no_start() {
        let s = Scratch::new("menu-conflict");
        let (mut cfg, root) = playing(&s.0);
        write(&root, "xinput1_4.dll", "another loader");
        settle(&s.0, &cfg);
        let now = state(&s.0, &cfg);
        assert!(now.problem.starts_with("vise_shared:") && now.problem.contains("xinput1_4.dll"), "{now:?}");
        assert_eq!(std::fs::read_to_string(root.join("xinput1_4.dll")).unwrap(), "another loader");
        assert!(!root.join("vise_core.dll").exists() && noted(&s.0, &root).is_none());
        // It is of that engine and of the switch as it was.
        let other = s.0.versions().join("v2.0.1");
        write(&other, home::ENGINE_EXE, "x");
        assert!(state(&s.0, &Config { selected: "v2.0.1".into(), ..cfg.clone() }).problem.is_empty());
        cfg.mod_menu = false;
        assert!(state(&s.0, &cfg).problem.is_empty());
        settle(&s.0, &cfg);
        assert!(!problem_file(&s.0).exists() && root.join("xinput1_4.dll").is_file(), "off: it is left alone");
        cfg.mod_menu = true;
        std::fs::remove_file(root.join("xinput1_4.dll")).unwrap();
        settle(&s.0, &cfg);
        assert!(shared_vise::ready(&root) && state(&s.0, &cfg).problem.is_empty());
    }

    #[test]
    fn it_stays_on_while_something_there_needs_it() {
        let s = Scratch::new("menu-needed");
        let (mut cfg, root) = playing(&s.0);
        settle(&s.0, &cfg);
        cfg.mod_menu = false;
        std::fs::create_dir_all(root.join("mods/stream/vehicles/demo")).unwrap();
        settle(&s.0, &cfg);
        assert_eq!((community::vise_on(&root), state(&s.0, &cfg).problem.as_str()), (true, "vise_cars"));
        std::fs::remove_dir_all(root.join("mods")).unwrap();
        for name in ["SpotifyRadioVise.asi", "SpotifySpatialAudio.exe", "SpotifyRadioMetadata.exe", "SpotifyRadio.ini"] {
            write(&root.join("plugins"), name, "x");
        }
        settle(&s.0, &cfg);
        assert!(community::vise_on(&root) && community::overview(&root).radio.enabled);
        community::set(&root, "radio", "VISE", false).unwrap();
        settle(&s.0, &cfg);
        assert!(!community::vise_on(&root) && state(&s.0, &cfg).problem.is_empty(), "with the radio off it goes");
        community::set(&root, "radio", "VISE", true).unwrap();
        assert!(community::vise_on(&root), "and comes back with it");
    }

    #[test]
    fn nothing_is_done_without_an_engine() {
        let s = Scratch::new("menu-no-engine");
        settle(&s.0, &Config::default());
        assert!(names(&s.0.root).is_empty());
    }
}
