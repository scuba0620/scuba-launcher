// SPDX-License-Identifier: GPL-3.0-or-later
//! Scuba Hyperdrive: another engine for the same game, by another developer, that the player can switch to. It is closed
//! source and no part of Scuba's own: its files come as a package (`scripts/package-hyperdrive.py`), with DLSS 5 and
//! WorldSmith in it, whose size and SHA-256 are fixed in this program (`hyper-release.json`). They go below
//! `ScubaPrivate2\hyperdrive\<tag>`. A copy of that engine that the player has elsewhere is never touched, but both
//! read the same settings and saved games, in the engine's own folder ([`DATA`]).
//!
//! The saved games go over by themselves ([`settle`]) before each start of either engine: see [`plan`].

use crate::engine::{Extra, Progress};
use crate::home::{self, Config, Home, GAME_EXE};
use crate::saves::{self, Places};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The program and the folder in `%LOCALAPPDATA%` as that engine names them.
pub const PROGRAM: &str = "cnf.exe";
const DATA: &str = "cnf";
const LOGS: &str = "CNF_LOG_DIR";
/// ReShade, which loads the DLSS 5 add-on.
const DLSS5: &str = "dxgi.dll";
const WORLDSMITH: &str = "mods/worldsmith.dll";
/// What a start cannot do without.
const NEEDED: &[&str] = &[PROGRAM, "shaders.bin"];
/// Unpacked, and the package while it is unpacked (GB).
const SPACE_GB: u64 = 4;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Package {
    pub tag: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

/// The package this launcher came out with; none while none is published.
pub fn package() -> Option<Package> {
    serde_json::from_str::<Package>(include_str!("../hyper-release.json")).ok().filter(|p| {
        let numbered = p.tag.strip_prefix("hyperdrive-").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        numbered && p.size > 0 && p.sha256.len() == 64 && p.url.starts_with(&format!("{}{}/", crate::update::RELEASES, p.tag))
    })
}

#[derive(Serialize, Debug, Clone, Default)]
pub struct View {
    /// There is a package to get, or one is here.
    pub offered: bool,
    pub installed: bool,
    pub size: u64,
    /// Saved games that could not be read the last time: they stayed as they were on both sides.
    pub skipped: Vec<String>,
}

pub fn view(home: &Home) -> View {
    let package = package();
    let installed = installed(home).is_some();
    View { offered: installed || package.is_some(), installed, size: package.map_or(0, |p| p.size), skipped: State::load(home).map(|s| s.skipped).unwrap_or_default() }
}

// ---- its files ----

fn root(home: &Home) -> PathBuf {
    home.root.join("hyperdrive")
}

pub fn logs(home: &Home) -> PathBuf {
    root(home).join("logs")
}

fn whole(dir: &Path) -> bool {
    NEEDED.iter().all(|f| dir.join("bin").join(f).is_file())
}

/// The folder of the package to play: this launcher's, else the newest one that is here.
fn installed(home: &Home) -> Option<PathBuf> {
    let own = package().map(|p| root(home).join(p.tag)).filter(|d| whole(d));
    own.or_else(|| saves::subdirs(&root(home)).into_iter().rev().find(|d| !saves::name_of(d).ends_with(".part") && whole(d)))
}

/// Downloads and unpacks this launcher's package, unless it is here.
pub async fn get(home: &Home, say: &(dyn Fn(u64, u64) + Sync)) -> Result<(), String> {
    let Some(p) = package() else {
        return if installed(home).is_some() { Ok(()) } else { Err("hyper_none".into()) };
    };
    if whole(&root(home).join(&p.tag)) {
        return Ok(());
    }
    if crate::gpu::free_gb(&home.root).is_some_and(|free| free < SPACE_GB) {
        return Err("hyper_space".into());
    }
    let zip = crate::update::mod_file(home, &p.url, p.size, &p.sha256, say).await?;
    let home = home.clone();
    tauri::async_runtime::spawn_blocking(move || {
        place(&home, &p.tag, &zip)?;
        let _ = std::fs::remove_file(zip);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The package's files, whole before they get their name; those of an earlier package go then.
fn place(home: &Home, tag: &str, zip: &Path) -> Result<(), String> {
    let to = root(home).join(tag);
    let part = root(home).join(format!("{tag}.part"));
    for old in [&part, &to] {
        if old.exists() {
            std::fs::remove_dir_all(old).map_err(|e| e.to_string())?;
        }
    }
    let done = crate::update::unpack(zip, &part).and_then(|()| if whole(&part) { Ok(()) } else { Err("hyper_broken".to_string()) });
    if let Err(why) = done.and_then(|()| std::fs::rename(&part, &to).map_err(|e| e.to_string())) {
        let _ = std::fs::remove_dir_all(&part);
        return Err(if why == "not_engine" { "hyper_broken".into() } else { why });
    }
    for old in saves::subdirs(&root(home)).iter().filter(|d| **d != to && saves::name_of(d) != "logs") {
        let _ = std::fs::remove_dir_all(old);
    }
    Ok(())
}

/// Takes its program files away again. Hyperdrive's settings and saved games stay.
pub fn remove(home: &Home) -> Result<(), String> {
    for dir in saves::subdirs(&root(home)) {
        std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// A file that Hyperdrive loads by its name, under that name or set aside.
fn switch(bin: &Path, file: &str, on: bool) -> Result<(), String> {
    let (used, aside) = (bin.join(file), bin.join(format!("{file}.off")));
    let (from, to) = if on { (&aside, &used) } else { (&used, &aside) };
    if !from.is_file() {
        return Ok(());
    }
    if to.is_file() {
        std::fs::remove_file(to).map_err(|e| e.to_string())?;
    }
    std::fs::rename(from, to).map_err(|e| e.to_string())
}

/// Plays until the game closes. Blocking. `keep`: whose saved games go on where both have new ones.
pub fn play(home: &Home, cfg: &Config, extra: &Extra, keep: Option<Side>, say: &dyn Fn(Progress)) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let _busy = crate::engine::Busy::take()?;
    if crate::engine::running_game() == "scuba" {
        return Err("running".into());
    }
    if !cfg.game_ok() {
        return Err("no_game".into());
    }
    let bin = installed(home).ok_or("hyper_missing")?.join("bin");
    settle(home, keep, true)?;
    // The gentle start leaves out everything that is not Hyperdrive itself.
    switch(&bin, DLSS5, cfg.hyper_dlss5 && !extra.safe)?;
    let clean = extra.safe || extra.clean;
    switch(&bin, WORLDSMITH, cfg.hyper_worldsmith && !clean)?;
    crate::modlist::before_hyper(home, &bin, clean);
    let began = std::time::SystemTime::now();
    let logs = logs(home);
    std::fs::create_dir_all(&logs).map_err(|e| e.to_string())?;
    let mut child = std::process::Command::new(bin.join(PROGRAM))
        .arg(Path::new(&cfg.game_dir).join(GAME_EXE))
        .current_dir(&bin)
        .env(LOGS, logs)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(crate::engine::CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("{PROGRAM}: {e}"))?;
    say(Progress { state: "running", ..Progress::default() });
    let code = child.wait().map_err(|e| e.to_string())?.code().unwrap_or(-1) as u32;
    let outcome = crate::engine::outcome(code, false);
    crate::modlist::after_hyper(home, &bin, outcome, began, clean);
    if matches!(outcome, "clean" | "closed") { Ok(()) } else { Err(format!("hyper_crash:0x{code:08X}")) }
}

// ---- the saved games ----

/// Hyperdrive's own user and title, the same on every PC.
const USER: &str = "000900002C4E0001";
const SERVICE: &str = "scid-00000000-0000-0000-0000-00007952987a";
const HEADER: &str = "Save Game Header";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Scuba,
    Hyper,
}

/// One container's newest version: the same in both engines but for how it lies on the disk.
#[derive(Clone, Debug, PartialEq)]
struct Save {
    name: String,
    display: String,
    /// By name.
    blobs: BTreeMap<String, Vec<u8>>,
    /// Seconds since 1970 of its newest file.
    changed: u64,
}

impl Save {
    /// What tells two saves apart: their name and data.
    fn sum(&self) -> String {
        let mut h = Sha256::new();
        for part in std::iter::once(self.name.as_bytes()).chain(self.blobs.iter().flat_map(|(n, b)| [n.as_bytes(), b.as_slice()])) {
            h.update((part.len() as u64).to_le_bytes());
            h.update(part);
        }
        h.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }
}

/// The story's containers; the game's settings stay each engine's own.
fn goes_over(name: &str) -> bool {
    name == "Player" || name.strip_prefix("SARC").is_some_and(|d| d.len() == 4 && d.bytes().all(|b| b.is_ascii_digit()))
}

fn hash(name: &str) -> String {
    format!("{:016x}", name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)))
}

/// A container's folder name: `SARC0015~f3ad35e1a05a7da0`, and with Hyperdrive only what is after the `~`.
fn folder(side: Side, name: &str) -> String {
    match side {
        Side::Scuba => format!("{name}~{}", hash(name)),
        Side::Hyper => hash(name),
    }
}

/// Name, displayed name, and the names of the blobs, each with its length before it; Hyperdrive says before the blobs how many
/// there are.
fn manifest(side: Side, save: &Save, blobs: &[&str]) -> Vec<u8> {
    let mut out = Vec::new();
    let text = |t: &str, out: &mut Vec<u8>| {
        out.extend((t.len() as u32).to_le_bytes());
        out.extend(t.as_bytes());
    };
    text(&save.name, &mut out);
    text(&save.display, &mut out);
    if side == Side::Hyper {
        out.extend((blobs.len() as u32).to_le_bytes());
    }
    for b in blobs {
        text(b, &mut out);
    }
    out
}

/// The names in a manifest: the container's, the displayed one, the blobs'.
fn names(side: Side, bytes: &[u8]) -> Option<(String, String, Vec<String>)> {
    fn number(rest: &mut &[u8]) -> Option<usize> {
        let (n, after) = rest.split_first_chunk::<4>()?;
        *rest = after;
        usize::try_from(u32::from_le_bytes(*n)).ok()
    }
    fn text(rest: &mut &[u8]) -> Option<String> {
        let n = number(rest)?;
        let (t, after) = rest.split_at_checked(n)?;
        *rest = after;
        String::from_utf8(t.to_vec()).ok()
    }
    let mut rest = bytes;
    let (name, display) = (text(&mut rest)?, text(&mut rest)?);
    let count = if side == Side::Hyper { Some(number(&mut rest)?) } else { None };
    let mut blobs = Vec::new();
    while !rest.is_empty() {
        blobs.push(text(&mut rest)?);
    }
    (!blobs.is_empty() && count.is_none_or(|n| n == blobs.len())).then_some((name, display, blobs))
}

/// `v12` → 12.
fn version(dir: &Path) -> Option<u64> {
    saves::name_of(dir).strip_prefix('v')?.parse().ok()
}

/// The newest complete version in a container's folder. `Ok(None)`: no such save; an error: one that cannot be read.
fn read(side: Side, service: &Path, name: &str) -> Result<Option<Save>, String> {
    let dir = service.join(folder(side, name));
    let mut versions: Vec<(u64, PathBuf)> = saves::subdirs(&dir).into_iter().filter_map(|d| Some((version(&d)?, d))).collect();
    versions.sort_by_key(|v| std::cmp::Reverse(v.0));
    let one = |d: &Path| -> Option<Save> {
        let (own, display, blobs) = names(side, &std::fs::read(d.join("manifest")).ok()?)?;
        if own != name {
            return None;
        }
        let blobs = blobs.into_iter().enumerate().map(|(i, b)| Some((b, std::fs::read(d.join(i.to_string())).ok()?))).collect::<Option<_>>()?;
        Some(Save { name: own, display, blobs, changed: saves::measure(d).1 })
    };
    match versions.iter().find_map(|(_, d)| one(d)) {
        Some(save) => Ok(Some(save)),
        None if versions.is_empty() => Ok(None),
        None => Err(name.into()),
    }
}

/// Writes the save as the container's next version: whole before it gets its name, the versions before it stay.
fn write(side: Side, service: &Path, save: &Save) -> Result<(), String> {
    let dir = service.join(folder(side, &save.name));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let next = saves::subdirs(&dir).iter().filter_map(|d| version(d)).max().unwrap_or(0) + 1;
    let (part, to) = (dir.join(format!("v{next}.new")), dir.join(format!("v{next}")));
    if part.exists() {
        std::fs::remove_dir_all(&part).map_err(|e| e.to_string())?;
    }
    // Each engine numbers the data its own way: Scuba by name, Hyperdrive with the header first.
    let mut order: Vec<&str> = save.blobs.keys().map(String::as_str).collect();
    if side == Side::Hyper {
        order.sort_by_key(|n| *n != HEADER);
    }
    let all = || -> std::io::Result<()> {
        use std::io::Write;
        std::fs::create_dir(&part)?;
        let file = |name: String, bytes: &[u8]| std::fs::File::create(part.join(name)).and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()));
        for (i, name) in order.iter().enumerate() {
            file(i.to_string(), &save.blobs[*name])?;
        }
        file("manifest".into(), &manifest(side, save, &order))?;
        std::fs::rename(&part, &to)
    };
    all().map_err(|e| e.to_string())?;
    match read(side, service, &save.name) {
        Ok(Some(now)) if now.sum() == save.sum() => Ok(()),
        _ => Err("hyper_save_write".into()),
    }
}

