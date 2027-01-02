// SPDX-License-Identifier: GPL-3.0-or-later
//! The mods the launcher knows (`modlist.json`) and their switches.
//!
//! A mod comes from its author's own page, at one version whose SHA-256 is in the list: the launcher ships none. What
//! has no download a program may use is added by the player as a file. Either is unpacked beside the launcher's own
//! files first (`launcher\modlist\<id>`), and what is on is then laid in the two folders that mods load from: the
//! player's `mods`, and the engine's own folder for VISE and what it runs. A file of the player's is never written over.

use crate::home::{self, Home};
use crate::update;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Windows loads it for the engine from the engine's folder: how VISE starts, `SCUBA_NO_MODS` or not.
const PROXY: &str = "xinput1_4.dll";
const CODE: [&str; 4] = ["dll", "asi", "luau", "lua"];
const PROGRAMS: [&str; 2] = ["exe", "dll"];
/// What a package has beside the mod: papers, sources and installers.
const PAPERS: [&str; 13] = ["md", "pdf", "bat", "cmd", "ps1", "sh", "py", "cpp", "c", "h", "rs", "pdb", "exe"];
const PAPER_NAMES: [&str; 9] = ["readme", "license", "licence", "changelog", "notice", "install", "guide", "sha256sums", "third-party"];
const PAPER_FOLDERS: [&str; 10] = ["docs", "licenses", "source", "src", "installer", "_installer", "tools", "tests", "sdk", ".github"];
const MOST_FILES: usize = 4000;
const MOST_BYTES: u64 = 1 << 30;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Clash {
    pub id: String,
    /// For the player: what they get in each other's way with.
    pub why: String,
    /// They cannot be on together: turning one on turns the other off.
    #[serde(default)]
    pub off: bool,
}

/// What a mod answers to.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Key {
    /// On the keyboard; empty where there is none.
    pub key: String,
    /// On a controller, by an Xbox one's names.
    pub pad: String,
    pub does: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct File {
    pub url: String,
    pub size: u64,
    pub sha256: String,
    /// Where a file that is no ZIP goes: `mods/…` or `engine/…`.
    #[serde(default)]
    pub to: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Mod {
    pub id: String,
    pub name: String,
    pub section: String,
    pub by: String,
    pub about: String,
    /// "auto" (downloaded and set up), "file" (the player adds the download), "builtin" or "own" (its own installer).
    pub kind: String,
    pub page: String,
    /// It has no page of its own that is known: that one is the modlist's.
    #[serde(default)]
    pub listed: bool,
    /// There is no file yet that a player could simply download for it, or it was made for something else.
    #[serde(default)]
    pub rare: bool,
    /// For a player who never used a mod: what to do first.
    #[serde(default)]
    pub how: String,
    /// Its keys as they are after `edits` and `adds`.
    #[serde(default)]
    pub keys: Vec<Key>,
    /// Keys that Scuba uses itself and leaves to this mod while it is on.
    #[serde(default, skip_serializing)]
    takes: Vec<String>,
    #[serde(default)]
    pub version: String,
    /// Where loose `.asi` and `.dll` files go: "mods" or "vise".
    #[serde(default)]
    pub into: String,
    #[serde(default)]
    pub needs: Vec<String>,
    #[serde(default)]
    pub clashes: Vec<Clash>,
    #[serde(default)]
    pub nsfw: bool,
    #[serde(default)]
    pub note: String,
    /// What else of the list comes with it.
    #[serde(default)]
    pub also: String,
    /// It has a program of its own, which is kept.
    #[serde(default, skip_serializing)]
    programs: bool,
    /// Files and folders of the package that stay out.
    #[serde(default, skip_serializing)]
    skip: Vec<String>,
    /// Files and folders that go in the engine's folder itself.
    #[serde(default, skip_serializing)]
    roots: Vec<String>,
    /// Only these of the package, and where.
    #[serde(default, skip_serializing)]
    only: BTreeMap<String, String>,
    /// Another default in the mod's own files, by where they go: a key that Scuba, the game or another mod has already.
    #[serde(default, skip_serializing)]
    edits: BTreeMap<String, Vec<(String, String)>>,
    /// Settings files that the mod would else write itself at its first start.
    #[serde(default, skip_serializing)]
    adds: BTreeMap<String, String>,
    #[serde(default, skip_serializing)]
    pub files: Vec<File>,
    /// What it makes beside files and folders with its own name: `mods/…`, `engine/…`, or `local/…` for the user's
    /// `%LOCALAPPDATA%`. Goes when the mod is removed.
    #[serde(default, skip_serializing)]
    leaves: Vec<String>,
    /// What is the player's, or another mod's, inside its own folder: stays, as `leaves` names it.
    #[serde(default, skip_serializing)]
    spares: Vec<String>,
    /// For the player, before it is removed: what goes that they may not expect, and what stays.
    #[serde(default)]
    pub loses: String,
    #[serde(default)]
    pub stays: String,
    /// What the player has to do in the game before it is turned off, or they lose something.
    #[serde(default)]
    pub before_off: String,
    /// With Hyperdrive: "works" (its author or players say so), "no", or empty: not tried.
    #[serde(default, skip_serializing)]
    hyper: String,
    /// Why not, or what is different there.
    #[serde(default, skip_serializing)]
    hyper_why: String,
}

pub fn all() -> &'static [Mod] {
    static ALL: OnceLock<Vec<Mod>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("../modlist.json")).expect("modlist.json"))
}

fn find(id: &str) -> Result<&'static Mod, String> {
    all().iter().find(|m| m.id == id).ok_or_else(|| "mod_unknown".into())
}

// ---- what is kept ----

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
struct On {
    at: u64,
    /// The player turned it on themselves; else another mod needs it.
    asked: bool,
}

/// What a run said about one mod.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Said {
    /// "works", "failed" or "quiet" (no word of it).
    pub state: String,
    /// The window's `mw_<why>`, with what is filled in after a colon.
    pub why: String,
    /// The line of the log.
    pub line: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Run {
    pub at: u64,
    pub outcome: String,
    pub said: BTreeMap<String, Said>,
    /// After a crash: the mods turned on since the last run that ended well.
    pub suspects: Vec<String>,
}

/// SHA-256 by file, as it was laid.
type Laid = BTreeMap<String, String>;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Store {
    on: BTreeMap<String, On>,
    /// Why one could not be set up.
    errors: BTreeMap<String, String>,
    mods: Laid,
    engines: BTreeMap<String, Laid>,
    /// In Hyperdrive's folder, by its package.
    hyper: BTreeMap<String, Laid>,
    last: Option<Run>,
    /// When a run last ended well.
    good: u64,
}

/// What `launcher\modlist\<id>` has.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Staged {
    version: String,
    /// The player's own file, by its name.
    from: String,
    /// `mods/…` and `engine/…` with their SHA-256.
    files: BTreeMap<String, String>,
}

fn dir(home: &Home) -> PathBuf {
    home.launcher().join("modlist")
}
pub fn store_file(home: &Home) -> PathBuf {
    home.launcher().join("modlist.json")
}

fn load(home: &Home) -> Store {
    let path = store_file(home);
    let Ok(bytes) = std::fs::read(&path) else { return Store::default() };
    serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        let _ = std::fs::rename(&path, path.with_extension(format!("broken-{}.json", home::now())));
        Store::default()
    })
}

fn save(home: &Home, s: &Store) -> Result<(), String> {
    home::write_atomic(&store_file(home), &serde_json::to_vec_pretty(s).map_err(|e| e.to_string())?)
}

fn staged(home: &Home, id: &str) -> Option<Staged> {
    serde_json::from_slice(&std::fs::read(dir(home).join(id).join("staged.json")).ok()?).ok()
}

/// The names in the `mods` folder that are of the switches, not the player's own.
pub fn laid_mods(home: &Home) -> BTreeSet<String> {
    load(home).mods.into_keys().map(|n| n.to_lowercase()).collect()
}

// ---- what a package has ----

fn ext(path: &str) -> String {
    Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// A plain path below a folder, with `/`; `None` for one that could lead anywhere else.
fn plain(name: &str) -> Option<String> {
    let name = name.replace('\\', "/");
    let bad = |p: &str| {
        p.is_empty() || p == "." || p == ".." || p.ends_with('.') || p.ends_with(' ') || p.chars().any(|c| c.is_control() || "<>:\"|?*".contains(c)) || {
            let stem = p.split('.').next().unwrap_or_default().trim_end().to_uppercase();
            matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (stem.chars().count() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")))
        }
    };
    (!name.split('/').any(bad)).then_some(name)
}

/// `loose`: the package has folders for its files, so that one beside them is no part of the mod unless it is code.
fn paper(rel: &str, programs: bool, loose: bool) -> bool {
    let lower = rel.to_lowercase();
    let (e, parts) = (ext(&lower), lower.split('/').collect::<Vec<_>>());
    let (name, code) = (parts[parts.len() - 1], CODE.contains(&e.as_str()));
    if code || (programs && e == "exe") {
        return parts.len() > 1 && PAPER_FOLDERS.contains(&parts[0]);
    }
    let named = PAPER_NAMES.iter().any(|p| name.starts_with(p)) || name.contains("license") || name.contains("notice");
    (parts.len() > 1 && PAPER_FOLDERS.contains(&parts[0]))
        || PAPERS.contains(&e.as_str())
        || (parts.len() <= 2 && named && matches!(e.as_str(), "" | "txt"))
        || (parts.len() == 1 && loose)
}

/// Where each of a package's files goes (`mods/…` or `engine/…`), by its place in the package.
fn plan(m: &Mod, names: &[String]) -> Result<BTreeMap<usize, String>, String> {
    let mut clean: Vec<(usize, String)> = Vec::new();
    for (i, name) in names.iter().enumerate() {
        if name.ends_with(['/', '\\']) {
            continue;
        }
        clean.push((i, plain(name).ok_or("mod_path")?));
    }
    if !m.only.is_empty() {
        let out: BTreeMap<usize, String> = clean.iter().filter_map(|(i, n)| Some((*i, m.only.get(n)?.clone()))).collect();
        return if out.len() == m.only.len() { Ok(out) } else { Err("mod_empty".into()) };
    }
    // One folder around everything is the package's own name, unless it is where the files go.
    while let Some(top) = clean.first().and_then(|(_, n)| n.split_once('/')).map(|(t, _)| t.to_string()) {
        let known = ["mods", "plugins", "scripts", "car-screen"].iter().any(|k| top.eq_ignore_ascii_case(k));
        if known || !clean.iter().all(|(_, n)| n.starts_with(&format!("{top}/"))) {
            break;
        }
        for (_, n) in &mut clean {
            n.drain(..=top.len());
        }
    }
    let folders = clean.iter().any(|(_, n)| ["mods/", "plugins/", "scripts/"].iter().any(|k| n.to_lowercase().starts_with(k)));
    let mut out = BTreeMap::new();
    let mut taken = BTreeSet::new();
    for (i, name) in clean {
        let parts: Vec<&str> = name.split('/').collect();
        if parts.iter().any(|p| m.skip.iter().any(|s| s.eq_ignore_ascii_case(p))) {
            continue;
        }
        let at = |k: &str| parts.len() > 1 && parts[0].eq_ignore_ascii_case(k);
        let to = if m.roots.iter().any(|r| r.eq_ignore_ascii_case(parts[0])) || at("car-screen") {
            format!("engine/{name}")
        } else if at("plugins") || at("scripts") {
            format!("engine/{}/{}", parts[0].to_lowercase(), parts[1..].join("/"))
        } else if at("mods") {
            format!("mods/{}", parts[1..].join("/"))
        } else if parts.len() == 1 && matches!(ext(&name).as_str(), "luau" | "lua") {
            format!("engine/scripts/{name}")
        } else if m.into == "vise" {
            format!("engine/plugins/{name}")
        } else {
            format!("mods/{name}")
        };
        if paper(&name, m.programs, folders) && !m.roots.iter().any(|r| r.eq_ignore_ascii_case(parts[0])) {
            continue;
        }
        if !taken.insert(to.to_lowercase()) {
            return Err("mod_path".into());
        }
        out.insert(i, to);
    }
    if out.values().any(|to| CODE.contains(&ext(to).as_str())) || out.values().any(|to| to.contains("phone_kit/apps/")) { Ok(out) } else { Err("mod_empty".into()) }
}

fn unpack(m: &Mod, zip: &Path, part: &Path, files: &mut BTreeMap<String, String>) -> Result<(), String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(zip).map_err(|e| e.to_string())?).map_err(|_| "mod_zip")?;
    if z.len() > MOST_FILES {
        return Err("mod_zip".into());
    }
    let names: Vec<String> = (0..z.len()).map(|i| z.by_index(i).map(|f| f.name().to_string()).map_err(|_| "mod_zip".to_string())).collect::<Result<_, _>>()?;
    let mut left = MOST_BYTES;
    for (i, to) in plan(m, &names)? {
        let mut from = z.by_index(i).map_err(|_| "mod_zip")?;
        if from.is_symlink() {
            return Err("mod_path".into());
        }
        let path = part.join(&to);
        std::fs::create_dir_all(path.parent().ok_or("no folder")?).map_err(|e| e.to_string())?;
        let mut out = std::fs::File::create(&path).map_err(|e| e.to_string())?;
        let n = std::io::copy(&mut (&mut from).take(left + 1), &mut out).map_err(|_| "mod_zip")?;
        left = left.checked_sub(n).ok_or("mod_zip")?;
        drop(out);
        files.insert(to, update::sha256_file(&path)?);
    }
    Ok(())
}

