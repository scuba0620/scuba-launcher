// SPDX-License-Identifier: GPL-3.0-or-later
//! The saved games of every launcher on this PC. They all keep them the same way (`saves.rs`): a folder named after the
//! title with `saves` in it, below a folder of their own. The launchers are looked for by that, not by their names, so
//! one nobody has heard of is found too. The others' are only read; one that is chosen is copied into ours.
//!
//! Each save has a small open header with the mission's name and when the game wrote it. The rest is encrypted.

use crate::saves::{self, Places};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Looking is given up after this long: what was found until then is shown.
const PATIENCE: Duration = Duration::from_secs(6);
/// Folders of Windows and of programs that hold very many others and never a launcher of this game.
const NOT_IN: &[&str] = &[
    "microsoft", "packages", "temp", "nvidia", "nvidia corporation", "google", "mozilla", "node_modules", "windows", "$recycle.bin", "system volume information",
    "program files", "program files (x86)", "programdata", "users", "steamapps", "crashdumps", "d3dscache", "package cache", "pip", "source", "versions",
];

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Found {
    /// Where the newest copy of it is: what [`take`] is asked for.
    pub path: String,
    /// "The End of the Road"; "" where the header could not be read.
    pub mission: String,
    pub autosave: bool,
    /// The game's number of the slot.
    pub slot: u32,
    /// Seconds since 1970, as the game wrote it; else the newest file's.
    pub saved: u64,
    pub bytes: u64,
    /// The launchers that have this very save.
    pub launchers: Vec<String>,
    /// It is one of those this launcher plays, and its id there.
    pub ours: bool,
    pub id: String,
}

#[derive(Serialize, Debug, Default)]
pub struct Search {
    pub games: Vec<Found>,
    pub launchers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct Header {
    mission: String,
    saved: u64,
    /// The header's own bytes: the same save has the same ones wherever it was copied.
    whole: Vec<u8>,
}

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    bytes.get(at..at + 4)?.try_into().ok().map(u32::from_le_bytes)
}

/// A line of the game's, two bytes a letter, up to its zero.
fn line(bytes: &[u8]) -> Option<String> {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).take_while(|u| *u != 0).collect();
    let text = String::from_utf16(&units).ok()?;
    (!text.is_empty() && text.chars().count() <= 120 && !text.chars().any(char::is_control)).then(|| text.trim().to_string())
}

/// The save's header, a file of its own (296 bytes): 6, sizes and sums, then the time at 16 and the name at 36.
fn header(bytes: &[u8]) -> Option<Header> {
    if bytes.len() != 296 || number(bytes, 0)? != 6 {
        return None;
    }
    let saved = u64::from(number(bytes, 16)?);
    // Between 2020 and 2100.
    (1_577_836_800..4_102_444_800).contains(&saved).then_some(())?;
    Some(Header { mission: line(&bytes[36..])?, saved, whole: bytes.to_vec() })
}

/// The header of the container's newest version (`v21`).
fn header_of(container: &Path) -> Option<Header> {
    let mut versions: Vec<(u64, PathBuf)> = saves::subdirs(container).into_iter().filter_map(|d| Some((saves::name_of(&d).strip_prefix('v')?.parse().ok()?, d))).collect();
    versions.sort_by_key(|v| std::cmp::Reverse(v.0));
    versions.into_iter().find_map(|(_, dir)| {
        std::fs::read_dir(dir).ok()?.flatten().filter(|e| e.metadata().is_ok_and(|m| m.is_file() && m.len() == 296)).find_map(|e| header(&std::fs::read(e.path()).ok()?))
    })
}

/// "(Autosave) The End of the Road" without its first part, in whatever language.
fn plain(mission: &str) -> &str {
    match mission.strip_prefix('(').and_then(|rest| rest.split_once(')')) {
        Some((_, rest)) if !rest.trim().is_empty() => rest.trim(),
        _ => mission,
    }
}

/// What a launcher is called, by the folder it keeps its things in. (keep-name)
fn launcher_name(root: &Path) -> String {
    let names: Vec<String> = root.components().rev().filter_map(|c| match c { std::path::Component::Normal(n) => Some(n.to_string_lossy().into_owned()), _ => None }).collect();
    let known = |name: &str| {
        let n = name.to_ascii_lowercase();
        let is = |words: &[&str]| words.iter().any(|w| n.contains(w));
        if n == "scubaprivate" { Some("Scuba Private 1") }
        else if n == "scubaprivate2" || is(&["scuba-private-2"]) { Some("Scuba Private 2") }
        else if is(&["vodka"]) { Some("VODKA") }
        else if is(&["victorysuspect", "victory-suspect"]) { Some("Victory Suspect") } // keep-name
        else if is(&["victorybogdy"]) { Some("Victory Bogdy") }
        else if is(&["larp"]) { Some("LMB / LARP") }
        else { None }
    };
    if let Some(name) = names.iter().find_map(|n| known(n)) {
        return name.into();
    }
    // `Something\Data` is Something's.
    names.iter().find(|n| !["data", "launcher", "user"].contains(&n.to_ascii_lowercase().as_str())).cloned().unwrap_or_else(|| root.display().to_string())
}