/// What both had when they were last the same (`launcher\hyperdrive-saves.json`). It is there once Hyperdrive was played.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
struct State {
    /// Each container's sum ([`Save::sum`]).
    same: BTreeMap<String, String>,
    /// Taken away in this launcher since (a save deleted, the story begun anew): they go from Hyperdrive too.
    gone: BTreeSet<String>,
    skipped: Vec<String>,
}

impl State {
    fn file(home: &Home) -> PathBuf {
        home.launcher().join("hyperdrive-saves.json")
    }
    /// A file that cannot be read counts as no common past: then the player is asked, and nothing is replaced unseen.
    fn load(home: &Home) -> Option<State> {
        std::fs::read(Self::file(home)).ok().map(|b| serde_json::from_slice(&b).unwrap_or_default())
    }
    fn save(&self, home: &Home) -> Result<(), String> {
        home::write_atomic(&Self::file(home), &serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// Nothing to do.
    Same,
    /// This side's save goes to the other.
    From(Side),
    /// Deleted in the launcher: it goes from Hyperdrive.
    Delete,
    /// Both have new progress.
    Ask,
}

/// What to do with one container: its sum with Scuba and with Hyperdrive, the one they last had in common, and whether the
/// launcher deleted it since. A save that is missing on one side alone comes back: only the launcher deletes.
fn plan(scuba: Option<&str>, hyper: Option<&str>, same: Option<&str>, gone: bool) -> Step {
    match (scuba, hyper) {
        (None, None) => Step::Same,
        (None, Some(c)) if gone && same.is_none_or(|s| s == c) => Step::Delete,
        (None, Some(_)) => Step::From(Side::Hyper),
        (Some(_), None) => Step::From(Side::Scuba),
        (Some(s), Some(c)) if s == c => Step::Same,
        (Some(s), _) if same == Some(s) => Step::From(Side::Hyper),
        (_, Some(c)) if same == Some(c) => Step::From(Side::Scuba),
        _ => Step::Ask,
    }
}

/// A save that has gone on in both engines, for the player to choose.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Two {
    pub slot: String,
    pub scuba: Told,
    pub hyper: Told,
}

#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct Told {
    pub mission: String,
    pub saved: u64,
}