/// The launcher's own defaults in the files as their author made them, whose SHA-256 was checked before. A text that is
/// not there is no small matter: the keys shown to the player would not be the mod's.
fn adapt(m: &Mod, part: &Path, files: &mut BTreeMap<String, String>) -> Result<(), String> {
    for (to, pairs) in &m.edits {
        let at = part.join(to);
        let mut text = std::fs::read_to_string(&at).map_err(|_| "mod_empty")?;
        for (from, new) in pairs {
            if !text.contains(from.as_str()) {
                return Err("mod_empty".into());
            }
            text = text.replace(from.as_str(), new);
        }
        std::fs::write(&at, text).map_err(|e| e.to_string())?;
        files.insert(to.clone(), update::sha256_file(&at)?);
    }
    for (to, text) in &m.adds {
        let at = part.join(to);
        std::fs::create_dir_all(at.parent().ok_or("no folder")?).map_err(|e| e.to_string())?;
        std::fs::write(&at, text).map_err(|e| e.to_string())?;
        files.insert(to.clone(), update::sha256_file(&at)?);
    }
    Ok(())
}

/// Puts a mod's checked files in its own folder, complete or not at all.
fn stage(home: &Home, m: &Mod, from: &[(PathBuf, String)], version: &str, own: &str) -> Result<(), String> {
    let (place, part) = (dir(home).join(&m.id), dir(home).join(format!("{}.part", m.id)));
    let _ = std::fs::remove_dir_all(&part);
    std::fs::create_dir_all(&part).map_err(|e| e.to_string())?;
    let done = (|| {
        let mut files = BTreeMap::new();
        for (path, to) in from {
            if to.is_empty() {
                unpack(m, path, &part, &mut files)?;
            } else {
                let to = plain(to).ok_or("mod_path")?;
                let at = part.join(&to);
                std::fs::create_dir_all(at.parent().ok_or("no folder")?).map_err(|e| e.to_string())?;
                std::fs::copy(path, &at).map_err(|e| e.to_string())?;
                files.insert(to, update::sha256_file(&at)?);
            }
        }
        adapt(m, &part, &mut files)?;
        let s = Staged { version: version.into(), from: own.into(), files };
        std::fs::write(part.join("staged.json"), serde_json::to_vec_pretty(&s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        if place.exists() {
            std::fs::remove_dir_all(&place).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&part, &place).map_err(|e| e.to_string())
    })();
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&part);
    }
    done
}

async fn fetch(home: &Home, m: &'static Mod, say: &(dyn Fn(&str, u64, u64) + Sync)) -> Result<(), String> {
    // The same version from before its build for Hyperdrive was in the list lacks that one.
    if staged(home, &m.id).is_some_and(|s| m.kind != "auto" || (s.version == m.version && own_build(m).all(|to| s.files.contains_key(to)))) {
        return Ok(());
    }
    if m.kind != "auto" {
        return Err("mod_file_needed".into());
    }
    let total = m.files.iter().map(|f| f.size).sum();
    let (mut before, mut got) = (0, Vec::new());
    for f in &m.files {
        let path = update::mod_file(home, &f.url, f.size, &f.sha256, &|done, _| say(&m.name, before + done, total)).await?;
        before += f.size;
        got.push((path, f.to.clone()));
    }
    let h = home.clone();
    tauri::async_runtime::spawn_blocking(move || {
        stage(&h, m, &got, &m.version, "")?;
        // The same package can be another mod's too: it is then downloaded again, which is rare and small.
        for (path, _) in &got {
            let _ = std::fs::remove_file(path);
        }
        Ok(())
    }).await.map_err(|e| e.to_string())?
}

// ---- the switches ----

/// A loader the player put in the folder themselves serves as well as ours.
fn there_already(home: &Home, s: &Store, id: &str) -> bool {
    id == "vicehook" && !s.on.contains_key(id) && !s.mods.contains_key("ViceHook.dll") && home.mods().join("ViceHook.dll").is_file()
}

/// What `m` asks for, with what its own files show where the player added them.
fn needs(home: &Home, m: &Mod) -> Vec<String> {
    let mut out = m.needs.clone();
    if m.kind == "file" {
        let files = staged(home, &m.id).unwrap_or_default().files;
        if files.keys().any(|f| f.starts_with("engine/")) && !out.iter().any(|n| n == "vise") {
            out.push("vise".into());
        }
        if files.keys().any(|f| f.starts_with("mods/") && ext(f) == "asi") && !out.iter().any(|n| n == "vicehook") {
            out.push("vicehook".into());
        }
    }
    out
}

/// `id` and all it needs, what is needed first.
fn with_needs(home: &Home, s: &Store, id: &str, out: &mut Vec<String>) {
    if out.iter().any(|o| o == id) {
        return;
    }
    let Ok(m) = find(id) else { return };
    for n in needs(home, m) {
        if !there_already(home, s, &n) {
            with_needs(home, s, &n, out);
        }
    }
    out.push(id.into());
}

/// What is on and needs `id`, directly or through another.
fn needed_by(home: &Home, s: &Store, id: &str) -> Vec<String> {
    s.on.keys().filter(|o| *o != id).filter(|o| {
        let mut all = Vec::new();
        with_needs(home, s, o, &mut all);
        all.iter().any(|a| a == id)
    }).cloned().collect()
}

/// What is on and cannot stay on with `wanted`.
fn gives_way(s: &Store, wanted: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in wanted.iter().filter_map(|w| find(w).ok()).flat_map(|m| &m.clashes) {
        if c.off && s.on.contains_key(&c.id) && !out.contains(&c.id) {
            out.push(c.id.clone());
        }
    }
    out
}

fn free() -> Result<(), String> {
    if crate::engine::busy() || !crate::engine::running_game().is_empty() { Err("running".into()) } else { Ok(()) }
}

/// Downloads a mod once more and puts its files back: for one that did not work. What it had stays if that fails.
pub async fn again(home: &Home, id: &str, say: &(dyn Fn(&str, u64, u64) + Sync)) -> Result<(), String> {
    free()?;
    let m = find(id)?;
    if m.kind != "auto" {
        return Err("mod_unknown".into());
    }
    let (place, old) = (dir(home).join(&m.id), dir(home).join(format!("{}.old", m.id)));
    let _ = std::fs::remove_dir_all(&old);
    if place.exists() {
        std::fs::rename(&place, &old).map_err(|e| e.to_string())?;
    }
    let got = fetch(home, m, say).await;
    if got.is_err() && old.exists() {
        let _ = std::fs::remove_dir_all(&place);
        std::fs::rename(&old, &place).map_err(|e| e.to_string())?;
    }
    got?;
    let _ = std::fs::remove_dir_all(&old);
    free()?;
    unlay_code(home, id)?;
    turn_on(home, id, say).await
}

/// Takes out a mod's laid programs, so that they are laid anew also where they are damaged. Settings stay.
fn unlay_code(home: &Home, id: &str) -> Result<(), String> {
    let s = load(home);
    let engine = chosen(home);
    for rel in staged(home, id).unwrap_or_default().files.keys().filter(|f| CODE.contains(&ext(f).as_str())) {
        let path = match (rel.split_once('/'), &engine) {
            (Some(("mods", r)), _) if s.mods.contains_key(r) => home.mods().join(r),
            (Some(("engine", r)), Some(tag)) if s.engines.get(tag).is_some_and(|l| l.contains_key(r)) => home.versions().join(tag).join(r),
            _ => continue,
        };
        if path.is_file() {
            std::fs::remove_file(&path).map_err(|_| format!("mod_copy:{rel}"))?;
        }
    }
    Ok(())
}

pub async fn turn_on(home: &Home, id: &str, say: &(dyn Fn(&str, u64, u64) + Sync)) -> Result<(), String> {
    free()?;
    let m = find(id)?;
    if !matches!(m.kind.as_str(), "auto" | "file") {
        return Err("mod_unknown".into());
    }
    if m.kind == "file" && staged(home, id).is_none() {
        return Err("mod_file_needed".into());
    }
    let mut wanted = Vec::new();
    with_needs(home, &load(home), id, &mut wanted);
    for w in &wanted {
        if let Err(e) = fetch(home, find(w)?, say).await {
            let e = if w == id { e } else if e == "cancelled" { e } else { format!("mod_need:{}", find(w)?.name) };
            if e != "cancelled" && e != "mod_file_needed" {
                let mut s = load(home);
                s.errors.insert(id.into(), e.clone());
                save(home, &s)?;
            }
            return Err(e);
        }
    }
    if home::Config::load(home).hyperdrive {
        let all: Vec<&str> = wanted.iter().map(String::as_str).collect();
        fetch_stand_in(home, &all, say).await?;
    }
    // The game may have been started while it downloaded.
    free()?;
    let mut s = load(home);
    for other in gives_way(&s, &wanted) {
        drop_mod(home, &mut s, &other);
    }
    write_guide(home, &s);
    for w in &wanted {
        s.errors.remove(w);
        let on = s.on.entry(w.clone()).or_insert_with(|| On { at: home::now(), asked: false });
        on.asked |= w == id;
        if let Some(last) = &mut s.last {
            last.said.remove(w);
        }
    }
    lay(home, &mut s, chosen(home).as_deref(), false);
    save(home, &s)?;
    Ok(())
}

/// Off, with what needs it and what only came along for it.
fn drop_mod(home: &Home, s: &mut Store, id: &str) {
    for other in needed_by(home, s, id) {
        s.on.remove(&other);
    }
    s.on.remove(id);
    s.errors.remove(id);
    // What only came along for it goes with it.
    while let Some(idle) = s.on.iter().find(|(k, on)| !on.asked && needed_by(home, s, k).is_empty()).map(|(k, _)| k.clone()) {
        s.on.remove(&idle);
    }
}