/// The folders with saves of this game at `dir` and up to `deep` folders below it.
fn look(dir: &Path, deep: usize, until: Instant, out: &mut Vec<PathBuf>) {
    if Instant::now() > until {
        return;
    }
    for (saves_dir, root) in [(dir.join("data").join(saves::TITLE).join("saves"), dir), (dir.join(saves::TITLE).join("saves"), dir)] {
        if saves::plain_dir(&saves_dir) && !out.contains(&root.to_path_buf()) {
            out.push(root.to_path_buf());
        }
    }
    if deep == 0 {
        return;
    }
    for d in saves::subdirs(dir) {
        let name = saves::name_of(&d).to_ascii_lowercase();
        if name != saves::TITLE.to_ascii_lowercase() && !NOT_IN.contains(&name.as_str()) && !name.starts_with('.') {
            look(&d, deep - 1, until, out);
        }
    }
}

fn saves_in(root: &Path) -> PathBuf {
    let usual = root.join("data").join(saves::TITLE).join("saves");
    if saves::plain_dir(&usual) { usual } else { root.join(saves::TITLE).join("saves") }
}

/// Where launchers keep their things, and how far down: the two folders of Windows for it, the usual places for a
/// program without an installer, and beside this one and the game.
fn places_to_look(ours: &Path, game: &str) -> Vec<(PathBuf, usize)> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    let mut out: Vec<(PathBuf, usize)> = Vec::new();
    out.extend([var("LOCALAPPDATA"), var("APPDATA")].into_iter().flatten().map(|p| (p, 3)));
    if let Some(user) = var("USERPROFILE") {
        out.extend(["Desktop", "Documents", "Downloads", "Games"].map(|n| (user.join(n), 3)));
    }
    out.extend(ours.ancestors().skip(1).take(3).map(|p| (p.to_path_buf(), 2)));
    if !game.is_empty() {
        out.extend(Path::new(game).ancestors().take(3).map(|p| (p.to_path_buf(), 2)));
    }
    out.retain(|(p, _)| p.is_dir());
    out
}

/// Every save on this PC, the newest first; the same one in several launchers is one with all their names.
pub fn search(ours: &Path, game: &str) -> Search {
    let until = Instant::now() + PATIENCE;
    let mut roots = vec![ours.to_path_buf()];
    for (dir, deep) in places_to_look(ours, game) {
        look(&dir, deep, until, &mut roots);
    }
    gather(ours, &roots)
}

fn gather(ours: &Path, roots: &[PathBuf]) -> Search {
    let mut out = Search::default();
    let mut seen: Vec<Vec<u8>> = Vec::new();
    let mut looked: Vec<PathBuf> = Vec::new();
    for root in roots {
        let real = root.canonicalize().unwrap_or_else(|_| root.clone());
        if looked.contains(&real) {
            continue;
        }
        looked.push(real);
        let own = root == ours;
        let launcher = if own { "Scuba Private 2".to_string() } else { launcher_name(root) };
        let mut any = false;
        for container in saves::containers(&saves_in(root)) {
            let id = saves::name_of(&container);
            let Some(slot) = saves::slot_name(&id).and_then(|n| n.strip_prefix("SARC")?.parse::<u32>().ok()) else { continue };
            any = true;
            let head = header_of(&container);
            let (bytes, changed) = saves::measure(&container);
            if let Some(at) = head.as_ref().and_then(|h| seen.iter().position(|s| *s == h.whole)) {
                let same = &mut out.games[at];
                if !same.launchers.contains(&launcher) {
                    same.launchers.push(launcher.clone());
                }
                continue;
            }
            seen.push(head.as_ref().map(|h| h.whole.clone()).unwrap_or_default());
            let text = head.as_ref().map_or("", |h| h.mission.as_str());
            out.games.push(Found {
                path: container.display().to_string(),
                mission: plain(text).to_string(),
                // The game's own slot for it, whatever its language calls it.
                autosave: slot == 15 || plain(text) != text,
                slot,
                saved: head.as_ref().map_or(changed, |h| h.saved),
                bytes,
                launchers: vec![launcher.clone()],
                ours: own,
                id: if own { id } else { String::new() },
            });
        }
        if any && !out.launchers.contains(&launcher) {
            out.launchers.push(launcher);
        }
    }
    out.games.sort_by_key(|g| std::cmp::Reverse(g.saved));
    out
}