fn told(save: &Save) -> Told {
    let (mission, saved) = save.blobs.values().find_map(|b| crate::savefind::told(b)).unwrap_or((String::new(), save.changed));
    Told { mission, saved }
}

/// The two sides' folders with the containers in them.
struct Sides {
    scuba: Places,
    scuba_service: PathBuf,
    hyper_service: PathBuf,
}

impl Sides {
    fn of(home: &Home, hyper_data: &Path) -> Sides {
        let scuba = saves::places(&home.root);
        let (user, service) = saves::home(&scuba);
        Sides { scuba_service: scuba.saves.join(user).join(service), scuba, hyper_service: hyper_data.join("GameSave").join(USER).join(SERVICE) }
    }
    fn service(&self, side: Side) -> &Path {
        match side {
            Side::Scuba => &self.scuba_service,
            Side::Hyper => &self.hyper_service,
        }
    }
}

struct Compared {
    scuba: BTreeMap<String, Save>,
    hyper: BTreeMap<String, Save>,
    steps: BTreeMap<String, Step>,
    skipped: Vec<String>,
}

fn compare(sides: &Sides, state: &State) -> Compared {
    // Hyperdrive's folders say only a hash: the story's names are all known.
    let all = (0..10_000).map(|n| format!("SARC{n:04}")).chain(["Player".to_string()]);
    let (theirs, ours): (BTreeSet<String>, BTreeSet<String>) = (
        saves::subdirs(&sides.hyper_service).iter().map(|d| saves::name_of(d)).collect(),
        saves::subdirs(&sides.scuba_service).iter().map(|d| saves::name_of(d)).collect(),
    );
    let mut out = Compared { scuba: BTreeMap::new(), hyper: BTreeMap::new(), steps: BTreeMap::new(), skipped: Vec::new() };
    for name in all.filter(|n| theirs.contains(&folder(Side::Hyper, n)) || ours.contains(&folder(Side::Scuba, n))) {
        debug_assert!(goes_over(&name));
        let (Ok(s), Ok(c)) = (read(Side::Scuba, &sides.scuba_service, &name), read(Side::Hyper, &sides.hyper_service, &name)) else {
            out.skipped.push(name);
            continue;
        };
        let (a, b) = (s.as_ref().map(Save::sum), c.as_ref().map(Save::sum));
        out.steps.insert(name.clone(), plan(a.as_deref(), b.as_deref(), state.same.get(&name).map(String::as_str), state.gone.contains(&name)));
        out.scuba.extend(s.map(|s| (name.clone(), s)));
        out.hyper.extend(c.map(|c| (name, c)));
    }
    // The profile belongs to the story that goes on. Alone it is nothing to ask about: the newer one stays.
    if out.steps.get("Player") == Some(&Step::Ask) && !out.steps.iter().any(|(n, s)| n != "Player" && *s == Step::Ask) {
        let newer = if told(&out.hyper["Player"]).saved > told(&out.scuba["Player"]).saved { Side::Hyper } else { Side::Scuba };
        out.steps.insert("Player".into(), Step::From(newer));
    }
    out
}