pub fn turn_off(home: &Home, id: &str) -> Result<(), String> {
    free()?;
    let mut s = load(home);
    drop_mod(home, &mut s, id);
    lay(home, &mut s, chosen(home).as_deref(), false);
    write_guide(home, &s);
    save(home, &s)
}

/// The player's own download of a mod that the launcher may not fetch by itself.
pub fn add_file(home: &Home, id: &str, path: &Path) -> Result<(), String> {
    free()?;
    let m = find(id)?;
    if m.kind != "file" {
        return Err("mod_unknown".into());
    }
    let name = path.file_name().ok_or("mod_kind")?.to_string_lossy().into_owned();
    let to = match ext(&name).as_str() {
        "zip" => String::new(),
        "luau" | "lua" => format!("engine/scripts/{name}"),
        "asi" | "dll" if m.into == "vise" => format!("engine/plugins/{name}"),
        "asi" | "dll" => format!("mods/{name}"),
        "rar" | "7z" => return Err("mod_rar".into()),
        _ => return Err("mod_kind".into()),
    };
    stage(home, m, &[(path.to_path_buf(), to)], "", &name)
}

/// Off, and all it put or made on this computer deleted: the download, its files in every engine's folder, its settings,
/// logs and data. What is the player's or another mod's stays, and so does a copy of the mod that the player put in by hand.
pub fn remove(home: &Home, id: &str) -> Result<(), String> {
    remove_with(home, id, std::env::var_os("LOCALAPPDATA").map(PathBuf::from).as_deref())
}

