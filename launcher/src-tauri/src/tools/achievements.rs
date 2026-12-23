// SPDX-License-Identifier: GPL-3.0-or-later
//! The game's achievements and how far the player is with each. The engine notes them offline in the
//! title's folder (`achievements.json`, with an `achievements.txt` of the plain numbers); this reads
//! them, brings in what other programs noted, and starts over after a copy. Ported from
//! `achievements.rs` of the launcher that came with the engine (GPL-3.0-or-later).
//!
//! An import never lowers anything and never forgets when something was unlocked. The files it reads
//! are only read.

pub mod catalog;

use crate::home::{self, Home};
use crate::storage;
use catalog::{Entry, Tier, ALL_DONE, BASE};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const FILE: &str = "achievements.json";
const TEXT_FILE: &str = "achievements.txt";
/// Titles and descriptions of the player's own, in tab-separated columns: `id`, `title`,
/// `description`, `gamerscore`, `tier`, `hidden`, `max_value`. The engine reads it too.
const OWN_CATALOG: &str = "achievements-catalog.tsv";
const SCHEMA: u32 = 1;
const HIGHEST_ID: u32 = 4096;
const MOST_BYTES: u64 = 4 << 20;
/// The game's id in its present and an earlier build: the achievements are the same.
const TITLES: [&str; 2] = [storage::TITLE, "2053159A"];
/// Mods that say the achievements themselves: with one of them on, the engine's own notices are left
/// out unless the player wants them (`EXTERNAL_ACHIEVEMENT_DLLS` of the engine's `mods.rs`).
const OTHER_NOTIFIERS: [&str; 6] =
    ["achievements.dll", "achievements-with-graphics.dll", "local_achievements.dll", "vicetrack.dll", "rage9_ach_notifier.dll", "meritline.dll"];
/// The folders of `%LOCALAPPDATA%` where other achievement mods keep theirs.
const OTHER_FOLDERS: [&str; 8] = [
    "GTA VI Achievements Enhanced", "ViceTrack", "SumoNoir-Achievements", "SumoNoir Achievements", "SumoNoir", "Meritline", "local-achievements",
    "GTA VI Achievements",
];