fn data() -> Result<PathBuf, String> {
    Ok(home::local_app_data()?.join(DATA))
}

/// The saves to ask about, as they are now.
pub fn both(home: &Home) -> Result<Vec<Two>, String> {
    let c = compare(&Sides::of(home, &data()?), &State::load(home).unwrap_or_default());
    Ok(c.steps.iter().filter(|(n, s)| **s == Step::Ask && *n != "Player").map(|(n, _)| Two { slot: n.clone(), scuba: told(&c.scuba[n]), hyper: told(&c.hyper[n]) }).collect())
}

/// Makes the saved games of both engines the same, before a start of either. Without Hyperdrive ever played there is nothing
/// to do (`begin`: Hyperdrive is about to be). "hyper_saves": both have new progress and the player has to choose.
pub fn settle(home: &Home, keep: Option<Side>, begin: bool) -> Result<(), String> {
    let state = State::load(home);
    if state.is_none() && !begin {
        return Ok(());
    }
    settle_in(home, &data()?, state.unwrap_or_default(), keep)
}

fn settle_in(home: &Home, hyper_data: &Path, mut state: State, keep: Option<Side>) -> Result<(), String> {
    let sides = Sides::of(home, hyper_data);
    let found = compare(&sides, &state);
    let asked = found.steps.values().any(|s| *s == Step::Ask);
    if asked && keep.is_none() {
        return Err("hyper_saves".into());
    }
    let steps: BTreeMap<&String, Step> = found.steps.iter().map(|(n, s)| (n, if *s == Step::Ask { Step::From(keep.unwrap_or(Side::Scuba)) } else { *s })).collect();
    // Before anything changes: a copy of each side that will. What the player decides against is a copy that stays.
    let lost = |side: Side| asked && keep.is_some_and(|k| k != side);
    if !found.scuba.is_empty() && steps.values().any(|s| *s == Step::From(Side::Hyper)) {
        saves::keep(&sides.scuba, if lost(Side::Scuba) { "Scuba’s saves, before you chose Hyperdrive’s" } else { "Before Hyperdrive’s saves came over" }, !lost(Side::Scuba))?;
    }
    if !found.hyper.is_empty() && steps.values().any(|s| matches!(s, Step::From(Side::Scuba) | Step::Delete)) {
        keep_hyper(&sides, &found.hyper, if lost(Side::Hyper) { "Hyperdrive’s, before you chose Scuba’s saves" } else { "Hyperdrive’s, before Scuba’s saves came over" }, !lost(Side::Hyper))?;
    }
    for (name, step) in &steps {
        match step {
            Step::From(Side::Scuba) => write(Side::Hyper, sides.service(Side::Hyper), &found.scuba[*name])?,
            Step::From(Side::Hyper) => write(Side::Scuba, sides.service(Side::Scuba), &found.hyper[*name])?,
            Step::Delete => std::fs::remove_dir_all(sides.hyper_service.join(folder(Side::Hyper, name))).map_err(|e| e.to_string())?,
            Step::Same | Step::Ask => {}
        }
        let now = match step {
            Step::From(Side::Hyper) => found.hyper.get(*name),
            Step::Delete => None,
            _ => found.scuba.get(*name),
        };
        match now {
            Some(save) => state.same.insert((*name).clone(), save.sum()),
            None => state.same.remove(*name),
        };
    }
    state.gone.clear();
    state.skipped = found.skipped;
    state.save(home)
}