fn remove_with(home: &Home, id: &str, local: Option<&Path>) -> Result<(), String> {
    let m = find(id)?;
    turn_off(home, id)?;
    let mut s = load(home);
    let files: Vec<String> = staged(home, id).unwrap_or_default().files.into_keys().collect();
    // In lower case, as Windows compares them.
    let mut spare: BTreeSet<String> = m.spares.iter().map(|p| p.to_lowercase()).collect();
    for other in all().iter().filter(|o| o.id != m.id) {
        spare.extend(staged(home, &other.id).unwrap_or_default().files.into_keys().map(|f| f.to_lowercase()));
    }
    let mut left = Vec::new();
    let mut by_hand = false;
    remove_hyper(home, &mut s, m, &files, &spare, &mut left);
    let mut places = vec![("mods", home.mods(), None), ("mods", kept(home, "mods"), None), ("engine", kept(home, "engine"), None)];
    for e in std::fs::read_dir(home.versions()).into_iter().flatten().flatten().filter(|e| e.path().is_dir()) {
        places.push(("engine", e.path(), Some(e.file_name().to_string_lossy().into_owned())));
    }
    for (root, at, tag) in &places {
        let is_kept = at.starts_with(dir(home));
        let mut none = Laid::new();
        let laid = match tag {
            Some(tag) => s.engines.get_mut(tag).unwrap_or(&mut none),
            None if !is_kept => &mut s.mods,
            None => &mut none,
        };
        let mine: Vec<&str> = files.iter().filter(|f| !spare.contains(&f.to_lowercase())).filter_map(|f| f.strip_prefix(root)?.strip_prefix('/')).collect();
        for rel in &mine {
            if is_kept || laid.contains_key(*rel) {
                clear(at, rel, root, &spare, &mut left);
                if !at.join(rel).exists() {
                    laid.remove(*rel);
                }
            }
        }
        // Code of this mod that is still there, and not because it could not be deleted, was put there by the player.
        if mine.iter().any(|rel| CODE.contains(&ext(rel).as_str()) && !laid.contains_key(*rel) && at.join(rel).exists()) {
            by_hand = true;
            continue;
        }
        for rel in made(at, root, &mine, m) {
            clear(at, &rel, root, &spare, &mut left);
        }
    }
    if let Some(local) = local.filter(|l| l.is_absolute() && !by_hand) {
        for rel in m.leaves.iter().filter_map(|l| l.strip_prefix("local/")) {
            clear(local, rel, "local", &spare, &mut left);
        }
    }
    s.engines.retain(|_, laid| !laid.is_empty());
    if let Some(last) = &mut s.last {
        last.said.remove(id);
        last.suspects.retain(|o| o != id);
    }
    save(home, &s)?;
    // The download goes last: with it there, the button is too, for another try.
    if let Some(rel) = left.into_iter().next() {
        return Err(format!("mod_left:{rel}"));
    }
    for name in [m.id.clone(), format!("{}.old", m.id), format!("{}.part", m.id)] {
        let place = dir(home).join(name);
        if place.exists() {
            std::fs::remove_dir_all(place).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// What a mod made in one folder that mods load from: files named like its programs (`x.ini`, `x.log`), a folder of that
/// name, the data VISE keeps for its scripts, and what the list names.
fn made(at: &Path, root: &str, files: &[&str], m: &Mod) -> Vec<String> {
    let mut out: Vec<String> = m.leaves.iter().filter_map(|l| l.strip_prefix(root)?.strip_prefix('/')).map(String::from).collect();
    for rel in files.iter().filter(|f| CODE.contains(&ext(f).as_str())) {
        let (folder, name) = rel.rsplit_once('/').unwrap_or(("", rel));
        let stem = name.rsplit_once('.').map_or(name, |(s, _)| s).to_lowercase();
        // Only where a mod's program itself is loaded from; what is deeper is in its own folder or a shared one.
        if folder.contains('/') || (root == "mods" && !folder.is_empty()) {
            continue;
        }
        for e in std::fs::read_dir(at.join(folder)).into_iter().flatten().flatten() {
            let found = e.file_name().to_string_lossy().into_owned();
            let lower = found.to_lowercase();
            let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
            let its = if is_dir { lower == stem && (root == "mods" || folder == "plugins") } else { lower.strip_prefix(&stem).is_some_and(|r| r.starts_with('.')) && !CODE.contains(&ext(&lower).as_str()) };
            if its {
                out.push(if folder.is_empty() { found } else { format!("{folder}/{found}") });
            }
        }
    }
    for rel in files.iter().filter_map(|f| f.strip_prefix("scripts/")).filter(|f| matches!(ext(f).as_str(), "luau" | "lua")) {
        let first = rel.split('/').next().unwrap_or(rel);
        let stem = if first == rel { first.rsplit_once('.').map_or(first, |(s, _)| s) } else { first };
        out.push(format!("scripts/.data/{stem}.json"));
    }
    out
}

/// Deletes `rel` below `at`, a folder with all in it, but for what `spare` names as `<root>/<rel>`. A link is left alone,
/// so that nothing outside is reached. What could not be deleted goes in `left`.
fn clear(at: &Path, rel: &str, root: &str, spare: &BTreeSet<String>, left: &mut Vec<String>) {
    if spare.contains(&format!("{root}/{rel}").to_lowercase()) {
        return;
    }
    let path = at.join(rel);
    let Ok(what) = std::fs::symlink_metadata(&path) else { return };
    if what.is_dir() {
        for e in std::fs::read_dir(&path).into_iter().flatten().flatten() {
            clear(at, &format!("{rel}/{}", e.file_name().to_string_lossy()), root, spare, left);
        }
    } else if what.is_file() && std::fs::remove_file(&path).is_err() {
        left.push(rel.into());
        return;
    }
    // The folders it leaves empty.
    let mut up = if what.is_dir() { Some(path.as_path()) } else { path.parent() };
    while let Some(p) = up.filter(|p| *p != at && p.starts_with(at)) {
        if std::fs::remove_dir(p).is_err() {
            break;
        }
        up = p.parent();
    }
}

// ---- laying the files ----

fn chosen(home: &Home) -> Option<String> {
    crate::engine::chosen(home, &home::Config::load(home)).map(|i| i.tag)
}

fn kept(home: &Home, root: &str) -> PathBuf {
    dir(home).join("kept").join(root)
}

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to.parent().ok_or("no folder")?).map_err(|e| e.to_string())?;
    std::fs::copy(from, to).map(|_| ()).map_err(|e| e.to_string())
}

/// What a folder should have: by its place there, whose it is, its SHA-256 and where it lies in the mod's own folder.
type Want = BTreeMap<String, (String, String, String)>;

/// Brings one folder in line with what is on. A file changed since it was laid (settings, mostly) stays as it is, and
/// is set aside under `kept` when its mod goes. Returns what could not be done, by mod.
fn lay_in(home: &Home, root: &str, at: &Path, want: &Want, laid: &mut Laid) -> Vec<(String, String)> {
    let mut wrong = Vec::new();
    let wanted: BTreeSet<String> = want.keys().map(|k| k.to_lowercase()).collect();
    let gone: Vec<String> = laid.keys().filter(|k| !wanted.contains(&k.to_lowercase())).cloned().collect();
    for rel in gone {
        let path = at.join(&rel);
        let now = update::sha256_file(&path).ok();
        if now.is_some_and(|sha| sha != laid[&rel]) && copy(&path, &kept(home, root).join(&rel)).is_err() {
            continue;
        }
        if path.is_file() && std::fs::remove_file(&path).is_err() {
            continue;
        }
        laid.remove(&rel);
        // The folders it leaves empty.
        let mut up = path.parent();
        while let Some(p) = up.filter(|p| *p != at && p.starts_with(at)) {
            if std::fs::remove_dir(p).is_err() {
                break;
            }
            up = p.parent();
        }
    }
    for (rel, (id, sha, from)) in want {
        let path = at.join(rel);
        if path.exists() {
            let now = update::sha256_file(&path).unwrap_or_default();
            if now == *sha {
                if let Some(was) = laid.get_mut(rel) {
                    *was = now;
                }
                continue;
            }
            match laid.get(rel) {
                // Ours as it was laid, of another version.
                Some(was) if *was == now => {}
                Some(_) => continue,
                None if CODE.contains(&ext(rel).as_str()) => {
                    wrong.push((id.clone(), format!("mod_there:{rel}")));
                    continue;
                }
                None => continue,
            }
        }
        let own = kept(home, root).join(rel);
        let source = if !CODE.contains(&ext(rel).as_str()) && own.is_file() { own } else { dir(home).join(id).join(from) };
        match copy(&source, &path) {
            Ok(()) => drop(laid.insert(rel.clone(), sha.clone())),
            Err(e) => wrong.push((id.clone(), format!("mod_copy:{rel} ({e})"))),
        }
    }
    wrong
}

fn files_below(at: &Path, rel: &str, out: &mut Vec<String>) {
    for e in std::fs::read_dir(at.join(rel)).into_iter().flatten().flatten() {
        let name = format!("{rel}/{}", e.file_name().to_string_lossy());
        match e.file_type() {
            Ok(t) if t.is_dir() => files_below(at, &name, out),
            Ok(t) if t.is_file() && out.len() < MOST_FILES => out.push(name),
            _ => {}
        }
    }
}

/// The settings and data that the mods made in an engine's folder, copied out of it: the next engine has a folder of its own.
fn keep_settings(home: &Home, tag: &str, laid: &Laid) {
    let at = home.versions().join(tag);
    let mut found = vec!["vise.ini".to_string()];
    for top in ["plugins", "scripts", "car-screen"] {
        files_below(&at, top, &mut found);
    }
    for rel in found {
        let (path, e) = (at.join(&rel), ext(&rel));
        if CODE.contains(&e.as_str()) || PROGRAMS.contains(&e.as_str()) || e == "log" || std::fs::metadata(&path).map_or(true, |m| m.len() > 64 << 20) {
            continue;
        }
        let now = update::sha256_file(&path).unwrap_or_default();
        if laid.get(&rel) != Some(&now) {
            let to = kept(home, "engine").join(&rel);
            if update::sha256_file(&to).ok().as_deref() != Some(now.as_str()) {
                let _ = copy(&path, &to);
            }
        }
    }
}

fn lay(home: &Home, s: &mut Store, tag: Option<&str>, clean: bool) {
    let mut want: BTreeMap<&str, Want> = BTreeMap::from([("mods", Want::new()), ("engine", Want::new())]);
    let mut wrong = Vec::new();
    let mut taken: BTreeMap<String, String> = BTreeMap::new();
    for id in s.on.keys() {
        let Some(have) = staged(home, id) else {
            wrong.push((id.clone(), "mod_gone".to_string()));
            continue;
        };
        for (to, sha) in have.files {
            let Some((root, rel)) = to.split_once('/') else { continue };
            if let Some(other) = taken.insert(to.to_lowercase(), id.clone()) {
                if CODE.contains(&ext(rel).as_str()) {
                    wrong.push((id.clone(), format!("mod_both:{}", find(&other).map_or(other.clone(), |m| m.name.clone()))));
                }
                taken.insert(to.to_lowercase(), other);
                continue;
            }
            if let Some(w) = want.get_mut(root) {
                w.insert(rel.to_string(), (id.clone(), sha, to.clone()));
            }
        }
    }
    wrong.extend(lay_in(home, "mods", &home.mods(), &want["mods"], &mut s.mods));
    if let Some(tag) = tag.filter(|t| home.versions().join(t).is_dir()) {
        let at = home.versions().join(tag);
        let laid = s.engines.entry(tag.to_string()).or_default();
        wrong.extend(lay_in(home, "engine", &at, &want["engine"], laid));
        if s.on.contains_key("vise") {
            let mut own = Vec::new();
            files_below(&kept(home, "engine"), ".", &mut own);
            for rel in own {
                let rel = rel.trim_start_matches("./");
                if !at.join(rel).exists() {
                    let _ = copy(&kept(home, "engine").join(rel), &at.join(rel));
                }
            }
        }
        if clean && laid.contains_key(PROXY) && std::fs::remove_file(at.join(PROXY)).is_ok() {
            laid.remove(PROXY);
        }
    }
    s.engines.retain(|t, laid| !laid.is_empty() && home.versions().join(t).is_dir());
    s.errors.retain(|id, e| !s.on.contains_key(id) && !e.is_empty());
    s.errors.extend(wrong);
}

// ---- with Hyperdrive ----

/// What its folder's own settings are kept under.
const HYPER_KEPT: &str = "hyperdrive";
/// Runs there what was made for ViceHook too, with a `ViceHook.dll` of its own. Beside ViceHook itself it does not.
const STAND_IN: &str = "vise";

/// Whether a mod plays with Hyperdrive, "works", "untested" or "no", and what there is to say about it.
fn in_hyper(m: &Mod) -> (&'static str, String) {
    if !matches!(m.kind.as_str(), "auto" | "file") {
        return ("no", String::new());
    }
    if m.hyper == "no" {
        return ("no", m.hyper_why.clone());
    }
    if let Some(n) = m.needs.iter().filter_map(|n| find(n).ok()).find(|n| in_hyper(n).0 == "no") {
        return ("no", format!("It needs {}, which does not work there.", n.name));
    }
    (if m.hyper == "works" { "works" } else { "untested" }, m.hyper_why.clone())
}

/// The files of a build made for Hyperdrive, which takes the place of all its other files there.
fn own_build(m: &Mod) -> impl Iterator<Item = &String> {
    m.files.iter().map(|f| &f.to).filter(|to| to.starts_with("hyper/"))
}

/// Made for ViceHook, by the name it asks for, or for VISE, by what it exports: VISE runs it there.
fn for_vise(path: &Path) -> bool {
    let wide: Vec<u8> = "ViceHook.dll".encode_utf16().flat_map(u16::to_le_bytes).collect();
    std::fs::read(path).is_ok_and(|b| [b"ViceHook.dll".as_slice(), b"vise_plugin_", &wide].iter().any(|t| b.windows(t.len()).any(|w| w == *t)))
}

/// Where a mod's files go below the folder of Hyperdrive's program: `engine/…` as they are, `mods/…` in its `mods`, and with
/// VISE's plugins when VISE is what runs the mod there. From their place in the mod's own folder.
fn hyper_places(home: &Home, id: &str, files: &[String]) -> BTreeMap<String, String> {
    if id == "vicehook" {
        return BTreeMap::new();
    }
    if find(id).is_ok_and(|m| own_build(m).next().is_some()) {
        return files.iter().filter_map(|f| Some((f.clone(), f.strip_prefix("hyper/")?.to_string()))).collect();
    }
    let code: Vec<&String> = files.iter().filter(|f| f.starts_with("mods/") && f.matches('/').count() == 1 && CODE.contains(&ext(f).as_str())).collect();
    let plugin = !code.is_empty() && code.iter().all(|f| ext(f) == "asi" && for_vise(&dir(home).join(id).join(f)));
    files.iter().filter_map(|f| {
        let to = match f.split_once('/')? {
            ("engine", rel) => rel.to_string(),
            (_, rel) if plugin => format!("plugins/{rel}"),
            _ => f.clone(),
        };
        Some((f.clone(), to))
    }).collect()
}

fn hyper_files(home: &Home, id: &str) -> (Staged, BTreeMap<String, String>) {
    let have = staged(home, id).unwrap_or_default();
    let files: Vec<String> = have.files.keys().cloned().collect();
    let places = hyper_places(home, id, &files);
    (have, places)
}

/// VISE, where one of `ids` needs it with Hyperdrive and nothing brought it yet. It is not turned on for Scuba by that.
async fn fetch_stand_in(home: &Home, ids: &[&str], say: &(dyn Fn(&str, u64, u64) + Sync)) -> Result<(), String> {
    let s = load(home);
    let needed = ids.iter().filter_map(|id| find(id).ok()).any(|m| m.id != "vicehook" && in_hyper(m).0 != "no" && needs(home, m).iter().any(|n| n == "vicehook" || n == STAND_IN));
    if !needed || s.on.contains_key(STAND_IN) {
        return Ok(());
    }
    let m = find(STAND_IN)?;
    fetch(home, m, say).await.map_err(|e| if e == "cancelled" { e } else { format!("mod_need:{}", m.name) })
}

/// When Hyperdrive is turned on: what the mods that are on already need there.
pub async fn hyper_ready(home: &Home, say: &(dyn Fn(&str, u64, u64) + Sync)) -> Result<(), String> {
    let on: Vec<String> = load(home).on.into_keys().collect();
    for m in on.iter().filter_map(|id| find(id).ok()).filter(|m| own_build(m).next().is_some()) {
        fetch(home, m, say).await.map_err(|e| if e == "cancelled" { e } else { format!("mod_need:{}", m.name) })?;
    }
    fetch_stand_in(home, &on.iter().map(String::as_str).collect::<Vec<_>>(), say).await
}

/// Brings Hyperdrive's folder `bin` in line with what is on.
fn lay_hyper(home: &Home, s: &mut Store, bin: &Path, clean: bool) {
    let Some(tag) = bin.parent().and_then(Path::file_name).map(|t| t.to_string_lossy().into_owned()) else { return };
    let mut want = Want::new();
    let mut wrong = Vec::new();
    let mut ids: Vec<String> = s.on.keys().filter(|id| find(id).is_ok_and(|m| in_hyper(m).0 != "no")).cloned().collect();
    let hooked = |id: &String| find(id).is_ok_and(|m| m.id != "vicehook" && needs(home, m).iter().any(|n| n == "vicehook"));
    if ids.iter().any(hooked) && !ids.iter().any(|i| i == STAND_IN) {
        if staged(home, STAND_IN).is_some() {
            ids.insert(0, STAND_IN.into());
        } else {
            wrong.extend(ids.iter().filter(|i| hooked(i)).map(|i| (i.clone(), "mod_need:VISE".to_string())));
            ids.retain(|i| !hooked(i));
        }
    }
    let mut taken = BTreeSet::new();
    for id in ids.iter().filter(|_| !clean) {
        let (have, places) = hyper_files(home, id);
        for (from, to) in places {
            // Two mods with the same file: the first has it, as in Scuba's own folders.
            if taken.insert(to.to_lowercase()) {
                want.insert(to, (id.clone(), have.files[&from].clone(), from));
            }
        }
    }
    s.hyper.retain(|t, _| *t == tag);
    let laid = s.hyper.entry(tag).or_default();
    wrong.extend(lay_in(home, HYPER_KEPT, bin, &want, laid));
    s.errors.retain(|id, e| !s.on.contains_key(id) && !e.is_empty());
    s.errors.extend(wrong);
}

/// Before a start of Hyperdrive, whose program is in `bin`.
pub fn before_hyper(home: &Home, bin: &Path, clean: bool) {
    let mut s = load(home);
    if s.on.is_empty() && s.hyper.is_empty() {
        return;
    }
    lay_hyper(home, &mut s, bin, clean);
    let _ = save(home, &s);
}

/// After it: which mods loaded there.
pub fn after_hyper(home: &Home, bin: &Path, outcome: &str, since: std::time::SystemTime, clean: bool) {
    let mut s = load(home);
    if s.on.is_empty() || clean {
        return;
    }
    let (loader, vise) = (log_of(&bin.join("mods.log"), since), log_of(&bin.join("vise.log"), since));
    let logs = Logs { engine: "", vicehook: "", vise: &vise, hyper: &loader };
    let mut said = BTreeMap::new();
    for id in s.on.keys().filter(|id| *id != "vicehook" && !s.errors.contains_key(*id) && find(id).is_ok_and(|m| in_hyper(m).0 != "no")) {
        let files: Vec<String> = hyper_files(home, id).1.into_values().filter(|f| CODE.contains(&ext(f).as_str())).collect();
        let mut one = judge(&files, &logs);
        if one.state == "quiet" && vise.is_empty() && !files.is_empty() && files.iter().all(|f| !f.starts_with("mods/")) {
            one = Said { state: "failed".into(), why: "vise".into(), line: String::new() };
        }
        said.insert(id.clone(), one);
    }
    finish(&mut s, outcome, said);
    let _ = save(home, &s);
}

/// Everything of a mod that is being removed out of Hyperdrive's folder, and the settings kept for it.
fn remove_hyper(home: &Home, s: &mut Store, m: &Mod, files: &[String], spare: &BTreeSet<String>, left: &mut Vec<String>) {
    let places = hyper_places(home, &m.id, files);
    // The same names as in Scuba's folders, one folder further down.
    let mut spare: BTreeSet<String> = spare.iter().filter_map(|f| f.strip_prefix("engine/").map(|r| format!("hyper/{r}"))).collect();
    for other in all().iter().filter(|o| o.id != m.id) {
        spare.extend(hyper_files(home, &other.id).1.into_values().map(|f| format!("hyper/{}", f.to_lowercase())));
    }
    let mut at = vec![(kept(home, HYPER_KEPT), None)];
    at.extend(s.hyper.keys().map(|tag| (home.root.join("hyperdrive").join(tag).join("bin"), Some(tag.clone()))));
    for (at, tag) in at {
        let mut mine = Vec::new();
        for to in places.values().filter(|f| !spare.contains(&format!("hyper/{}", f.to_lowercase()))) {
            let laid = tag.as_ref().and_then(|t| s.hyper.get_mut(t));
            if laid.as_ref().is_none_or(|l| l.contains_key(to)) {
                clear(&at, to, "hyper", &spare, left);
                if let Some(laid) = laid.filter(|_| !at.join(to).exists()) {
                    laid.remove(to);
                }
            }
            mine.push(to.as_str());
        }
        let (plain, moved): (Vec<&str>, Vec<&str>) = mine.iter().partition(|f| !f.starts_with("mods/"));
        let inner: Vec<&str> = moved.iter().filter_map(|f| f.strip_prefix("mods/")).collect();
        let more = made(&at, "engine", &plain, m).into_iter().chain(made(&at.join("mods"), "mods", &inner, m).into_iter().map(|f| format!("mods/{f}")));
        for rel in more {
            clear(&at, &rel, "hyper", &spare, left);
        }
    }
}

// ---- the guide in the game ----

/// What the engine shows the first time a mod is on, and under "Mod controls" in its menu. Its form: the engine's
/// `settings/menu/guide.rs`.
pub fn guide_file(home: &Home) -> PathBuf {
    dir(home).join("guide.txt")
}
/// The mods it has shown, one id a line: the engine adds to it.
fn seen_file(home: &Home) -> PathBuf {
    dir(home).join("guide-seen.txt")
}

fn guide(s: &Store) -> String {
    let one = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::from("scuba-mod-guide 1\n");
    // What the player turned on comes before what it brought along.
    let mut on: Vec<(&Mod, &On)> = s.on.iter().filter(|(id, _)| !s.errors.contains_key(*id)).filter_map(|(id, on)| Some((find(id).ok()?, on))).collect();
    on.sort_by_key(|(_, on)| (!on.asked, on.at));
    // A loader that only came along has nothing to tell.
    for (m, _) in on.into_iter().filter(|(m, on)| on.asked || !m.keys.is_empty()) {
        out += &format!("mod {}\nname {}\nabout {}\n", m.id, one(&m.name), one(&m.about));
        let how = if m.how.is_empty() { "The launcher does not know its controls. Its page lists them: open Mods in the launcher and press \"Mod page\"." } else { &m.how };
        out += &format!("how {}\n", one(how));
        for k in &m.keys {
            out += &format!("key {}\t{}\t{}\n", one(&k.key), one(&k.pad), one(&k.does));
        }
        if !m.note.is_empty() && m.kind == "auto" {
            out += &format!("note {}\n", one(&m.note));
        }
        for k in &m.takes {
            out += &format!("takes {k}\n");
        }
    }
    out
}

/// One that was off in between is shown again.
fn write_guide(home: &Home, s: &Store) {
    let seen = std::fs::read_to_string(seen_file(home)).unwrap_or_default();
    let still: String = seen.lines().filter(|id| s.on.contains_key(*id)).map(|id| format!("{id}\n")).collect();
    if still != seen {
        let _ = home::write_atomic(&seen_file(home), still.as_bytes());
    }
    if let Err(e) = std::fs::create_dir_all(dir(home)).map_err(|e| e.to_string()).and_then(|()| home::write_atomic(&guide_file(home), guide(s).as_bytes())) {
        eprintln!("mod guide: {e}");
    }
}

/// Before a start: the files of what is on in the folders of this engine. `clean`: a run without mods. A mod that cannot
/// be laid is no reason not to play: the page says which.
pub fn before(home: &Home, tag: &str, clean: bool) {
    let mut s = load(home);
    if s.on.is_empty() && s.mods.is_empty() && s.engines.is_empty() {
        return;
    }
    lay(home, &mut s, Some(tag), clean);
    write_guide(home, &s);
    let _ = save(home, &s);
}

// ---- what a run said ----

/// The reason in a loader's line: Windows' error number, or else the line speaks for itself.
fn reason(line: &str) -> String {
    let lower = line.to_lowercase();
    let n: String = ["windows error ", "error code ", "error=", "os error "].iter().find_map(|k| lower.split_once(k)).map(|(_, rest)| rest.chars().take_while(char::is_ascii_digit).collect()).unwrap_or_default();
    match n.as_str() {
        "126" | "127" | "193" | "225" | "1114" => format!("win_{n}"),
        "" if lower.contains(".luau") => "script".into(),
        "" => "log".into(),
        n => format!("win:{n}"),
    }
}

/// Whether `line` names the file, and not one whose name only ends or begins with it.
fn names(line: &str, file: &str) -> bool {
    line.match_indices(file).any(|(i, _)| {
        let edge = |c: Option<char>| !c.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-');
        edge(line[..i].chars().next_back()) && edge(line[i + file.len()..].chars().next())
    })
}

struct Logs<'a> {
    engine: &'a str,
    vicehook: &'a str,
    vise: &'a str,
    /// Of the loader that Hyperdrive has.
    hyper: &'a str,
}