// ---- the file ----

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
struct Progress {
    percent: u8,
    #[serde(default)]
    unlocked_at: Option<i64>,
    #[serde(default)]
    imported: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Store {
    schema: u32,
    #[serde(default)]
    title_id: String,
    /// The engine's own mark: the first report of the game after a start over is noted without notices.
    #[serde(default)]
    seeded_quiet_import: bool,
    #[serde(default)]
    entries: BTreeMap<String, Progress>,
}

impl Default for Store {
    fn default() -> Store {
        Store { schema: SCHEMA, title_id: storage::TITLE.into(), seeded_quiet_import: false, entries: BTreeMap::new() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Merged {
    Nothing,
    Added,
    Raised,
}

impl Store {
    fn of(&self, id: u32) -> Option<&Progress> {
        self.entries.get(&id.to_string())
    }
    fn unlocked(&self, id: u32) -> bool {
        self.of(id).is_some_and(|p| p.percent >= 100)
    }

    /// Never lowers what is there, nor loses the time something was unlocked.
    fn merge(&mut self, id: u32, percent: u8, at: Option<i64>, imported: bool) -> Merged {
        let percent = percent.min(100);
        if id == 0 || id > HIGHEST_ID || percent == 0 {
            return Merged::Nothing;
        }
        let at = at.filter(|&t| t > 0 && percent == 100);
        let Some(old) = self.entries.get_mut(&id.to_string()) else {
            self.entries.insert(id.to_string(), Progress { percent, unlocked_at: at, imported });
            return Merged::Added;
        };
        if percent > old.percent {
            old.percent = percent;
            if percent == 100 {
                old.unlocked_at = old.unlocked_at.or(at);
                old.imported = imported;
            }
            Merged::Raised
        } else if percent == 100 && old.unlocked_at.is_none() && at.is_some() {
            old.unlocked_at = at;
            Merged::Raised
        } else {
            Merged::Nothing
        }
    }

    /// The one that comes with all the others; whether it is new.
    fn complete(&mut self) -> bool {
        if self.unlocked(ALL_DONE) || !(1..=BASE).all(|id| self.unlocked(id)) {
            return false;
        }
        let at = (1..=BASE).filter_map(|id| self.of(id)?.unlocked_at).max();
        let imported = (1..=BASE).all(|id| self.of(id).is_some_and(|p| p.imported));
        self.entries.insert(ALL_DONE.to_string(), Progress { percent: 100, unlocked_at: at, imported });
        true
    }
}

fn folder(home: &Home) -> PathBuf {
    storage::title_dir(&home.root)
}

/// A plain file (not a link) of a size these have.
fn bytes_of(path: &Path) -> Option<Vec<u8>> {
    std::fs::symlink_metadata(path).ok().filter(|m| m.is_file() && m.len() <= MOST_BYTES)?;
    std::fs::read(path).ok()
}

/// The engine's file, or its text one while there is no other.
fn load(home: &Home) -> Result<Store, String> {
    let dir = folder(home);
    let mut store = Store::default();
    if dir.join(FILE).exists() {
        let read: Store = bytes_of(&dir.join(FILE)).and_then(|b| serde_json::from_slice(&b).ok()).ok_or("achievements_broken")?;
        store.seeded_quiet_import = read.seeded_quiet_import;
        for (id, p) in read.entries {
            store.merge(id.trim().parse().unwrap_or(0), p.percent, p.unlocked_at, p.imported);
        }
    } else if let Some(text) = bytes_of(&dir.join(TEXT_FILE)) {
        for (id, percent, at) in in_text(&text) {
            store.merge(id, percent, at, true);
        }
    }
    store.complete();
    Ok(store)
}

fn save(home: &Home, store: &Store) -> Result<(), String> {
    let mut json = serde_json::to_vec_pretty(store).map_err(|e| e.to_string())?;
    json.push(b'\n');
    home::write_atomic(&folder(home).join(FILE), &json)?;
    let text: String = (1..=BASE).filter_map(|id| Some(format!("{id}\t{}\n", store.of(id)?.percent))).collect();
    home::write_atomic(&folder(home).join(TEXT_FILE), text.as_bytes())
}

// ---- the list ----

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Item {
    pub id: u32,
    pub title: String,
    pub description: String,
    pub gamerscore: u32,
    pub tier: Tier,
    pub hidden: bool,
    pub percent: u8,
    /// How many of `max`.
    pub count: u32,
    pub max: u32,
    pub unlocked: bool,
    /// Seconds since 1970.
    pub unlocked_at: Option<i64>,
    pub imported: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Listed {
    pub items: Vec<Item>,
    /// Of the game's own, without the one for all of them.
    pub unlocked: u32,
    pub total: u32,
    pub gamerscore: u32,
    pub max_gamerscore: u32,
    pub all_done: bool,
    /// Story ones stay hidden until unlocked (`[achievements] hide_secrets`).
    pub hide_secrets: bool,
    /// The player's own titles are in use.
    pub own_catalog: bool,
    /// A mod in the mods folder that says the achievements itself.
    pub notifier: Option<String>,
    /// The file is there and cannot be read: nothing is imported over it.
    pub broken: bool,
}

/// The built-in list with the player's own titles over it.
fn entries(home: &Home) -> (Vec<Entry>, bool) {
    let mut by_id: BTreeMap<u32, Entry> = catalog::LIST.iter().map(Entry::from).map(|e| (e.id, e)).collect();
    let own = bytes_of(&folder(home).join(OWN_CATALOG)).unwrap_or_default();
    let mut used = false;
    for line in String::from_utf8_lossy(&own).trim_start_matches('\u{feff}').lines() {
        let column: Vec<&str> = line.split('\t').map(str::trim).collect();
        let Some(id) = column[0].parse().ok().filter(|id| (1..=HIGHEST_ID).contains(id)) else { continue };
        let Some(title) = column.get(1).filter(|t| !t.is_empty()) else { continue };
        let at = |n: usize| column.get(n).copied().filter(|t| !t.is_empty());
        let e = by_id.entry(id).or_insert_with(|| Entry { id, title: String::new(), description: String::new(), gamerscore: 15, tier: Tier::Bronze, max: 1, hidden: false });
        e.title = title.to_string();
        if let Some(text) = at(2) {
            e.description = text.into();
        }
        e.gamerscore = at(3).and_then(|t| t.parse().ok()).map_or(e.gamerscore, |g: u32| g.min(1000));
        e.tier = at(4).and_then(Tier::of).unwrap_or(e.tier);
        e.hidden = match at(5).map(str::to_ascii_lowercase).as_deref() {
            Some("true" | "1" | "yes" | "hidden") => true,
            Some("false" | "0" | "no" | "visible") => false,
            _ => e.hidden,
        };
        e.max = at(6).and_then(|t| t.parse().ok()).filter(|&m| m > 0).unwrap_or(e.max);
        used = true;
    }
    let last = by_id.remove(&ALL_DONE);
    (by_id.into_values().chain(last).collect(), used)
}

fn notifier(home: &Home) -> Option<String> {
    std::fs::read_dir(home.mods()).ok()?.flatten().filter_map(|e| e.file_name().into_string().ok()).find(|n| OTHER_NOTIFIERS.iter().any(|o| o.eq_ignore_ascii_case(n)))
}

pub fn list(home: &Home) -> Listed {
    let (store, broken) = match load(home) {
        Ok(store) => (store, false),
        Err(_) => (Store::default(), true),
    };
    let (mut entries, own_catalog) = entries(home);
    // What the engine noted that no list names.
    let known: BTreeSet<u32> = entries.iter().map(|e| e.id).collect();
    let mut more: Vec<u32> = store.entries.keys().filter_map(|k| k.parse().ok()).filter(|id| !known.contains(id)).collect();
    more.sort_unstable();
    entries.extend(more.into_iter().map(|id| Entry { id, title: format!("#{id}"), description: String::new(), gamerscore: 0, tier: Tier::Bronze, max: 1, hidden: false }));

    let unlocked = (1..=BASE).filter(|&id| store.unlocked(id)).count() as u32;
    let items: Vec<Item> = entries
        .into_iter()
        .map(|e| {
            let p = store.of(e.id).cloned().unwrap_or_default();
            let (percent, count) = match e.id {
                ALL_DONE if p.percent < 100 => ((unlocked * 100 / BASE).min(99) as u8, unlocked),
                _ => (p.percent, ((u64::from(p.percent) * u64::from(e.max) + 50) / 100) as u32),
            };
            Item {
                id: e.id,
                title: e.title,
                description: e.description,
                gamerscore: e.gamerscore,
                tier: e.tier,
                hidden: e.hidden,
                percent,
                count,
                max: e.max,
                unlocked: percent >= 100,
                unlocked_at: p.unlocked_at,
                imported: p.imported,
            }
        })
        .collect();
    let hide = crate::settings::load(&crate::settings::path(home)).ok().and_then(|d| d.get("achievements", "hide_secrets")?.as_bool());
    Listed {
        unlocked,
        total: BASE,
        gamerscore: items.iter().filter(|i| i.unlocked).map(|i| i.gamerscore).sum(),
        max_gamerscore: items.iter().map(|i| i.gamerscore).sum(),
        all_done: store.unlocked(ALL_DONE),
        hide_secrets: hide.unwrap_or(true),
        own_catalog,
        notifier: notifier(home),
        broken,
        items,
    }
}

// ---- import ----

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Import {
    pub added: u32,
    pub raised: u32,
    /// The files looked at, and those something came from.
    pub read: u32,
    pub from: Vec<String>,
}

/// Brings in what is further along elsewhere: in `chosen` (a file, or a folder with one) when the player
/// chose it, else in what other achievement mods and other installations left on this PC. The game must
/// be closed: the caller checks.
pub fn import(home: &Home, chosen: Option<&Path>, local: &Path) -> Result<Import, String> {
    let mut store = load(home)?;
    let had_file = folder(home).join(FILE).exists();
    let files = match chosen {
        Some(path) => chosen_files(path),
        None => found_files(home, local),
    };
    let own: Vec<PathBuf> = [FILE, TEXT_FILE].iter().filter_map(|f| folder(home).join(f).canonicalize().ok()).collect();
    let mut seen = BTreeSet::new();
    let mut out = Import::default();
    for file in files {
        let Ok(real) = file.canonicalize() else { continue };
        if own.contains(&real) || !seen.insert(real) {
            continue;
        }
        let Some(bytes) = bytes_of(&file) else { continue };
        out.read += 1;
        let before = (out.added, out.raised);
        for (id, percent, at) in read_file(&file, &bytes) {
            match store.merge(id, percent, at, true) {
                Merged::Added => out.added += 1,
                Merged::Raised => out.raised += 1,
                Merged::Nothing => {}
            }
        }
        if (out.added, out.raised) != before {
            out.from.push(file.display().to_string());
        }
    }
    if chosen.is_some() && out.read == 0 {
        return Err("achievements_none".into());
    }
    store.complete();
    if out.added + out.raised > 0 || (!had_file && !store.entries.is_empty()) {
        // What came in is not announced in the game.
        store.seeded_quiet_import = true;
        save(home, &store)?;
    }
    Ok(out)
}

/// What the engine keeps of a title below a data folder.
fn title_files(data: &Path) -> impl Iterator<Item = PathBuf> + '_ {
    TITLES.into_iter().flat_map(move |t| [FILE, TEXT_FILE].map(|f| data.join(t).join(f)))
}

fn chosen_files(path: &Path) -> Vec<PathBuf> {
    if path.is_file() {
        return vec![path.to_path_buf()];
    }
    [FILE, TEXT_FILE].iter().map(|f| path.join(f)).chain(title_files(path)).chain(title_files(&path.join("data"))).filter(|p| p.is_file()).collect()
}

fn found_files(home: &Home, local: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for name in OTHER_FOLDERS {
        progress_files(&local.join(name), 2, false, &mut out);
    }
    progress_files(&home.mods(), 1, true, &mut out);
    // Another installation of this engine, whatever its name: `<folder>\data\<title>`.
    for e in std::fs::read_dir(local).into_iter().flatten().flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) && e.path() != home.root {
            out.extend(title_files(&e.path().join("data")).filter(|p| p.is_file()));
        }
    }
    out
}

/// The files of `dir` that may hold somebody's progress; links are not followed. `named`: only those
/// (and the folders) whose name says so.
fn progress_files(dir: &Path, depth: usize, named: bool, out: &mut Vec<PathBuf>) {
    let mut inside: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().collect();
    inside.sort_by_key(|e| e.file_name());
    for e in inside {
        let Ok(kind) = e.file_type() else { continue };
        let name = e.file_name().to_string_lossy().to_ascii_lowercase();
        if named && !["achiev", "sumonoir", "vicetrack", "meritline", "troph"].iter().any(|w| name.contains(w)) {
            continue;
        }
        if kind.is_dir() && depth > 0 {
            progress_files(&e.path(), depth - 1, false, out);
        } else if kind.is_file()
            && ["json", "txt", "dat", "tsv", "csv"].iter().any(|x| name.ends_with(&format!(".{x}")))
            && !["backup", "catalog", "lang", "locale", "config", "settings"].iter().any(|w| name.contains(w))
        {
            out.push(e.path());
        }
    }
}

type Found = (u32, u8, Option<i64>);

fn read_file(path: &Path, bytes: &[u8]) -> Vec<Found> {
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let json = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json"));
    if json || matches!(text.iter().find(|b| !b.is_ascii_whitespace()), Some(b'{' | b'[')) {
        let mut out = Vec::new();
        if let Ok(v) = serde_json::from_slice(text) {
            in_json(&v, 0, &mut out);
        }
        if json || !out.is_empty() {
            return out;
        }
    }
    in_text(text)
}

fn id_of(v: &Value) -> Option<u32> {
    let id = v.as_u64().or_else(|| v.as_str()?.trim().parse().ok())?;
    u32::try_from(id).ok().filter(|id| (1..=HIGHEST_ID).contains(id))
}

/// Seconds since 1970, from seconds or milliseconds.
fn seconds(t: i64) -> Option<i64> {
    (t > 0).then_some(if t > 1_000_000_000_000 { t / 1000 } else { t })
}

/// The shapes other programs write: a list of ids or of `{id, percent..}`, a map by id, or either below
/// one of the usual names.
fn in_json(v: &Value, depth: u32, out: &mut Vec<Found>) {
    if depth > 8 {
        return;
    }
    match v {
        Value::Array(list) => out.extend(list.iter().filter_map(|item| match item {
            Value::Object(o) => {
                let (percent, at) = progress(item)?;
                Some((id_of(o.get("id")?)?, percent, at))
            }
            id => Some((id_of(id)?, 100, None)),
        })),
        Value::Object(map) => {
            for name in ["entries", "achievements", "progress", "unlocked", "items"] {
                if let Some(inner) = map.get(name) {
                    in_json(inner, depth + 1, out);
                }
            }
            for (k, v) in map {
                if let (Some(id), Some((percent, at))) = (id_of(&Value::String(k.clone())), progress(v)) {
                    out.push((id, percent, at));
                }
            }
        }
        _ => {}
    }
}

fn progress(v: &Value) -> Option<(u8, Option<i64>)> {
    let percent = |v: &Value| v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).map(|p| p.clamp(0.0, 100.0).floor() as u8);
    let (percent, at) = match v {
        Value::Bool(true) => (100, None),
        Value::Number(_) => (percent(v)?, None),
        Value::Object(o) => {
            let first = |names: &[&str]| names.iter().find_map(|n| o.get(*n));
            let at = first(&["unlocked_at", "unlockedAt", "unlocked_unix", "unlockedUnix", "timestamp"])
                .and_then(|v| v.as_i64().or_else(|| v.as_str()?.trim().parse().ok()))
                .and_then(seconds);
            let done = first(&["unlocked", "completed"]).and_then(Value::as_bool);
            let part = first(&["percent", "percentComplete", "percent_complete", "progress"]).and_then(percent);
            let percent = match (done, part) {
                (Some(true), _) => 100,
                (_, Some(p)) => p,
                (None, None) if at.is_some() => 100,
                _ => return None,
            };
            (percent, at)
        }
        _ => return None,
    };
    (percent > 0).then_some((percent, at))
}

/// Lines of `id percent [time]`, apart by spaces, tabs, commas, `=` or `:`.
fn in_text(bytes: &[u8]) -> Vec<Found> {
    let text = String::from_utf8_lossy(bytes);
    text.trim_start_matches('\u{feff}')
        .lines()
        .filter(|l| !l.trim_start().starts_with(['#', ';', '/']))
        .filter_map(|l| {
            let mut word = l.split(|c: char| c.is_whitespace() || matches!(c, ',' | '=' | ':')).filter(|w| !w.is_empty());
            let id = word.next()?.parse().ok().filter(|id| (1..=HIGHEST_ID).contains(id))?;
            let percent: u32 = word.next()?.trim_end_matches('%').parse().ok()?;
            let at = word.next().and_then(|w| w.parse().ok()).and_then(seconds);
            (percent > 0).then_some((id, percent.min(100) as u8, at))
        })
        .collect()
}

// ---- start over ----

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Reset {
    /// The copy's name, beside the file; empty when there was nothing to copy.
    pub copy: String,
    pub cleared: u32,
}

/// Empties the list, after a copy of the file beside it. A file that cannot be read is copied too. The
/// game must be closed: the caller checks.
pub fn reset(home: &Home) -> Result<Reset, String> {
    let dir = folder(home);
    let store = load(home);
    let cleared = store.as_ref().map_or(0, |s| s.entries.len() as u32);
    let bytes = match (std::fs::read(dir.join(FILE)), store) {
        (Ok(bytes), _) => Some(bytes),
        (Err(e), _) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
        (_, Ok(s)) if !s.entries.is_empty() => Some(serde_json::to_vec_pretty(&s).map_err(|e| e.to_string())?),
        _ => None,
    };
    let mut copy = String::new();
    if let Some(bytes) = bytes {
        let stamp = storage::stamp(std::time::SystemTime::now());
        let names = std::iter::once(String::new()).chain((2..).map(|n| format!("-{n}")));
        copy = names.map(|n| format!("achievements-backup-{stamp}{n}.json")).find(|n| !dir.join(n).exists()).unwrap_or_default();
        home::write_atomic(&dir.join(&copy), &bytes)?;
    }
    save(home, &Store::default())?;
    Ok(Reset { copy, cleared })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;

    fn put(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    fn item(l: &Listed, id: u32) -> Item {
        l.items.iter().find(|i| i.id == id).unwrap().clone()
    }

    /// The very text the engine writes (`serialize_json` of its `achievements.rs`).
    const ENGINES: &str = "{\n  \"schema\": 1,\n  \"title_id\": \"7952987A\",\n  \"seeded_quiet_import\": true,\n  \"entries\": {\n    \"1\": { \"percent\": 100, \"unlocked_at\": 1797494400, \"imported\": false },\n    \"14\": { \"percent\": 48, \"unlocked_at\": null, \"imported\": false }\n  }\n}\n";

    #[test]
    fn should_list_what_the_engine_noted() {
        let s = Scratch::new("ach-list");
        let empty = list(&s.0);
        assert_eq!((empty.items.len(), empty.unlocked, empty.total, empty.max_gamerscore), (55, 0, 54, 1000));
        assert!(empty.hide_secrets && !empty.broken && !folder(&s.0).exists(), "nothing is written to look");
        put(&folder(&s.0).join(FILE), ENGINES);
        let l = list(&s.0);
        assert_eq!((l.unlocked, l.gamerscore, l.all_done), (1, 10, false));
        let first = item(&l, 1);
        assert!(first.unlocked && first.hidden && first.unlocked_at == Some(1_797_494_400));
        let stunts = item(&l, 14);
        assert_eq!((stunts.percent, stunts.count, stunts.max, stunts.tier), (48, 120, 250, Tier::Silver));
        assert_eq!((item(&l, 1000).percent, item(&l, 1000).count), (1, 1));
        put(&crate::settings::path(&s.0), "[achievements]\nhide_secrets = false\n");
        put(&s.0.mods().join("ViceTrack.dll"), "x");
        let l = list(&s.0);
        assert_eq!((l.hide_secrets, l.notifier.as_deref()), (false, Some("ViceTrack.dll")));
    }

    #[test]
    fn should_bring_in_what_is_further_along_and_lower_nothing() {
        let s = Scratch::new("ach-import");
        let local = s.0.root.join("local");
        put(&folder(&s.0).join(FILE), &ENGINES.replace("48", "80"));
        put(&local.join("Another Launcher").join("data").join(storage::TITLE).join(TEXT_FILE), "1\t100\n14\t30\n15\t55\n16\t55\n");
        put(&local.join("GTA VI Achievements Enhanced").join("progress.txt"), "# id percent time\n2 100 1797494400\n15 90 0\n");
        put(&local.join("ViceTrack").join("achievements.json"), r#"{"achievements":[{"id":3,"percentComplete":100,"unlockedAt":1797500000000},{"id":14,"percent":25}]}"#);
        put(&local.join("ViceTrack").join("settings.json"), r#"{"40": 100}"#);
        put(&s.0.mods().join("meritline-achievements.json"), r#"{"5": 100, "6": false, "9999": 100}"#);
        put(&s.0.mods().join("menu.json"), r#"{"7": 100}"#);
        let done = import(&s.0, None, &local).unwrap();
        assert_eq!((done.added, done.raised, done.from.len()), (5, 0, 4), "{done:?}");
        let l = list(&s.0);
        for (id, percent) in [(1, 100), (2, 100), (3, 100), (5, 100), (6, 0), (7, 0), (14, 80), (15, 90), (16, 55), (40, 0)] {
            assert_eq!(item(&l, id).percent, percent, "{id}");
        }
        assert_eq!((item(&l, 2).unlocked_at, item(&l, 3).unlocked_at), (Some(1_797_494_400), Some(1_797_500_000)));
        assert!(!item(&l, 1).imported && item(&l, 2).imported);
        assert_eq!(std::fs::read_to_string(folder(&s.0).join(TEXT_FILE)).unwrap(), "1\t100\n2\t100\n3\t100\n5\t100\n14\t80\n15\t90\n16\t55\n");
        let again = import(&s.0, None, &local).unwrap();
        assert_eq!((again.added, again.raised, again.from.len()), (0, 0, 0));
    }

    #[test]
    fn should_take_the_file_or_the_folder_the_player_chooses() {
        let s = Scratch::new("ach-chosen");
        let (other, none) = (s.0.root.join("other"), s.0.root.join("none"));
        put(&other.join("data").join("2053159A").join(FILE), &ENGINES.replace("7952987A", "2053159A"));
        std::fs::create_dir_all(&none).unwrap();
        assert_eq!(import(&s.0, Some(&none), &none).unwrap_err(), "achievements_none");
        assert!(!folder(&s.0).exists());
        assert_eq!(import(&s.0, Some(&other), &none).unwrap().added, 2);
        put(&none.join("list.dat"), "20=100\n21:50%\nwords here\n");
        assert_eq!(import(&s.0, Some(&none.join("list.dat")), &none).unwrap().added, 2);
        assert_eq!((list(&s.0).unlocked, item(&list(&s.0), 21).percent), (2, 50));
    }

    #[test]
    fn should_unlock_the_last_one_with_all_the_others() {
        let s = Scratch::new("ach-all");
        let all: String = (1..=54).map(|id| format!("{id}\t100\n")).collect();
        put(&folder(&s.0).join(TEXT_FILE), &all);
        let l = list(&s.0);
        assert!(l.all_done && l.gamerscore == 1000 && item(&l, 1000).unlocked);
        import(&s.0, None, &s.0.root.join("nothing")).unwrap();
        assert!(folder(&s.0).join(FILE).is_file(), "the text file's numbers go to the engine's own");
        assert_eq!(std::fs::read_to_string(folder(&s.0).join(TEXT_FILE)).unwrap(), all, "the last one is not one of the game's");
    }

    #[test]
    fn should_start_over_with_a_copy_beside() {
        let s = Scratch::new("ach-reset");
        assert_eq!(reset(&s.0).unwrap(), Reset { copy: String::new(), cleared: 0 });
        put(&folder(&s.0).join(FILE), ENGINES);
        let first = reset(&s.0).unwrap();
        assert_eq!(first.cleared, 2);
        assert_eq!(std::fs::read_to_string(folder(&s.0).join(&first.copy)).unwrap(), ENGINES);
        assert_eq!(list(&s.0).unlocked, 0);
        assert_eq!(std::fs::read_to_string(folder(&s.0).join(TEXT_FILE)).unwrap(), "");
        // A file that cannot be read is not lost, nor written over by an import.
        put(&folder(&s.0).join(FILE), "{ not json");
        assert!(list(&s.0).broken);
        assert_eq!(import(&s.0, None, &s.0.root).unwrap_err(), "achievements_broken");
        let second = reset(&s.0).unwrap();
        assert!(second.copy != first.copy && !list(&s.0).broken);
        assert_eq!(std::fs::read_to_string(folder(&s.0).join(&second.copy)).unwrap(), "{ not json");
    }

    #[test]
    fn should_use_the_players_own_titles() {
        let s = Scratch::new("ach-own");
        put(
            &folder(&s.0).join(OWN_CATALOG),
            "\u{feff}# mine\nid\ttitle\tdescription\tgamerscore\ttier\thidden\tmax_value\n1\tBienvenida\tHola\t25\tSilver\tfalse\t1\n14\tAcrobacias\n2000\tOtro\t\t5\n",
        );
        let l = list(&s.0);
        let first = item(&l, 1);
        assert!(l.own_catalog);
        assert_eq!((first.title.as_str(), first.description.as_str(), first.gamerscore, first.tier, first.hidden), ("Bienvenida", "Hola", 25, Tier::Silver, false));
        assert_eq!((item(&l, 14).title.as_str(), item(&l, 14).max), ("Acrobacias", 250));
        assert_eq!((item(&l, 2000).gamerscore, l.items.last().unwrap().id), (5, 1000));
    }
}