/// Hyperdrive's saves as a copy in the launcher's own library, where the player can choose them like any other. They lie there
/// as Scuba has them, with Scuba's game settings beside them.
fn keep_hyper(sides: &Sides, hyper: &BTreeMap<String, Save>, name: &str, automatic: bool) -> Result<(), String> {
    let (Some(service), Some(user)) = (sides.scuba_service.file_name(), sides.scuba_service.parent().and_then(Path::file_name)) else { return Err("no folder".into()) };
    let at = sides.scuba.library.join(format!("hyperdrive-{}.tmp", std::process::id()));
    let _ = std::fs::remove_dir_all(&at);
    let to = at.join(user).join(service);
    let done = hyper.values().try_for_each(|s| write(Side::Scuba, &to, s)).and_then(|()| {
        for dir in saves::subdirs(&sides.scuba_service) {
            let own = saves::name_of(&dir);
            if !own.split_once('~').is_some_and(|(n, _)| goes_over(n)) {
                saves::copy_tree(&dir, &to.join(own))?;
            }
        }
        saves::keep(&Places { saves: at.clone(), library: sides.scuba.library.clone() }, name, automatic).map(drop)
    });
    let _ = std::fs::remove_dir_all(&at);
    done
}

/// The story's containers Scuba has, by name.
pub fn there(p: &Places) -> BTreeSet<String> {
    saves::containers(&p.saves).iter().filter_map(|c| saves::name_of(c).split_once('~').map(|(n, _)| n.to_string())).filter(|n| goes_over(n)).collect()
}