/// What the logs of a run say about a mod with these files.
fn judge(files: &[String], logs: &Logs) -> Said {
    let lines: Vec<(u8, &str, String)> = [(0, logs.engine), (1, logs.vicehook), (2, logs.vise), (3, logs.hyper)].into_iter().flat_map(|(k, t)| t.lines().map(move |l| (k, l, l.to_lowercase()))).collect();
    let (mut works, mut scripts) = (false, false);
    for rel in files {
        let (name, e) = (rel.rsplit('/').next().unwrap_or(rel).to_lowercase(), ext(rel));
        let stem = name.trim_end_matches(&format!(".{e}")).to_string();
        let code = e == "dll" || e == "asi";
        // A module is named by its path below `lib`.
        let script = matches!(e.as_str(), "luau" | "lua").then(|| rel.to_lowercase().split_once("scripts/").map(|(_, r)| r.to_string()).unwrap_or(name.clone()));
        scripts |= script.is_some();
        for (kind, line, lower) in &lines {
            let failed = match kind {
                0 if code => lower.contains(&format!("mod {stem} did not load")),
                1 if code => names(lower, &name) && ["did not load", "not loaded", "is set aside", "is left out of this start", "faulted"].iter().any(|w| lower.contains(w)),
                2 if code => names(lower, &name) && (lower.contains("[error]") || lower.contains("not loaded")),
                3 if code => lower.starts_with(&format!("{name}: not loaded")),
                2 => script.as_ref().is_some_and(|s| names(lower, s)) && (lower.contains("[error]") || lower.contains("not loaded")),
                _ => false,
            };
            if failed {
                let short: String = line.trim().chars().take(400).collect();
                return Said { state: "failed".into(), why: reason(line), line: short };
            }
            works |= match kind {
                0 if code => lower.contains(&format!("mod {stem} loaded")),
                1 if code => names(lower, &name) && lower.contains(" loaded"),
                3 if code => *lower == format!("{name}: loaded"),
                2 if code => names(lower, &name) && (lower.contains("loaded plugin") || lower.contains("loaded plain")),
                _ => false,
            };
        }
    }
    // VISE names a script only when it fails: without a word of it, it runs once what runs the scripts does.
    let runs = scripts && logs.vise.to_lowercase().contains("loaded plugin 'vise-luau.asi'");
    Said { state: if works || runs { "works" } else { "quiet" }.into(), ..Said::default() }
}