/// Copies one save of another launcher into ours, in its own slot. All of ours are kept in a copy first; `path` counts
/// only when it is one that the search finds.
pub fn take(p: &Places, found: &Search, path: &str) -> Result<(), String> {
    let game = found.games.iter().find(|g| g.path == path && !g.ours).ok_or("save_gone")?;
    let from = PathBuf::from(&game.path);
    let id = saves::name_of(&from);
    if saves::slot_name(&id).is_none() || !saves::plain_dir(&from) {
        return Err("save_gone".into());
    }
    // `<user>\<service>\<container>`: the game looks for it below the same two.
    let service = from.parent().ok_or("save_gone")?;
    let user = service.parent().ok_or("save_gone")?;
    let there = saves::containers(&p.saves).into_iter().find_map(|c| c.parent().map(Path::to_path_buf));
    let to = there.unwrap_or_else(|| p.saves.join(saves::name_of(user)).join(saves::name_of(service)));
    std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
    let (next, before) = (to.join(format!("{id}.next")), to.join(format!("{id}.before")));
    for left in [&next, &before] {
        if left.exists() {
            std::fs::remove_dir_all(left).map_err(|e| e.to_string())?;
        }
    }
    if let Err(why) = saves::copy_tree(&from, &next) {
        let _ = std::fs::remove_dir_all(&next);
        return Err(why);
    }
    let kept = saves::keep(p, "Before bringing in a saved game", true);
    let target = to.join(&id);
    let swapped = kept.and_then(|_| {
        if target.exists() {
            std::fs::rename(&target, &before).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&next, &target).map_err(|e| {
            let _ = std::fs::rename(&before, &target);
            e.to_string()
        })
    });
    let _ = std::fs::remove_dir_all(if swapped.is_ok() { &before } else { &next });
    swapped?;
    // Without a profile of its own yet, the game takes the one the save was made with.
    let has = |start: &str| saves::containers(&p.saves).iter().any(|c| saves::name_of(c).starts_with(start));
    if !has("Player~") {
        for other in saves::subdirs(service).into_iter().filter(|c| saves::name_of(c).starts_with("Player~")) {
            saves::copy_tree(&other, &to.join(saves::name_of(&other)))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERVICE: &str = "0009000000000001/00000000-0000-0000-0000-00007952987a";

    fn head(mission: &str, saved: u32) -> Vec<u8> {
        let mut b = vec![0u8; 296];
        b[0] = 6;
        b[8..12].copy_from_slice(&saved.wrapping_mul(2_654_435_761).to_le_bytes());
        b[16..20].copy_from_slice(&saved.to_le_bytes());
        for (i, u) in mission.encode_utf16().enumerate() {
            b[36 + i * 2..38 + i * 2].copy_from_slice(&u.to_le_bytes());
        }
        b
    }

    fn put(root: &Path, id: &str, mission: &str, saved: u32) {
        let dir = root.join("data").join(saves::TITLE).join("saves").join(SERVICE).join(id).join("v7");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("0"), format!("{mission}{saved}")).unwrap();
        std::fs::write(dir.join("1"), head(mission, saved)).unwrap();
        std::fs::write(dir.join("manifest"), "m").unwrap();
    }

    const ONE: &str = "SARC0001~f3a9b5e1a0576e49";
    const AUTO: &str = "SARC0015~f3ad35e1a05a7da0";

    #[test]
    fn the_header_says_the_mission_and_the_time() {
        let h = header(&head("The End of the Road", 1_798_000_237)).unwrap();
        assert_eq!((h.mission.as_str(), h.saved), ("The End of the Road", 1_798_000_237));
        assert!(header(&head("", 1_798_000_237)).is_none() && header(&head("x", 5)).is_none() && header(&[6; 40]).is_none());
        let mut other = head("x", 1_798_000_237);
        other[0] = 7;
        assert!(header(&other).is_none(), "a layout that is not known");
        assert_eq!((plain("(Autosave) The End"), plain("(Autoguardado) A"), plain("The End (2)"), plain("(x)")), ("The End", "A", "The End (2)", "(x)"));
    }

    #[test]
    fn every_launcher_is_found_the_newest_save_first_and_the_same_one_once() {
        let s = crate::home::scratch::Scratch::new("save-find");
        let base = s.0.root.join("local");
        let ours = base.join("Scuba-Private-2.0").join("Data");
        put(&ours, ONE, "Mine", 1_798_000_100);
        put(&base.join("app.skuza.vodka"), ONE, "Mine", 1_798_000_100);
        put(&base.join("app.skuza.vodka"), AUTO, "(Autosave) Later", 1_798_000_900);
        put(&base.join("Some Launcher").join("x").join("Data"), ONE, "Old", 1_797_000_000);
        put(&base.join("versions").join("no"), ONE, "Hidden", 1_798_100_000);
        std::fs::create_dir_all(base.join("Empty").join("data").join(saves::TITLE).join("saves")).unwrap();
        let mut roots = vec![ours.clone()];
        look(&base, 3, Instant::now() + PATIENCE, &mut roots);
        let found = gather(&ours, &roots);
        let of: Vec<_> = found.games.iter().map(|g| (g.mission.as_str(), g.slot, g.autosave, g.ours, g.launchers.join("+"))).collect();
        assert_eq!(of, [
            ("Later", 15, true, false, "VODKA".into()),
            ("Mine", 1, false, true, "Scuba Private 2+VODKA".into()),
            ("Old", 1, false, false, "x".to_string()),
        ]);
        assert_eq!(found.launchers.len(), 3, "{:?}", found.launchers);
    }

    #[test]
    fn a_save_is_copied_in_with_ours_kept_and_theirs_as_it_was() {
        let s = crate::home::scratch::Scratch::new("save-take");
        let (ours, theirs) = (s.0.root.join("ours"), s.0.root.join("VODKA"));
        put(&theirs, ONE, "Theirs", 1_798_000_900);
        put(&theirs, "Player~333dc56ddffd8ea0", "p", 1);
        let p = saves::places(&ours);
        let search = || gather(&ours, &[ours.clone(), theirs.clone()]);
        // With nothing here yet: the profile comes too.
        let path = search().games[0].path.clone();
        take(&p, &search(), &path).unwrap();
        let now = search();
        assert_eq!((now.games.len(), now.games[0].ours, now.games[0].launchers.len()), (1, true, 2));
        assert!(saves::containers(&p.saves).iter().any(|c| saves::name_of(c).starts_with("Player~")));
        // Over one that was played on here.
        put(&ours, ONE, "Mine", 1_798_001_000);
        let found = search();
        assert_eq!(found.games.len(), 2);
        let path = found.games.iter().find(|g| !g.ours).unwrap().path.clone();
        take(&p, &found, &path).unwrap();
        assert_eq!(search().games.iter().map(|g| g.mission.as_str()).collect::<Vec<_>>(), ["Theirs"]);
        assert_eq!(header_of(&saves::containers(&saves_in(&theirs))[1]).unwrap().mission, "Theirs");
        let copies = saves::subdirs(&p.library);
        assert!(copies.iter().any(|c| saves::containers(&c.join("saves")).iter().any(|c| header_of(c).is_some_and(|h| h.mission == "Mine"))), "ours is in a copy");
        // Only what the search found.
        assert_eq!(take(&p, &found, &s.0.root.display().to_string()).unwrap_err(), "save_gone");
        let own = search().games[0].path.clone();
        assert_eq!(take(&p, &search(), &own).unwrap_err(), "save_gone");
    }

    #[test]
    fn launchers_are_named_as_people_know_them() {
        let of = |p: &str| launcher_name(Path::new(p));
        assert_eq!(of("C:/Users/a/AppData/Local/ScubaPrivate"), "Scuba Private 1");
        assert_eq!(of("C:/Users/a/AppData/Local/VODKA/vimp/scuba"), "VODKA");
        assert_eq!(of("C:/Users/a/AppData/Local/VIctorySuspect"), "Victory Suspect"); // keep-name
        assert_eq!(of("D:/Games/Nice One/Data"), "Nice One");
    }

    /// The folders of a PC as they are, given in SAVES_IN with `;` between them: prints what is found.
    #[test]
    #[ignore = "run by hand over real folders"]
    fn what_is_in_real_folders() {
        let roots: Vec<PathBuf> = std::env::var("SAVES_IN").unwrap().split(';').map(PathBuf::from).collect();
        for g in gather(&roots[0], &roots).games {
            println!("{} | {} | auto {} | slot {} | {} | {:?}", g.saved, g.mission, g.autosave, g.slot, g.bytes, g.launchers);
        }
    }
}