/// Notes what a change in the launcher took away, so that the next start does not bring it back from Hyperdrive.
pub fn noted(home: &Home, before: &BTreeSet<String>) -> Result<(), String> {
    let Some(mut state) = State::load(home) else { return Ok(()) };
    let now = there(&saves::places(&home.root));
    state.gone.extend(before.difference(&now).cloned());
    state.gone.retain(|n| !now.contains(n));
    state.save(home)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;

    fn save(name: &str, mission: &str, saved: u32, data: &str) -> Save {
        let mut header = vec![0u8; 296];
        header[0] = 6;
        header[16..20].copy_from_slice(&saved.to_le_bytes());
        for (i, u) in mission.encode_utf16().enumerate() {
            header[36 + 2 * i..38 + 2 * i].copy_from_slice(&u.to_le_bytes());
        }
        Save { name: name.into(), display: name.into(), blobs: [(HEADER.to_string(), header), ("Save Game Data".to_string(), data.as_bytes().to_vec())].into(), changed: 0 }
    }

    struct Both {
        s: Scratch,
        hyper: PathBuf,
    }
    impl Both {
        fn new(name: &str) -> Both {
            let s = Scratch::new(name);
            let hyper = s.0.root.join("their-data");
            Both { s, hyper }
        }
        fn sides(&self) -> Sides {
            Sides::of(&self.s.0, &self.hyper)
        }
        fn put(&self, side: Side, save: &Save) {
            write(side, self.sides().service(side), save).unwrap();
        }
        fn data(&self, side: Side, name: &str) -> Option<String> {
            read(side, self.sides().service(side), name).unwrap().map(|s| String::from_utf8(s.blobs["Save Game Data"].clone()).unwrap())
        }
        fn settle(&self, keep: Option<Side>) -> Result<(), String> {
            settle_in(&self.s.0, &self.hyper, State::load(&self.s.0).unwrap_or_default(), keep)
        }
        fn copies(&self) -> Vec<(String, bool)> {
            let v = serde_json::to_value(saves::list(&self.sides().scuba)).unwrap();
            v["copies"].as_array().unwrap().iter().map(|c| (c["name"].as_str().unwrap().into(), c["automatic"].as_bool().unwrap())).collect()
        }
    }

    #[test]
    fn the_two_manifests_are_the_ones_on_a_real_pc() {
        let s = save("SARC0015", "x", 1_767_000_000, "d");
        assert_eq!((folder(Side::Scuba, "SARC0015").as_str(), folder(Side::Hyper, "Player").as_str()), ("SARC0015~f3ad35e1a05a7da0", "333dc56ddffd8ea0"));
        let text = |t: &str| [&(t.len() as u32).to_le_bytes()[..], t.as_bytes()].concat();
        let both = [text("SARC0015"), text("SARC0015")].concat();
        let hyper = [both.clone(), 2u32.to_le_bytes().to_vec(), text(HEADER), text("Save Game Data")].concat();
        let scuba = [both, text("Save Game Data"), text(HEADER)].concat();
        assert_eq!(manifest(Side::Hyper, &s, &[HEADER, "Save Game Data"]), hyper);
        assert_eq!(manifest(Side::Scuba, &s, &["Save Game Data", HEADER]), scuba);
        assert!(names(Side::Hyper, &hyper).is_some() && names(Side::Scuba, &scuba).is_some());
        assert!(names(Side::Hyper, &scuba).is_none() && names(Side::Hyper, &hyper[..hyper.len() - 1]).is_none());
    }

    #[test]
    fn a_save_goes_over_and_back_without_a_changed_byte() {
        let t = Both::new("hyper-round");
        let first = save("SARC0015", "The End of the Road", 1_767_000_000, "one");
        t.put(Side::Scuba, &first);
        t.put(Side::Scuba, &save("Player", "-", 1_767_000_000, "me"));
        t.put(Side::Scuba, &save("SettingsProfileSettings", "-", 1_767_000_000, "mine"));
        t.settle(None).unwrap();
        let there = t.sides().hyper_service;
        assert_eq!(std::fs::read(there.join("f3ad35e1a05a7da0/v1/0")).unwrap().len(), 296, "Hyperdrive has the header first");
        assert_eq!(t.data(Side::Hyper, "Player").as_deref(), Some("me"));
        assert_eq!(t.data(Side::Hyper, "SettingsProfileSettings"), None, "each engine's own");
        // Played on with Hyperdrive: it comes back by itself, as the next version.
        t.put(Side::Hyper, &save("SARC0015", "Next", 1_767_000_500, "two"));
        t.settle(None).unwrap();
        assert_eq!(t.data(Side::Scuba, "SARC0015").as_deref(), Some("two"));
        let ours = t.sides().scuba_service.join("SARC0015~f3ad35e1a05a7da0");
        assert!(ours.join("v1").is_dir() && std::fs::read(ours.join("v2/0")).unwrap() == b"two" && std::fs::read(ours.join("v2/1")).unwrap().len() == 296);
        assert_eq!(t.copies(), [("Before Hyperdrive’s saves came over".to_string(), true)]);
        // And nothing is written when nothing changed.
        t.settle(None).unwrap();
        assert!(!ours.join("v3").exists() && t.copies().len() == 1);
    }

    #[test]
    fn progress_on_both_sides_is_asked_about_and_neither_is_lost() {
        for keep in [Side::Scuba, Side::Hyper] {
            let t = Both::new(&format!("hyper-both-{keep:?}"));
            t.put(Side::Scuba, &save("SARC0015", "A", 1_767_000_000, "one"));
            t.put(Side::Scuba, &save("SARC0001", "A", 1_767_000_000, "old"));
            t.settle(None).unwrap();
            t.put(Side::Scuba, &save("SARC0015", "Scuba's", 1_767_000_100, "s"));
            t.put(Side::Scuba, &save("Player", "-", 1_767_000_100, "ps"));
            t.put(Side::Hyper, &save("SARC0015", "Hyperdrive's", 1_767_000_200, "c"));
            t.put(Side::Hyper, &save("Player", "-", 1_767_000_200, "pc"));
            t.put(Side::Hyper, &save("SARC0002", "New", 1_767_000_200, "new"));
            assert_eq!(t.settle(None), Err("hyper_saves".into()));
            assert_eq!((t.data(Side::Scuba, "SARC0015").as_deref(), t.data(Side::Hyper, "SARC0015").as_deref(), t.data(Side::Scuba, "SARC0002")), (Some("s"), Some("c"), None), "nothing before the answer");
            let c = compare(&t.sides(), &State::load(&t.s.0).unwrap());
            assert_eq!((told(&c.scuba["SARC0015"]).mission.as_str(), told(&c.hyper["SARC0015"]).saved), ("Scuba's", 1_767_000_200));
            t.settle(Some(keep)).unwrap();
            let (slot, me, name) = if keep == Side::Scuba { ("s", "ps", "Hyperdrive’s, before you chose Scuba’s saves") } else { ("c", "pc", "Scuba’s saves, before you chose Hyperdrive’s") };
            for side in [Side::Scuba, Side::Hyper] {
                assert_eq!((t.data(side, "SARC0015").as_deref(), t.data(side, "Player").as_deref(), t.data(side, "SARC0002").as_deref(), t.data(side, "SARC0001").as_deref()), (Some(slot), Some(me), Some("new"), Some("old")));
            }
            assert!(t.copies().contains(&(name.to_string(), false)), "{:?}", t.copies());
            // The one decided against can be chosen again like any copy, and goes over then.
            let v = serde_json::to_value(saves::list(&t.sides().scuba)).unwrap();
            let id = v["copies"].as_array().unwrap().iter().find(|c| c["name"] == name).unwrap()["id"].as_str().unwrap().to_string();
            saves::restore(&t.sides().scuba, &id).unwrap();
            let other = if keep == Side::Scuba { "c" } else { "s" };
            assert_eq!(t.data(Side::Scuba, "SARC0015").as_deref(), Some(other));
            t.settle(None).unwrap();
            assert_eq!(t.data(Side::Hyper, "SARC0015").as_deref(), Some(other));
        }
    }

    #[test]
    fn only_the_launcher_deletes() {
        let t = Both::new("hyper-gone");
        t.put(Side::Scuba, &save("SARC0001", "A", 1_767_000_000, "a"));
        t.put(Side::Scuba, &save("SARC0002", "B", 1_767_000_000, "b"));
        t.settle(None).unwrap();
        // Hyperdrive's folder is gone: that is no wish of the player's.
        std::fs::remove_dir_all(&t.hyper).unwrap();
        t.settle(None).unwrap();
        assert_eq!(t.data(Side::Hyper, "SARC0001").as_deref(), Some("a"));
        // The story begun anew in the launcher is begun anew with Hyperdrive too, but for what was played there since.
        let p = t.sides().scuba;
        let before = there(&p);
        t.put(Side::Hyper, &save("SARC0002", "B", 1_767_000_900, "later"));
        saves::start_over(&p).unwrap();
        noted(&t.s.0, &before).unwrap();
        t.settle(None).unwrap();
        assert_eq!((t.data(Side::Hyper, "SARC0001"), t.data(Side::Scuba, "SARC0001")), (None, None));
        assert_eq!(t.data(Side::Scuba, "SARC0002").as_deref(), Some("later"));
    }

    #[test]
    fn a_save_that_cannot_be_read_stays_and_holds_nothing_up() {
        let t = Both::new("hyper-broken");
        t.put(Side::Scuba, &save("SARC0001", "A", 1_767_000_000, "a"));
        t.put(Side::Scuba, &save("SARC0002", "B", 1_767_000_000, "b"));
        t.put(Side::Hyper, &save("SARC0001", "C", 1_767_000_000, "c"));
        let bad = t.sides().hyper_service.join(hash("SARC0001")).join("v1/manifest");
        std::fs::write(&bad, b"?").unwrap();
        t.settle(None).unwrap();
        assert_eq!((t.data(Side::Scuba, "SARC0001").as_deref(), std::fs::read(&bad).unwrap()), (Some("a"), b"?".to_vec()));
        assert_eq!(t.data(Side::Hyper, "SARC0002").as_deref(), Some("b"));
        assert_eq!(view(&t.s.0).skipped, ["SARC0001"]);
    }

    #[test]
    fn its_parts_are_switched_by_name_and_a_package_is_whole_or_not_there() {
        use std::io::Write;
        let s = Scratch::new("hyper-files");
        let zip = s.0.root.join("p.zip");
        let pack = |files: &[&str]| {
            let mut w = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
            for f in files {
                w.start_file(*f, zip::write::SimpleFileOptions::default()).unwrap();
                w.write_all(f.as_bytes()).unwrap();
            }
            w.finish().unwrap();
        };
        pack(&["bin/cnf.exe"]);
        assert_eq!(place(&s.0, "hyper-1", &zip), Err("hyper_broken".into()));
        assert!(installed(&s.0).is_none() && saves::subdirs(&root(&s.0)).is_empty());
        pack(&["bin/cnf.exe", "bin/shaders.bin", "bin/dxgi.dll", "bin/mods/worldsmith.dll"]);
        place(&s.0, "hyper-1", &zip).unwrap();
        std::fs::create_dir_all(root(&s.0).join("logs")).unwrap();
        place(&s.0, "hyper-2", &zip).unwrap();
        let bin = installed(&s.0).unwrap().join("bin");
        assert!(bin.starts_with(root(&s.0).join("hyper-2")) && !root(&s.0).join("hyper-1").exists() && root(&s.0).join("logs").is_dir());
        for (file, on) in [(DLSS5, false), (DLSS5, false), (WORLDSMITH, false), (DLSS5, true), (WORLDSMITH, true)] {
            switch(&bin, file, on).unwrap();
            assert_eq!((bin.join(file).is_file(), bin.join(format!("{file}.off")).is_file()), (on, !on));
        }
        remove(&s.0).unwrap();
        assert!(installed(&s.0).is_none());
    }

    #[test]
    fn the_package_named_in_the_program_is_one_or_none() {
        let raw: Package = serde_json::from_str(include_str!("../hyper-release.json")).unwrap();
        assert_eq!(package().is_some(), raw != Package::default());
    }

    /// On a copy of a player's real saves: `SCUBA_TEST_SAVES` is a folder with `data` (Scuba's, if any) and `theirs` (the other
    /// engine's) in it. Every save has to arrive byte for byte on both sides, whichever is chosen.
    #[test]
    #[ignore]
    fn real_saves_go_over_whole() {
        let from = PathBuf::from(std::env::var("SCUBA_TEST_SAVES").unwrap());
        for keep in [Side::Scuba, Side::Hyper] {
            let t = Both::new(&format!("hyper-real-{keep:?}"));
            if from.join("data").is_dir() {
                saves::copy_tree(&from.join("data"), &t.s.0.root.join("data")).unwrap();
            }
            saves::copy_tree(&from.join("theirs"), &t.hyper).unwrap();
            let was = compare(&t.sides(), &State::default());
            assert!(was.skipped.is_empty() && !was.hyper.is_empty());
            for (n, s) in &was.steps {
                println!("{n}: {s:?} {:?} {:?}", was.scuba.get(n).map(told), was.hyper.get(n).map(told));
            }
            if was.steps.values().any(|s| *s == Step::Ask) {
                assert_eq!(t.settle(None), Err("hyper_saves".into()));
            }
            t.settle(Some(keep)).unwrap();
            let now = compare(&t.sides(), &State::load(&t.s.0).unwrap());
            assert!(now.steps.values().all(|s| *s == Step::Same) && now.scuba.len() == was.steps.len());
            let (first, second) = if keep == Side::Scuba { (&was.scuba, &was.hyper) } else { (&was.hyper, &was.scuba) };
            for (n, s) in &now.scuba {
                assert_eq!(s.blobs, first.get(n).or(second.get(n)).unwrap().blobs, "{n}");
            }
            println!("{keep:?}: {:?}", t.copies());
        }
    }
}