/// A log of this run: one written since it began. Its end is read when it is long.
fn log_of(path: &Path, since: std::time::SystemTime) -> String {
    use std::io::{Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else { return String::new() };
    let Ok(meta) = f.metadata() else { return String::new() };
    if meta.modified().map_or(true, |t| t < since) {
        return String::new();
    }
    // The loaders speak at the beginning, a script fails at any time.
    let (most, mut bytes) = (8u64 << 20, Vec::new());
    let _ = (&mut f).take(most).read_to_end(&mut bytes);
    if meta.len() > most * 2 {
        let _ = f.seek(SeekFrom::End(-(most as i64)));
        bytes.push(b'\n');
    }
    let _ = f.take(most).read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}

/// After a run: which mods loaded and which did not, and the mods' settings out of the engine's folder.
pub fn after(home: &Home, tag: &str, log: &Path, outcome: &str, since: std::time::SystemTime, clean: bool) {
    let mut s = load(home);
    if s.on.is_empty() {
        return;
    }
    if let Some(laid) = s.engines.get(tag) {
        keep_settings(home, tag, laid);
    }
    // Without mods it says nothing about them.
    if clean {
        return;
    }
    let (engine, vicehook, vise) = (log_of(log, since), log_of(&home.mods().join("ViceHook.log"), since), log_of(&home.versions().join(tag).join("vise.log"), since));
    let logs = Logs { engine: &engine, vicehook: &vicehook, vise: &vise, hyper: "" };
    let mut said = BTreeMap::new();
    for id in s.on.keys() {
        let files: Vec<String> = staged(home, id).unwrap_or_default().files.into_keys().filter(|f| CODE.contains(&ext(f).as_str())).collect();
        let mut one = judge(&files, &logs);
        // Its own loader never started: that is why.
        if one.state == "quiet" && vise.is_empty() && !files.is_empty() && files.iter().all(|f| f.starts_with("engine/")) {
            one = Said { state: "failed".into(), why: "vise".into(), line: String::new() };
        }
        said.insert(id.clone(), one);
    }
    finish(&mut s, outcome, said);
    let _ = save(home, &s);
}

fn finish(s: &mut Store, outcome: &str, said: BTreeMap<String, Said>) {
    let mut run = Run { at: home::now(), outcome: outcome.into(), said, ..Run::default() };
    if matches!(outcome, "crash" | "gpu" | "error") {
        run.suspects = s.on.iter().filter(|(_, on)| on.at > s.good).map(|(id, _)| id.clone()).collect();
    } else if outcome == "clean" {
        s.good = home::now();
    }
    s.last = Some(run);
}

// ---- for the window ----

#[derive(Serialize)]
pub struct Row {
    #[serde(flatten)]
    what: &'static Mod,
    size: u64,
    on: bool,
    asked: bool,
    /// Its files are here.
    ready: bool,
    /// The name of the player's own file.
    from: String,
    /// What is on and needs it, by name.
    needed_by: Vec<String>,
    /// What turning it on brings along, by name.
    brings: Vec<String>,
    /// What turning it on turns off, by name.
    replaces: Vec<String>,
    /// Why it could not be set up: a code of the window.
    error: String,
    said: Option<Said>,
    /// With Hyperdrive: "works", "untested" or "no", and what there is to say about it.
    hyper: &'static str,
    hyper_why: String,
}

#[derive(Serialize)]
pub struct View {
    mods: Vec<Row>,
    last: Option<Run>,
}

pub fn view(home: &Home) -> View {
    let s = load(home);
    let name = |id: &String| find(id).map_or(id.clone(), |m| m.name.clone());
    let mods = all().iter().map(|m| {
        let have = staged(home, &m.id);
        let mut all = Vec::new();
        with_needs(home, &s, &m.id, &mut all);
        let (hyper, hyper_why) = in_hyper(m);
        Row {
            hyper,
            hyper_why,
            what: m,
            size: m.files.iter().map(|f| f.size).sum(),
            on: s.on.contains_key(&m.id),
            asked: s.on.get(&m.id).is_some_and(|o| o.asked),
            ready: have.is_some(),
            from: have.map(|h| h.from).unwrap_or_default(),
            needed_by: if s.on.contains_key(&m.id) { needed_by(home, &s, &m.id).iter().map(name).collect() } else { Vec::new() },
            brings: all.iter().filter(|a| **a != m.id && !s.on.contains_key(*a)).map(name).collect(),
            replaces: if s.on.contains_key(&m.id) { Vec::new() } else {
                let first = gives_way(&s, &all);
                let more: Vec<String> = first.iter().flat_map(|o| needed_by(home, &s, o)).filter(|o| !first.contains(o)).collect::<BTreeSet<_>>().into_iter().collect();
                first.iter().chain(&more).map(name).collect()
            },
            error: s.errors.get(&m.id).cloned().unwrap_or_default(),
            said: s.last.as_ref().and_then(|l| l.said.get(&m.id)).filter(|_| s.on.contains_key(&m.id)).cloned(),
        }
    }).collect();
    View { mods, last: s.last }
}

/// Where the songs for Custom Radio go, in the engine that is chosen.
pub fn radio_music(home: &Home) -> Option<PathBuf> {
    Some(home.versions().join(chosen(home)?).join("plugins/gta6-custom-radio/music")).filter(|at| at.parent().is_some_and(Path::is_dir))
}

/// A mod's own page, and no other address.
pub fn page(id: &str) -> Result<&'static str, String> {
    find(id).map(|m| m.page.as_str()).and_then(|p| if p.starts_with("https://") { Ok(p) } else { Err("no_link".into()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;

    fn put(path: PathBuf, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    fn read(path: PathBuf) -> String {
        std::fs::read_to_string(path).unwrap_or_default()
    }
    /// A mod as if it had been downloaded.
    fn have(home: &Home, id: &str, files: &[(&str, &str)]) {
        let src = home.root.join("src");
        let from: Vec<_> = files.iter().enumerate().map(|(i, (to, text))| {
            put(src.join(format!("{id}{i}")), text);
            (src.join(format!("{id}{i}")), to.to_string())
        }).collect();
        let m = find(id).unwrap();
        let mut from = from;
        for (i, (to, pairs)) in m.edits.iter().filter(|(to, _)| !files.iter().any(|(f, _)| f == to)).enumerate() {
            put(src.join(format!("{id}-edit{i}")), &pairs.iter().map(|(text, _)| format!("{text}\n")).collect::<String>());
            from.push((src.join(format!("{id}-edit{i}")), to.clone()));
        }
        stage(home, m, &from, &m.version, "").unwrap();
    }
    fn on(home: &Home, id: &str) -> Result<(), String> {
        tauri::async_runtime::block_on(turn_on(home, id, &|_, _, _| {}))
    }

    #[test]
    fn setting_up_again_mends_a_damaged_program_and_keeps_the_settings() {
        let s = Scratch::new("modlist-again");
        have(&s.0, "vicehook", &[("mods/ViceHook.dll", "good"), ("mods/vicehook.ini", "a=1")]);
        on(&s.0, "vicehook").unwrap();
        put(s.0.mods().join("ViceHook.dll"), "broken");
        put(s.0.mods().join("vicehook.ini"), "a=2");
        on(&s.0, "vicehook").unwrap();
        assert_eq!(std::fs::read_to_string(s.0.mods().join("ViceHook.dll")).unwrap(), "broken");
        unlay_code(&s.0, "vicehook").unwrap();
        on(&s.0, "vicehook").unwrap();
        assert_eq!(std::fs::read_to_string(s.0.mods().join("ViceHook.dll")).unwrap(), "good");
        assert_eq!(std::fs::read_to_string(s.0.mods().join("vicehook.ini")).unwrap(), "a=2");
    }

    #[test]
    fn removing_a_mod_takes_all_of_it_and_nothing_else() {
        let s = Scratch::new("modlist-remove");
        let h = &s.0;
        let local = h.root.join("local");
        have(h, "vise", &[("engine/xinput1_4.dll", "proxy"), ("engine/vise.ini", "default")]);
        have(h, "car-screen", &[("engine/plugins/car_screen.asi", "x"), ("engine/car-screen/index.html", "x")]);
        have(h, "mirror-styles", &[("engine/plugins/mirror.asi", "x"), ("engine/scripts/mirror_tracker.luau", "x")]);
        std::fs::create_dir_all(h.versions().join("v1")).unwrap();
        std::fs::create_dir_all(h.versions().join("v2")).unwrap();
        on(h, "car-screen").unwrap();
        on(h, "mirror-styles").unwrap();
        before(h, "v1", false);
        before(h, "v2", false);
        let gone = ["plugins/car_screen.ini", "plugins/car_screen.log", "plugins/car-screen.json", "car-screen/skins/mine.png"];
        let stays = ["plugins/mirror.log", "plugins/car_screen_notes.txt", "scripts/.data/mirror_tracker.json", "data/engine.bin"];
        for v in ["v1", "v2"] {
            for f in gone.iter().chain(&stays) {
                put(h.versions().join(v).join(f), "made");
            }
            put(h.versions().join(v).join("plugins/car_screen.txt"), "changed");
        }
        after(h, "v2", Path::new("none"), "clean", std::time::SystemTime::now(), false);
        put(h.mods().join("car_screen_other.ini"), "the player's");
        put(local.join("Glass car screen/login"), "x");
        put(local.join("Other/file"), "x");
        remove_with(h, "car-screen", Some(&local)).unwrap();
        for v in ["v1", "v2"] {
            let at = h.versions().join(v);
            for f in gone.iter().chain(&["plugins/car_screen.asi", "plugins/car_screen.txt", "car-screen"]) {
                assert!(!at.join(f).exists() && !kept(h, "engine").join(f).exists(), "{v}/{f}");
            }
            for f in stays.iter().chain(&["plugins/mirror.asi", "xinput1_4.dll"]) {
                assert!(at.join(f).is_file(), "{v}/{f}");
            }
        }
        assert!(h.mods().join("car_screen_other.ini").is_file() && local.join("Other/file").is_file() && !local.join("Glass car screen").exists());
        assert!(staged(h, "car-screen").is_none() && staged(h, "mirror-styles").is_some() && load(h).on.contains_key("mirror-styles"));
        remove_with(h, "mirror-styles", Some(&local)).unwrap();
        assert!(!h.versions().join("v2/scripts/.data/mirror_tracker.json").exists() && !kept(h, "engine").join("scripts/.data/mirror_tracker.json").exists());
    }

    #[test]
    fn removing_a_mod_spares_music_addons_and_a_copy_put_in_by_hand() {
        let s = Scratch::new("modlist-spare");
        let h = &s.0;
        let local = h.root.join("local");
        have(h, "vise", &[("engine/xinput1_4.dll", "proxy")]);
        have(h, "vicehook", &[("mods/ViceHook.dll", "x")]);
        have(h, "custom-radio", &[("engine/plugins/gta6-custom-radio.asi", "x"), ("engine/plugins/gta6-custom-radio/fonts/a.ttf", "x"), ("engine/plugins/gta6-custom-radio/music/put your music here.txt", "x")]);
        have(h, "kerosene", &[("mods/Kerosene.asi", "x"), ("mods/Kerosene/items.txt", "x")]);
        have(h, "bigger-wallet", &[("mods/BiggerWallet.asi", "x")]);
        std::fs::create_dir_all(h.versions().join("v1")).unwrap();
        on(h, "custom-radio").unwrap();
        on(h, "bigger-wallet").unwrap();
        before(h, "v1", false);
        let radio = h.versions().join("v1/plugins/gta6-custom-radio");
        put(radio.join("music/song.mp3"), "x");
        put(radio.join("radio.ini"), "x");
        put(h.mods().join("Kerosene/settings.ini"), "x");
        put(h.mods().join("Kerosene/addons/biggerwallet/limit.txt"), "x");
        put(h.mods().join("Kerosene/addons/other/a.txt"), "x");
        put(local.join("ViceHook/save-backups/a.sav"), "x");
        remove_with(h, "custom-radio", Some(&local)).unwrap();
        assert!(radio.join("music/song.mp3").is_file() && !radio.join("radio.ini").exists() && !radio.join("fonts").exists());
        remove_with(h, "kerosene", Some(&local)).unwrap();
        assert!(!load(h).on.contains_key("bigger-wallet"), "it needs Kerosene");
        assert!(!h.mods().join("Kerosene/settings.ini").exists() && h.mods().join("Kerosene/addons/biggerwallet/limit.txt").is_file());
        remove_with(h, "bigger-wallet", Some(&local)).unwrap();
        assert!(!h.mods().join("Kerosene/addons/biggerwallet").exists() && h.mods().join("Kerosene/addons/other/a.txt").is_file());
        remove_with(h, "vicehook", Some(&local)).unwrap();
        assert!(!h.mods().join("ViceHook.dll").exists() && local.join("ViceHook/save-backups/a.sav").is_file());

        have(h, "focusloot", &[("mods/FocusLoot.asi", "ours")]);
        put(h.mods().join("FocusLoot.asi"), "theirs");
        put(h.mods().join("FocusLoot.ini"), "theirs");
        remove_with(h, "focusloot", Some(&local)).unwrap();
        assert!(h.mods().join("FocusLoot.asi").is_file() && h.mods().join("FocusLoot.ini").is_file() && staged(h, "focusloot").is_none());
    }

    #[test]
    fn what_a_mod_leaves_is_named_safely() {
        for m in all() {
            for p in m.leaves.iter().chain(&m.spares) {
                let (root, rel) = p.split_once('/').unwrap();
                assert!(["mods", "engine", "local"].contains(&root) && plain(rel).as_deref() == Some(rel), "{}: {p}", m.id);
                // The player's saves, boats and accounts are in these.
                assert!(!["local/ViceHook", "local/ViceX", "local/PersonalVessel", "local/RIPAdvisor"].iter().any(|k| p.starts_with(k)), "{}: {p}", m.id);
            }
        }
    }

    #[test]
    fn the_list_is_whole() {
        let ids: BTreeSet<&str> = all().iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids.len(), all().len());
        for m in all() {
            assert!(plain(&m.id).is_some() && !m.id.contains('/') && !m.about.is_empty() && !m.section.is_empty(), "{}", m.id);
            assert!(m.page.starts_with("https://"), "{} has a page", m.id);
            assert!(m.kind != "auto" || !m.how.is_empty(), "{} says how to begin", m.id);
            assert!(m.keys.iter().all(|k| !k.does.is_empty() && !(k.key.is_empty() && k.pad.is_empty())), "{}", m.id);
            assert!(m.kind == "auto" || (m.edits.is_empty() && m.adds.is_empty()), "{}: the player's own file stays as it is", m.id);
            assert!(m.needs.iter().all(|n| ids.contains(n.as_str()) && *n != m.id), "{}", m.id);
            for c in &m.clashes {
                let back = all().iter().find(|o| o.id == c.id).unwrap_or_else(|| panic!("{}", c.id));
                assert!(c.id != m.id && !c.why.is_empty() && back.clashes.iter().any(|b| b.id == m.id && b.off == c.off && b.why == c.why), "{} and {}", m.id, c.id);
            }
            let mut with = vec![m];
            let mut i = 0;
            while i < with.len() {
                with.extend(with[i].needs.iter().map(|n| find(n).unwrap()).collect::<Vec<_>>());
                i += 1;
            }
            assert!(with.iter().all(|a| with.iter().all(|b| !a.clashes.iter().any(|c| c.off && c.id == b.id))), "{} needs two that cannot be on together", m.id);
            assert_eq!(m.kind == "auto", !m.files.is_empty(), "{}", m.id);
            assert!(matches!(m.kind.as_str(), "auto" | "file") || !m.note.is_empty(), "{} says why it has no switch", m.id);
            for f in &m.files {
                let host = reqwest::Url::parse(&f.url).unwrap().host_str().unwrap().to_string();
                assert!(f.url.starts_with("https://") && ["github.com", "raw.githubusercontent.com", "gitlab.com"].contains(&host.as_str()), "{}", f.url);
                assert!(f.size > 0 && f.sha256.len() == 64 && (f.to.is_empty() == f.url.ends_with(".zip")), "{}", f.url);
                assert!(f.to.is_empty() || (plain(&f.to).is_some() && ["mods/", "engine/", "hyper/"].iter().any(|r| f.to.starts_with(r))), "{}", f.to);
            }
        }
    }

    /// `SCUBA_TEST_MODS`: a folder with the real downloads by their names. Shows where each goes.
    #[test]
    #[ignore = "needs the mods' own files"]
    fn the_real_packages_are_laid_out() {
        let from = PathBuf::from(std::env::var_os("SCUBA_TEST_MODS").unwrap());
        let s = Scratch::new("modlist-real");
        let mut seen: BTreeMap<String, String> = BTreeMap::new();
        for m in all().iter().filter(|m| m.kind == "auto") {
            let got: Vec<_> = m.files.iter().map(|f| {
                let name = f.url.rsplit('/').next().unwrap();
                let path = [from.join(name), from.join(f.to.trim_start_matches("engine/"))].into_iter().find(|p| p.is_file()).unwrap_or_else(|| panic!("{name}"));
                assert_eq!(update::sha256_file(&path).unwrap(), f.sha256, "{name}");
                (path, f.to.clone())
            }).collect();
            stage(&s.0, m, &got, &m.version, "").unwrap_or_else(|e| panic!("{}: {e}", m.id));
            println!("== {}", m.id);
            for to in staged(&s.0, &m.id).unwrap().files.keys() {
                println!("   {to}");
                if let Some(other) = seen.insert(to.to_lowercase(), m.id.clone()) {
                    println!("   !! also of {other}");
                }
            }
        }
    }

    /// The keys of Scuba itself (README), and those that two mods share without a warning.
    #[test]
    fn no_mod_takes_a_key_of_scubas_or_of_another_mod() {
        let scubas = ["F2", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "Ctrl + F12"];
        // A key that only counts in the mod's own menu, on the map, at a place or while something is held is no shortcut.
        let own = ["Enter", "Arrows", "Backspace", "Go back", "Choose"];
        let mut of: BTreeMap<&str, Vec<&Mod>> = BTreeMap::new();
        for m in all() {
            for k in &m.keys {
                assert!(!scubas.contains(&k.key.as_str()) || m.takes.contains(&k.key), "{}: {}", m.id, k.key);
                if !own.iter().any(|o| k.key.contains(o) || k.does.contains(o)) && !k.key.is_empty() {
                    of.entry(&k.key).or_default().push(m);
                }
            }
        }
        for (key, with) in of {
            for a in &with {
                for b in with.iter().filter(|b| b.id != a.id) {
                    let needs = a.needs.contains(&b.id) || b.needs.contains(&a.id);
                    assert!(needs || a.clashes.iter().any(|c| c.id == b.id), "{} and {}: {key}", a.id, b.id);
                }
            }
        }
    }

    #[test]
    fn a_mods_own_file_gets_the_launchers_keys_and_the_game_a_guide() {
        let s = Scratch::new("modlist-guide");
        let h = &s.0;
        have(h, "vise", &[("engine/xinput1_4.dll", "v")]);
        have(h, "car-screen", &[("engine/plugins/a.asi", "a"), ("engine/plugins/car_screen.txt", "# toggle = F2, PAD_LB+PAD_RB\r\n")]);
        assert_eq!(read(dir(h).join("car-screen/engine/plugins/car_screen.txt")), "toggle = Y, PAD_LB+PAD_RB\r\n");
        let src = h.root.join("other.txt");
        put(src.clone(), "nothing of it");
        assert_eq!(stage(h, find("car-screen").unwrap(), &[(src, "engine/plugins/car_screen.txt".into())], "1", ""), Err("mod_empty".into()), "another version's file");
        on(h, "car-screen").unwrap();
        before(h, "none", false);
        let text = read(guide_file(h));
        assert!(text.starts_with("scuba-mod-guide 1\nmod car-screen\nname Glass Car Screen\n") && text.contains("\nkey Y\tLB + RB\t") && text.contains("\nmod vise\n"), "{text}");
        put(seen_file(h), "car-screen\nvise\n");
        before(h, "none", false);
        assert_eq!(read(seen_file(h)), "car-screen\nvise\n");
        turn_off(h, "car-screen").unwrap();
        assert_eq!((read(seen_file(h)).as_str(), read(guide_file(h)).contains("mod ")), ("", false), "on again is new again");
    }

    #[test]
    fn a_download_only_goes_on_to_githubs_own_store() {
        let u = |s: &str| reqwest::Url::parse(s).unwrap();
        let (from, store) = (u("https://github.com/a/b/releases/download/v1/c.zip"), "https://release-assets.githubusercontent.com/github-production-release-asset/1/2?x=y");
        assert!(update::mod_redirect(&[from.clone()], &u(store)));
        for to in ["https://example.com/github-production-release-asset/1", "http://release-assets.githubusercontent.com/github-production-release-asset/1", "https://release-assets.githubusercontent.com/other"] {
            assert!(!update::mod_redirect(&[from.clone()], &u(to)), "{to}");
        }
        assert!(!update::mod_redirect(&[u("https://gitlab.com/a")], &u(store)));
    }

    #[test]
    fn a_package_goes_where_its_folders_say() {
        let m = |into: &str| Mod { into: into.into(), ..find("honest-races").unwrap().clone() };
        let to = |m: &Mod, names: &[&str]| plan(m, &names.iter().map(|n| n.to_string()).collect::<Vec<_>>()).map(|p| p.into_values().collect::<Vec<_>>());
        assert_eq!(to(&m("vise"), &["A-1.0\\plugins\\a.asi", "A-1.0\\plugins\\a.ini", "A-1.0\\README.md", "A-1.0\\source\\a.cpp", "A-1.0\\Install.cmd", "A-1.0\\Scripts\\lib\\b.luau", "A-1.0\\mod.json"]).unwrap(), ["engine/plugins/a.asi", "engine/plugins/a.ini", "engine/scripts/lib/b.luau"]);
        assert_eq!(to(&m("mods"), &["x.asi", "x.ini", "lang/en.ini", "LICENSE", "one.luau"]).unwrap(), ["mods/x.asi", "mods/x.ini", "mods/lang/en.ini", "engine/scripts/one.luau"]);
        for bad in ["../x.dll", "plugins/../../x.dll", "C:/x.dll", "/x.dll", "plugins/con.dll", "plugins/x.dll ", "a//b.dll"] {
            assert_eq!(to(&m("mods"), &[bad]), Err("mod_path".into()), "{bad}");
        }
        assert_eq!(to(&m("mods"), &["plugins/a.asi", "Plugins/A.asi"]), Err("mod_path".into()), "two files in one place");
        assert_eq!(to(&m("mods"), &["readme.txt", "setup.exe"]), Err("mod_empty".into()));
    }

    #[test]
    fn a_switch_brings_what_it_needs_and_takes_it_away_again() {
        let s = Scratch::new("modlist-switch");
        let h = &s.0;
        have(h, "vicehook", &[("mods/ViceHook.dll", "hook")]);
        have(h, "kerosene", &[("mods/Kerosene.asi", "k"), ("mods/Kerosene/k.ini", "default")]);
        have(h, "bigger-wallet", &[("mods/BiggerWallet.asi", "b")]);
        have(h, "focusloot", &[("mods/FocusLoot.asi", "f")]);
        put(h.mods().join("Own.asi"), "the player's");
        on(h, "bigger-wallet").unwrap();
        assert!(["ViceHook.dll", "Kerosene.asi", "BiggerWallet.asi"].iter().all(|n| h.mods().join(n).is_file()));
        assert_eq!(crate::mods::state(h).own, ["Own.asi"]);
        on(h, "focusloot").unwrap();
        put(h.mods().join("Kerosene/k.ini"), "changed");
        turn_off(h, "bigger-wallet").unwrap();
        assert!(!h.mods().join("Kerosene.asi").exists() && !h.mods().join("Kerosene").exists(), "no one needs it any more");
        assert!(h.mods().join("ViceHook.dll").is_file(), "FocusLoot needs it");
        on(h, "kerosene").unwrap();
        assert_eq!(read(h.mods().join("Kerosene/k.ini")), "changed", "its settings come back");
        turn_off(h, "vicehook").unwrap();
        assert!(load(h).on.is_empty() && load(h).mods.is_empty(), "what needs it goes with it");
        assert_eq!(read(h.mods().join("Own.asi")), "the player's");
    }

    #[test]
    fn a_mod_that_cannot_stay_gives_way() {
        let s = Scratch::new("modlist-clash");
        let h = &s.0;
        for (id, file) in [("vicehook", "mods/ViceHook.dll"), ("kerosene", "mods/Kerosene.asi"), ("bigger-wallet", "mods/BiggerWallet.asi"), ("vicex", "mods/vicex.dll"), ("focusloot", "mods/FocusLoot.asi"), ("x3gps", "mods/x3GPS.dll"), ("custom-radio", "engine/plugins/radio.asi"), ("vise", "engine/xinput1_4.dll")] {
            have(h, id, &[(file, id)]);
        }
        let is = || load(h).on.into_keys().collect::<Vec<_>>();
        on(h, "focusloot").unwrap();
        on(h, "bigger-wallet").unwrap();
        let row = |id: &str| view(h).mods.into_iter().find(|r| r.what.id == id).unwrap().replaces;
        assert_eq!(row("vicex"), ["Kerosene", "Bigger Wallet"]);
        on(h, "vicex").unwrap();
        assert_eq!(is(), ["focusloot", "vicehook", "vicex"], "with what needs it, and nothing else");
        assert!(!h.mods().join("Kerosene.asi").exists() && h.mods().join("vicex.dll").is_file());
        // The other way round, through what a mod needs.
        assert_eq!(row("bigger-wallet"), ["ViceX"]);
        on(h, "bigger-wallet").unwrap();
        assert_eq!(is(), ["bigger-wallet", "focusloot", "kerosene", "vicehook"]);
        // The same key is only a warning.
        on(h, "x3gps").unwrap();
        on(h, "custom-radio").unwrap();
        assert!(["x3gps", "custom-radio", "focusloot"].iter().all(|id| load(h).on.contains_key(*id)));
    }

    #[test]
    fn a_file_of_the_players_is_never_written_over() {
        let s = Scratch::new("modlist-own");
        let h = &s.0;
        have(h, "vicehook", &[("mods/ViceHook.dll", "ours")]);
        have(h, "focusloot", &[("mods/FocusLoot.asi", "ours")]);
        put(h.mods().join("ViceHook.dll"), "theirs");
        put(h.mods().join("FocusLoot.asi"), "theirs");
        on(h, "focusloot").unwrap();
        assert!(!load(h).on.contains_key("vicehook"), "the player's own serves");
        assert_eq!((read(h.mods().join("FocusLoot.asi")), load(h).errors["focusloot"].as_str()), ("theirs".into(), "mod_there:FocusLoot.asi"));
        turn_off(h, "focusloot").unwrap();
        assert_eq!((read(h.mods().join("FocusLoot.asi")), read(h.mods().join("ViceHook.dll")), load(h).errors.len()), ("theirs".into(), "theirs".into(), 0));
    }

    #[test]
    fn the_engines_folder_has_them_again_after_an_update() {
        let s = Scratch::new("modlist-engine");
        let h = &s.0;
        have(h, "vise", &[("engine/xinput1_4.dll", "proxy"), ("engine/vise.ini", "default")]);
        have(h, "no-star-glare", &[("engine/scripts/no_star_glare.luau", "x")]);
        on(h, "no-star-glare").unwrap();
        let (a, b) = (h.versions().join("v1"), h.versions().join("v2"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        before(h, "v1", false);
        assert!(a.join(PROXY).is_file() && a.join("scripts/no_star_glare.luau").is_file());
        put(a.join("vise.ini"), "mine");
        put(a.join("scripts/.data/glare.json"), "{}");
        after(h, "v1", Path::new("none"), "clean", std::time::SystemTime::now(), false);
        before(h, "v2", false);
        assert_eq!((read(b.join("vise.ini")), read(b.join("scripts/.data/glare.json"))), ("mine".into(), "{}".into()));
        before(h, "v2", true);
        assert!(!b.join(PROXY).exists() && b.join("vise.ini").is_file(), "a run without mods has no loader");
        before(h, "v2", false);
        assert!(b.join(PROXY).is_file());
        put(b.join("other.txt"), "the engine's");
        turn_off(h, "no-star-glare").unwrap();
        before(h, "v2", false);
        assert!(!b.join(PROXY).exists() && !b.join("scripts/no_star_glare.luau").exists() && b.join("other.txt").is_file());
    }

    #[test]
    fn the_logs_say_which_mod_failed() {
        let f = |files: &[&str], engine: &str, vicehook: &str, vise: &str| {
            let s = judge(&files.iter().map(|f| f.to_string()).collect::<Vec<_>>(), &Logs { engine, vicehook, vise, hyper: "" });
            (s.state, s.why)
        };
        let is = |state: &str, why: &str| (state.to_string(), why.to_string());
        assert_eq!(f(&["mods/x3GPS.dll"], "Mod x3GPS loaded (C:\\m\\x3GPS.dll).", "", ""), is("works", ""));
        assert_eq!(f(&["mods/x3GPS.dll"], "Mod x3GPS did not load (Windows error 126): running without it.", "", ""), is("failed", "win_126"));
        assert_eq!(f(&["mods/FocusLoot.asi"], "", "[10:00:00.000] plugin FocusLoot.asi did not load (Windows error 5)", ""), is("failed", "win:5"));
        assert_eq!(f(&["mods/Loot.asi"], "", "[10:00:00.000] plugin FocusLoot.asi did not load (Windows error 5)", ""), is("quiet", ""), "another mod's line");
        assert_eq!(f(&["mods/A.asi"], "", "[1] plugin A.asi loaded\n[2] plugin A.asi its ViceHookOnLoad faulted (0xC0000005)", ""), is("failed", "log"));
        let runs = "[INFO] loaded plugin 'vise-luau.asi'\n";
        assert_eq!(f(&["engine/scripts/a.luau"], "", "", runs), is("works", ""));
        assert_eq!(f(&["engine/scripts/a.luau"], "", "", &format!("{runs}[ERROR] scripts/a.luau:12: attempt to index nil")), is("failed", "script"));
        assert_eq!(f(&["engine/scripts/a.luau"], "", "", &format!("{runs}[ERROR] scripts/aa.luau:12: attempt to index nil")), is("works", ""));
        assert_eq!(f(&["engine/plugins/b.asi"], "", "", "[INFO] loaded plugin 'b.asi'"), is("works", ""));
        assert_eq!(f(&["engine/plugins/b.asi"], "", "", "[WARN] flat plugin 'b.asi' not loaded: too old"), is("failed", "log"));
    }

    #[test]
    fn hyperdrive_gets_the_mods_that_play_there() {
        let s = Scratch::new("modlist-hyper");
        let h = &s.0;
        let bin = h.root.join("hyperdrive/hyperdrive-1/bin");
        put(bin.join("mods/worldsmith.dll"), "theirs");
        have(h, "vise", &[("engine/xinput1_4.dll", "proxy"), ("engine/vise.ini", "default"), ("engine/ViceHook.dll", "v")]);
        have(h, "vicehook", &[("mods/ViceHook.dll", "itself")]);
        have(h, "bike-trunk", &[("mods/BikeOutfitTrunk.asi", "exports vise_plugin_init"), ("mods/BikeOutfitTrunk.ini", "a=1")]);
        have(h, "focusloot", &[("mods/FocusLoot.asi", "V\0i\0c\0e\0H\0o\0o\0k\0.\0d\0l\0l\0")]);
        have(h, "x3gps", &[("mods/x3GPS.dll", "ViceHook.dll")]);
        have(h, "kerosene", &[("mods/Kerosene.asi", "ViceHook.dll")]);
        for id in ["bike-trunk", "focusloot", "x3gps", "kerosene"] {
            on(h, id).unwrap();
        }
        before_hyper(h, &bin, false);
        // VISE takes ViceHook's place, though it is off for Scuba.
        assert!(!load(h).on.contains_key("vise") && read(bin.join("xinput1_4.dll")) == "proxy" && read(bin.join("ViceHook.dll")) == "v");
        assert!(bin.join("plugins/BikeOutfitTrunk.asi").is_file() && bin.join("plugins/FocusLoot.asi").is_file() && bin.join("mods/x3GPS.dll").is_file());
        assert!(!bin.join("mods/ViceHook.dll").exists() && bin.join("plugins/Kerosene.asi").is_file() && bin.join("plugins/Kerosene/settings.ini").is_file() && !bin.join("mods/Kerosene.asi").exists());
        // Without mods, then with them again: the settings are as the player left them.
        put(bin.join("plugins/BikeOutfitTrunk.ini"), "a=2");
        before_hyper(h, &bin, true);
        assert!(!bin.join("xinput1_4.dll").exists() && !bin.join("mods/x3GPS.dll").exists() && read(bin.join("mods/worldsmith.dll")) == "theirs");
        before_hyper(h, &bin, false);
        assert_eq!(read(bin.join("plugins/BikeOutfitTrunk.ini")), "a=2");
        // What the run said.
        let began = std::time::SystemTime::now() - std::time::Duration::from_secs(5);
        put(bin.join("mods.log"), "cnf-loader 0.3.6\nworldsmith.dll: loaded\nx3GPS.dll: not loaded: The specified module could not be found. (os error 126)\n");
        put(bin.join("vise.log"), "[INFO] loaded plugin 'BikeOutfitTrunk.asi'\n");
        after_hyper(h, &bin, "clean", began, false);
        let said = load(h).last.unwrap().said;
        assert_eq!((said["x3gps"].state.as_str(), said["x3gps"].why.as_str(), said["bike-trunk"].state.as_str()), ("failed", "win_126", "works"));
        assert!(!said.contains_key("vicehook"));
        // Removed, it is gone there too, and nothing else is.
        put(bin.join("plugins/BikeOutfitTrunk.log"), "made");
        remove_with(h, "bike-trunk", None).unwrap();
        assert!(["asi", "ini", "log"].iter().all(|e| !bin.join(format!("plugins/BikeOutfitTrunk.{e}")).exists()) && !kept(h, HYPER_KEPT).join("plugins/BikeOutfitTrunk.ini").exists());
        assert!(bin.join("mods/x3GPS.dll").is_file() && bin.join("mods/worldsmith.dll").is_file());
        // VISE only came along for these.
        turn_off(h, "focusloot").unwrap();
        turn_off(h, "kerosene").unwrap();
        before_hyper(h, &bin, false);
        assert!(!bin.join("xinput1_4.dll").exists());
    }

    #[test]
    fn a_build_made_for_hyperdrive_plays_there_and_nowhere_else() {
        let s = Scratch::new("modlist-hyper-build");
        let h = &s.0;
        let bin = h.root.join("hyperdrive/hyperdrive-1/bin");
        std::fs::create_dir_all(h.versions().join("v1")).unwrap();
        have(h, "vise", &[("engine/xinput1_4.dll", "proxy")]);
        have(h, "vicehook", &[("mods/ViceHook.dll", "itself")]);
        have(h, "dynamic-weather", &[("mods/DynamicWeatherSeasons.asi", "ViceHook.dll"), ("hyper/plugins/DynamicWeatherSeasons.asi", "theirs")]);
        on(h, "dynamic-weather").unwrap();
        before(h, "v1", false);
        assert!(read(h.mods().join("DynamicWeatherSeasons.asi")) == "ViceHook.dll" && !h.versions().join("v1/plugins/DynamicWeatherSeasons.asi").exists());
        before_hyper(h, &bin, false);
        assert!(read(bin.join("plugins/DynamicWeatherSeasons.asi")) == "theirs" && !bin.join("mods/DynamicWeatherSeasons.asi").exists());
        put(bin.join("plugins/DynamicWeatherSeasons.ini"), "made");
        remove_with(h, "dynamic-weather", None).unwrap();
        assert!(["asi", "ini"].iter().all(|e| !bin.join(format!("plugins/DynamicWeatherSeasons.{e}")).exists()) && !h.mods().join("DynamicWeatherSeasons.asi").exists());
    }

    #[test]
    fn what_needs_a_mod_that_hyperdrive_cannot_play_is_not_played_either() {
        let is = |id: &str| in_hyper(find(id).unwrap()).0;
        assert_eq!([is("doctor-doom"), is("dynamic-weather"), is("first-person")], ["untested", "works", "no"]);
        assert_eq!([is("vironman"), is("car-screen"), is("kerosene"), is("bigger-wallet"), is("reshade")], ["works", "untested", "untested", "untested", "no"]);
        for m in all() {
            assert!(["", "works", "no"].contains(&m.hyper.as_str()) && (m.hyper != "no" || !m.hyper_why.is_empty()), "{}", m.id);
        }
    }

    #[test]
    fn a_crash_names_what_is_new_since_the_last_good_run() {
        let s = Scratch::new("modlist-crash");
        let h = &s.0;
        have(h, "x3gps", &[("mods/x3GPS.dll", "x")]);
        have(h, "x3inferno", &[("mods/x3Inferno.dll", "x")]);
        on(h, "x3gps").unwrap();
        let mut st = load(h);
        st.good = home::now() + 10;
        save(h, &st).unwrap();
        on(h, "x3inferno").unwrap();
        st = load(h);
        st.on.get_mut("x3inferno").unwrap().at = home::now() + 20;
        save(h, &st).unwrap();
        let log = h.root.join("run.log");
        let began = std::time::SystemTime::now() - std::time::Duration::from_secs(5);
        put(log.clone(), "Mod x3GPS loaded (p).\nMod x3Inferno loaded (p).\n");
        after(h, "v1", &log, "crash", began, false);
        let last = load(h).last.unwrap();
        assert_eq!((last.suspects, last.said["x3gps"].state.as_str()), (vec!["x3inferno".to_string()], "works"));
    }

    #[test]
    fn the_players_own_download_is_taken() {
        let s = Scratch::new("modlist-add");
        let h = &s.0;
        assert_eq!(on(h, "lights-out"), Err("mod_file_needed".into()));
        for (name, e) in [("a.rar", "mod_rar"), ("a.txt", "mod_kind")] {
            assert_eq!(add_file(h, "lights-out", Path::new(name)), Err(e.into()));
        }
        have(h, "vicehook", &[("mods/ViceHook.dll", "hook")]);
        let file = h.root.join("LightsOut.asi");
        put(file.clone(), "x");
        add_file(h, "lights-out", &file).unwrap();
        on(h, "lights-out").unwrap();
        assert!(h.mods().join("LightsOut.asi").is_file() && h.mods().join("ViceHook.dll").is_file());
        remove_with(h, "lights-out", None).unwrap();
        assert!(staged(h, "lights-out").is_none() && !h.mods().join("LightsOut.asi").exists() && file.is_file());
    }
}
