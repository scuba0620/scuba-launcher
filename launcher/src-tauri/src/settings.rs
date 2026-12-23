// SPDX-License-Identifier: GPL-3.0-or-later
//! The settings file of the engines after 2.0.0-beta: `data\scuba.toml`, one file for the engine, its F10
//! menu and this window. The options, their words and their defaults are the engine's own tables
//! (`scuba_settings_core`), so nothing is listed here twice.
//!
//! While an engine runs with the file it alone writes it (its `.running` marker): this window refuses then.
//! What F10 changed is noticed afterwards by comparing the file with the last one this window knew
//! ([`seen_file`]). Each change made here can be undone once ([`undo`]).

use crate::gpu::Pc;
use crate::home::{self, Home};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use scuba_settings_core::lock::{classify_marker, lock_path, LockProbe};
use scuba_settings_core::own::{self, OwnDef, OWN};
use scuba_settings_core::pipeline::{self, EffectivePipeline, FeatureStatus, NvidiaArch, RawHardwareProbe};
use scuba_settings_core::presets::{self, Preset};
use scuba_settings_core::registry::{Backend, BlockKind, Choice, Kind, PresetScope, RawBlockDef, SettingDef, SettingId, Surface, Tab, Tier, When, RAW_BLOCK_REGISTRY, REGISTRY};
use scuba_settings_core::toml::{migrate_in_place, save_atomic, UnifiedDoc, UnifiedValue};

pub mod fit;

const RAW: &str = "raw_block";
/// The key that says which layout the file has: no option, and there in every file ([`save`]).
const LAYOUT: (&str, &str) = ("meta", "schema_version");
pub const OVERRIDES: &str = "overrides";
/// Where the engine's menu keeps what it changes of the title and its tables do not list.
pub const TITLE: &str = "graphics.game";
const PRESET_MOST: u64 = 1 << 20;

pub fn path(home: &Home) -> PathBuf {
    home.data().join(crate::dialect::TOML)
}
/// The settings that held five minutes of play, which the engine keeps beside its file (`scuba-hle` `settings/copies.rs`).
pub fn stable_beside(file: &Path) -> PathBuf {
    file.with_file_name("scuba.stable.toml")
}
pub fn stable_path(home: &Home) -> PathBuf {
    stable_beside(&path(home))
}
fn seen_file(home: &Home) -> PathBuf {
    home.launcher().join("settings-seen.toml")
}
fn undo_file(home: &Home) -> PathBuf {
    home.launcher().join("settings-undo.json")
}
fn preset_dir(home: &Home) -> PathBuf {
    home.launcher().join("presets")
}

fn held<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---- the options ----

/// One option of the file, whichever of the engine's three tables it is in, or of [`MORE`].
#[derive(Clone, Copy)]
pub enum Def {
    Main(&'static SettingDef),
    Raw(&'static RawBlockDef),
    Own(&'static OwnDef),
    More(&'static MoreDef),
}

/// An option that the engine reads from the file and that none of its tables lists.
pub struct MoreDef {
    pub section: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    pub kind: Kind,
    pub default: &'static str,
}

const fn notice(key: &'static str, label: &'static str, about: &'static str, kind: Kind, default: &'static str) -> MoreDef {
    MoreDef { section: "achievements", key, label, about, kind, default }
}
const fn word(text: &'static str) -> Choice {
    Choice { text, value: 0.0 }
}

/// What the engine shows when an achievement is unlocked (`scuba-hle` `read_achievements_config`).
pub const MORE: &[MoreDef] = &[
    notice("toasts", "Achievement notices", "Auto: on, unless a mod that shows its own is there.", Kind::Enum(&[word("auto"), word("on"), word("off")]), "auto"),
    notice("progress_toasts", "Progress notices", "Also a notice when an achievement moves on, not only when it is unlocked.", Kind::Bool, "off"),
    notice("position", "Notice position", "Where on the screen the notices come out.", Kind::Enum(&[word("top_center"), word("top_right"), word("bottom_center"), word("bottom_right")]), "top_center"),
    notice("sound", "Notice sound", "A short sound with each notice.", Kind::Bool, "on"),
    notice("volume", "Notice volume", "How loud the sound is.", Kind::IntRange { min: 0, max: 100, step: 5, unit: "%" }, "50"),
    notice("hide_secrets", "Hide secret achievements", "Story achievements keep their name to themselves until they are unlocked.", Kind::Bool, "on"),
];

pub fn all() -> impl Iterator<Item = Def> {
    REGISTRY.iter().map(Def::Main).chain(OWN.iter().map(Def::Own)).chain(MORE.iter().map(Def::More)).chain(RAW_BLOCK_REGISTRY.iter().map(Def::Raw))
}

/// Options of the tables that this window does not offer: those of the engine's first performance display,
/// which is not drawn any more (F9's monitor has its own), and the updates, which are the launcher's.
const LEFT_OUT: [&str; 7] = ["ui.perf_overlay", "ui.perf_overlay_style", "ui.panel_corner", "ui.hud_specs", "ui.boot_hint", "updates.check_on_startup", "updates.channel"];

/// The options this window offers.
pub fn shown() -> impl Iterator<Item = Def> {
    all().filter(|d| !LEFT_OUT.contains(&d.id().as_str()))
}

/// The option of an id (`graphics.upscaler`, `scuba.fps_mode`, `raw_block.tree_quality`).
pub fn find(id: &str) -> Option<Def> {
    let (section, key) = id.rsplit_once('.')?;
    at(section, key)
}

fn at(section: &str, key: &str) -> Option<Def> {
    all().find(|d| d.section() == section && d.key() == key)
}

fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

impl Def {
    pub fn section(self) -> &'static str {
        match self {
            Def::Main(d) => d.section,
            Def::Raw(_) => RAW,
            Def::Own(_) => own::SECTION,
            Def::More(d) => d.section,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Def::Main(d) => d.key,
            Def::Raw(d) => d.key,
            Def::Own(d) => d.key,
            Def::More(d) => d.key,
        }
    }
    pub fn id(self) -> String {
        format!("{}.{}", self.section(), self.key())
    }
    fn label(self) -> &'static str {
        match self {
            Def::Main(d) => d.label,
            Def::Raw(d) => d.label,
            Def::Own(d) => d.label,
            Def::More(d) => d.label,
        }
    }
    /// The word of an option the file says nothing of; "" for a field of the title's own block: the title's.
    pub fn default(self) -> &'static str {
        match self {
            Def::Main(d) => d.default,
            Def::Raw(_) => "",
            Def::Own(d) => d.default,
            Def::More(d) => d.default,
        }
    }
    fn when(self) -> When {
        match self {
            Def::Main(d) => d.when,
            Def::Raw(d) => d.when,
            Def::Own(d) => d.when,
            Def::More(_) => When::Live,
        }
    }
    /// Whether its words are sets of other options, written with it ([`presets::apply_picture_mode`]).
    fn is_picture_mode(self) -> bool {
        matches!(self, Def::Own(d) if d.key == own::PICTURE_MODE)
    }
    /// Whether a graphics preset sets or resets it.
    fn quality(self) -> bool {
        match self {
            Def::Main(d) => d.preset_scope == PresetScope::Quality,
            Def::Raw(_) => true,
            Def::Own(d) => matches!(d.group, own::Group::Performance | own::Group::RayTracing) || matches!(d.key, own::PICTURE_MODE | "anisotropy" | "neural_rendering_scale"),
            Def::More(_) => false,
        }
    }

    /// What the file holds for `text`, or `None` when the option does not take it.
    pub fn value(self, text: &str) -> Option<UnifiedValue> {
        let text = text.trim();
        match self {
            Def::Own(d) => d.word(text).map(UnifiedValue::from),
            Def::More(d) => match d.kind {
                Kind::Bool => UnifiedValue::from(text).as_bool().map(UnifiedValue::Bool),
                Kind::IntRange { .. } => text.parse::<i64>().ok().filter(|_| d.kind.accepts(text)).map(UnifiedValue::Int),
                Kind::Enum(choices) => choices.iter().find(|c| c.text.eq_ignore_ascii_case(text)).map(|c| UnifiedValue::from(c.text)),
                _ => None,
            },
            Def::Raw(d) if d.kind == BlockKind::Bool => UnifiedValue::from(text).as_bool().map(UnifiedValue::Bool),
            Def::Raw(d) => {
                let number = text.parse::<f64>().ok();
                let same = |c: &&scuba_settings_core::registry::Choice| c.text.eq_ignore_ascii_case(text) || number.is_some() && c.text.parse::<f64>().ok() == number;
                d.choices.iter().find(same).map(|c| UnifiedValue::from(c.text))
            }
            Def::Main(d) if d.kind == Kind::Text => {
                if text.len() > 512 || text.chars().any(char::is_control) {
                    return None;
                }
                if d.id != SettingId::ExtraIds {
                    return Some(UnifiedValue::from(text));
                }
                let ids: Vec<&str> = text.split([',', ' ', ';']).filter(|i| !i.is_empty()).collect();
                let fits = |i: &&str| i.len() <= 32 && i.bytes().all(|b| b.is_ascii_alphanumeric());
                ids.iter().all(fits).then(|| UnifiedValue::Array(ids.iter().map(|i| UnifiedValue::from(*i)).collect()))
            }
            Def::Main(d) => {
                // The engine's own reading of a word, with the names earlier files gave it.
                let mut one = UnifiedDoc::new();
                one.set(d.section, d.key, text);
                migrate_in_place(&mut one);
                match one.get(d.section, d.key) {
                    Some(v) if d.accepts(&v.scalar_text()?) => Some(v.clone()),
                    // The file does not keep a sync interval of 0.
                    None if d.accepts(text) => Some(UnifiedValue::from(d.default)),
                    _ => None,
                }
            }
        }
    }

    /// The option's word for what the file holds.
    pub fn word(self, v: &UnifiedValue) -> Option<String> {
        if let (Def::Main(d), UnifiedValue::Array(items)) = (self, v) {
            let ids: Option<Vec<&str>> = items.iter().map(UnifiedValue::as_str).collect();
            return ids.filter(|_| d.kind == Kind::Text).map(|i| i.join(", "));
        }
        match self.value(&v.scalar_text()?)? {
            UnifiedValue::Bool(on) => Some(on_off(on).into()),
            v => v.scalar_text(),
        }
    }

    /// The word in force: the file's, or the default.
    pub fn read(self, doc: &UnifiedDoc) -> String {
        if let Def::Own(d) = self {
            return d.read(doc).into();
        }
        doc.get(self.section(), self.key()).and_then(|v| self.word(v)).unwrap_or_else(|| self.default().into())
    }

    fn set(self, doc: &mut UnifiedDoc, text: &str) -> Result<(), String> {
        let v = self.value(text).ok_or_else(|| format!("settings_value:{}", self.id()))?;
        if self.is_picture_mode() {
            presets::apply_picture_mode(doc, v.as_str().unwrap_or_default());
            return Ok(());
        }
        // The fields a preset or a picture mode left would win over the option that governs them.
        if let Def::Own(d) = self {
            presets::clear_governed(doc, d.key, v.as_str().unwrap_or_default());
        }
        // As the engine's menu writes its own options: only what is not the default.
        if matches!(self, Def::Own(_)) && v.as_str() == Some(self.default()) {
            doc.remove(self.section(), self.key());
        } else {
            doc.set(self.section(), self.key(), v);
        }
        Ok(())
    }
}

/// The variables that win over an option, as `[overrides]` names them.
fn variables(def: Def) -> Vec<&'static str> {
    use SettingId::*;
    let d = match def {
        Def::Own(d) => return d.env.into_iter().collect(),
        Def::Raw(_) | Def::More(_) => return Vec::new(),
        Def::Main(d) => d,
    };
    let more: &[&'static str] = match d.id {
        RayReconstruction => &["SCUBA_DLSS_RR"],
        FgBackend => &["SCUBA_FRAME_GENERATOR", "SCUBA_XESS_FG"],
        FgMultiplier => &["SCUBA_XESS_FG"],
        LatencyMode => &["SCUBA_FRAME_WARP"],
        FrameRate => &["SCUBA_FRAME_RATE"],
        SyncInterval => &["SCUBA_SYNC_INTERVAL"],
        Resolution => &["SCUBA_RESOLUTION"],
        Monitor => &["SCUBA_MONITOR"],
        Movies => &["SCUBA_SKIP_INTRO", "SCUBA_SKIP_BINK"],
        UltimateEdition | ViceCityPack | ExtraIds => &["SCUBA_OWNED"],
        LowMemory => &["SCUBA_LOW_MEMORY"],
        PrewarmTier => &["SCUBA_PREWARM_TIER"],
        ShaderReplace => &["SCUBA_SHADER_REPLACE"],
        UiHalf => &["SCUBA_UI_HALF"],
        _ => &[],
    };
    let own = match d.backend {
        Backend::Engine(name) if name.starts_with("SCUBA_") => Some(name),
        _ => None,
    };
    own.into_iter().chain(more.iter().copied()).collect()
}

/// A variable of `[overrides]`, whatever the case of its name.
pub fn override_of(doc: &UnifiedDoc, name: &str) -> Option<String> {
    doc.section(OVERRIDES).find(|(k, _)| k.trim().eq_ignore_ascii_case(name)).and_then(|(_, v)| v.scalar_text())
}

// ---- the file ----

pub fn parse(text: &str) -> UnifiedDoc {
    let mut doc = UnifiedDoc::parse(text);
    migrate_in_place(&mut doc);
    doc
}

/// The file as the engine reads it; an empty one when it is not there.
pub fn load(path: &Path) -> Result<UnifiedDoc, String> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(parse(&String::from_utf8_lossy(&bytes))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(UnifiedDoc::new()),
        Err(e) => Err(format!("{}: {e}", crate::dialect::TOML)),
    }
}

/// Writes the file whole or leaves the old one. The engine fills in its defaults only from a file that is
/// there, so there is always at least the key that says which layout it has.
pub fn save(path: &Path, doc: &UnifiedDoc) -> Result<(), String> {
    let mut doc = doc.clone();
    if doc.get(LAYOUT.0, LAYOUT.1).is_none() {
        doc.set(LAYOUT.0, LAYOUT.1, UnifiedValue::Int(1));
    }
    std::fs::create_dir_all(path.parent().ok_or("no folder")?).map_err(|e| e.to_string())?;
    save_atomic(path, &doc).map_err(|e| format!("{}: {e}", crate::dialect::TOML))
}

static WRITE: Mutex<()> = Mutex::new(());
static STARTING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Held from before an engine is started with a settings file until it has ended: between the two moments
/// the engine has no marker of its own yet.
pub struct Using(PathBuf);

pub fn using(path: &Path) -> Using {
    held(&STARTING).push(path.to_path_buf());
    Using(path.to_path_buf())
}

impl Drop for Using {
    fn drop(&mut self) {
        let mut all = held(&STARTING);
        if let Some(at) = all.iter().position(|p| *p == self.0) {
            all.swap_remove(at);
        }
    }
}

/// Whether an engine runs with this settings file.
pub fn in_use(path: &Path) -> bool {
    if held(&STARTING).iter().any(|p| p == path) {
        return true;
    }
    match std::fs::read(lock_path(path)) {
        Ok(marker) => matches!(classify_marker(&String::from_utf8_lossy(&marker), engine_lives), LockProbe::Held(_)),
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    }
}

/// The engine's own rule (`scuba-hle` `settings/boot.rs`): its program, started when the marker says.
fn engine_lives(pid: u32, started_unix: u64) -> bool {
    const TOLERANCE_S: u64 = 120;
    process(pid).is_some_and(|(image, started)| is_engine(&image) && started.abs_diff(started_unix) <= TOLERANCE_S)
}

pub fn is_engine(image: &str) -> bool {
    let name = image.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    name.starts_with("scuba-engine") && name.ends_with(".exe") && !name.starts_with("scuba-engine-launcher")
}

/// The program and the start (seconds since 1970) of a process that still runs.
fn process(pid: u32) -> Option<(String, u64)> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, FILETIME};
    use windows::Win32::System::Threading::{GetExitCodeProcess, GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    const STILL_ACTIVE: u32 = 259;
    // SAFETY: a handle of ours, closed here; every buffer and its length live through the calls.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let facts = (|| {
            let mut code = 0;
            GetExitCodeProcess(handle, &mut code).ok().filter(|()| code == STILL_ACTIVE)?;
            let mut name = [0u16; 1024];
            let mut len = name.len() as u32;
            QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut len).ok()?;
            let [mut created, mut exited, mut kernel, mut user] = [FILETIME::default(); 4];
            GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user).ok()?;
            let ticks = u64::from(created.dwHighDateTime) << 32 | u64::from(created.dwLowDateTime);
            Some((String::from_utf16_lossy(&name[..len as usize]), (ticks / 10_000_000).saturating_sub(11_644_473_600)))
        })();
        let _ = CloseHandle(handle);
        facts
    }
}

/// Ends the engine `pid` names, when it is one of `root`'s; for a start the player stopped before its window.
pub fn end_engine(pid: u32, root: &Path) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    let ours = process(pid).is_some_and(|(image, _)| is_engine(&image) && Path::new(&image).parent().is_some_and(|p| p.as_os_str().eq_ignore_ascii_case(root.as_os_str())));
    if !ours {
        return;
    }
    // SAFETY: a handle of ours, closed here.
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(handle, 1);
            let _ = CloseHandle(handle);
        }
    }
}

/// One key that is not the same in two files.
struct Diff {
    section: String,
    key: String,
    before: Option<UnifiedValue>,
    after: Option<UnifiedValue>,
}

impl Diff {
    /// What the key says in each file. `None`: the same in both, because a default written out is no change.
    fn words(&self) -> Option<(String, String)> {
        let def = at(&self.section, &self.key);
        let say = |v: Option<&UnifiedValue>| match (def, v) {
            (Some(def), v) => v.and_then(|v| def.word(v)).unwrap_or_else(|| def.default().into()),
            (None, v) => v.and_then(UnifiedValue::scalar_text).unwrap_or_default(),
        };
        let words = (say(self.before.as_ref()), say(self.after.as_ref()));
        (words.0 != words.1).then_some(words)
    }
}

/// The sections with options.
pub fn sections() -> Vec<&'static str> {
    let mut all: Vec<&str> = REGISTRY.iter().map(|d| d.section).chain([own::SECTION, RAW, TITLE, "controls.bindings", OVERRIDES]).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// What differs between two files, in the sections with options.
fn diff(a: &UnifiedDoc, b: &UnifiedDoc) -> Vec<Diff> {
    let mut out = Vec::new();
    for section in sections() {
        let mut keys: Vec<&str> = a.section(section).chain(b.section(section)).map(|(k, _)| k).collect();
        keys.sort_unstable();
        keys.dedup();
        for key in keys {
            let (before, after) = (a.get(section, key), b.get(section, key));
            if before != after && (section, key) != LAYOUT {
                out.push(Diff { section: section.into(), key: key.into(), before: before.cloned(), after: after.cloned() });
            }
        }
    }
    out
}

fn put(doc: &mut UnifiedDoc, section: &str, key: &str, v: Option<&UnifiedValue>) {
    match v {
        Some(v) => doc.set(section, key, v.clone()),
        None => drop(doc.remove(section, key)),
    }
}

/// What this window last changed, so that it can be taken back.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Undo {
    what: String,
    at: u64,
    keys: Vec<(String, String)>,
    before: String,
    after: String,
}

/// Changes the file through `f`, keeps what it replaced for [`undo`] and leaves what F10 changed, and this
/// window has not said yet, to be said.
pub fn edit(home: &Home, what: &str, f: impl FnOnce(&mut UnifiedDoc) -> Result<(), String>) -> Result<(), String> {
    let _one = held(&WRITE);
    let path = path(home);
    if in_use(&path) {
        return Err("settings_running".into());
    }
    let before = load(&path)?;
    let mut after = before.clone();
    f(&mut after)?;
    migrate_in_place(&mut after);
    let changed = diff(&before, &after);
    if changed.is_empty() {
        return Ok(());
    }
    keep_unreadable(home, &path);
    let mut seen = load(&seen_file(home)).ok().filter(|_| seen_file(home).is_file()).unwrap_or_else(|| before.clone());
    let (mut old, mut new) = (UnifiedDoc::new(), UnifiedDoc::new());
    for d in &changed {
        put(&mut seen, &d.section, &d.key, d.after.as_ref());
        put(&mut old, &d.section, &d.key, d.before.as_ref());
        put(&mut new, &d.section, &d.key, d.after.as_ref());
    }
    save(&path, &after)?;
    let undo = Undo { what: what.into(), at: home::now(), keys: changed.into_iter().map(|d| (d.section, d.key)).collect(), before: old.to_toml(), after: new.to_toml() };
    home::write_atomic(&undo_file(home), serde_json::to_string_pretty(&undo).map_err(|e| e.to_string())?.as_bytes())?;
    home::write_atomic(&seen_file(home), seen.to_toml().as_bytes())
}

/// Puts a whole file in place of the present one, byte for byte, as this window's own doing. There is no undo
/// of it here: who asks keeps a copy first (`tools::snapshots`).
pub fn put_back(home: &Home, bytes: &[u8]) -> Result<(), String> {
    let _one = held(&WRITE);
    let path = path(home);
    if in_use(&path) {
        return Err("settings_running".into());
    }
    home::write_atomic(&path, bytes)?;
    let _ = std::fs::remove_file(undo_file(home));
    home::write_atomic(&seen_file(home), load(&path)?.to_toml().as_bytes())
}

/// When the last stable settings were kept (seconds since 1970), if there are any.
pub fn stable_since(home: &Home) -> Option<u64> {
    crate::agree::kept_since(&stable_path(home))
}

/// Puts the last stable settings in place of the present ones, which are copied first.
pub fn back_to_stable(home: &Home) -> Result<(), String> {
    let stable = std::fs::read(stable_path(home)).ok().filter(|b| !b.trim_ascii().is_empty()).ok_or("no_stable")?;
    if path(home).is_file() {
        crate::tools::snapshots::make(home, "restore", "")?;
    }
    put_back(home, &stable)
}

/// What was changed in the file of one run alone goes into the player's: the options that do not say the same in
/// `after` as in `before`, the file the run was given. The rest of the player's stays as it is now.
pub fn take_changes(home: &Home, before: &UnifiedDoc, after: &UnifiedDoc) -> Result<(), String> {
    let changed: Vec<Diff> = diff(before, after).into_iter().filter(|d| d.words().is_some()).collect();
    // A graphics preset or a picture mode picked there comes whole: what it has in common with the values of that run
    // does not differ, and the player's own of before would stay beside the rest.
    let picked = |section: &str, key: &str| changed.iter().find(|d| d.section == section && d.key == key).and_then(|d| d.after.as_ref()?.as_str());
    let preset = picked("meta", "profile").and_then(builtin).filter(|p| presets::detect_active_preset(after, &*presets::BUILTIN_PRESETS) == p.name);
    let mode = picked(own::SECTION, own::PICTURE_MODE).filter(|m| presets::picture_mode_in(after) == *m);
    edit(home, "change", |doc| {
        if let Some(preset) = preset {
            presets::apply_preset(doc, preset);
        }
        if let Some(mode) = mode {
            presets::apply_picture_mode(doc, mode);
        }
        for d in &changed {
            put(doc, &d.section, &d.key, d.after.as_ref());
        }
        Ok(())
    })
}

/// Every choice of another settings file goes into the player's; what only the player's has stays. It can be undone.
pub fn bring(home: &Home, theirs: &str) -> Result<(), String> {
    let theirs = parse(theirs);
    keep_copy(home);
    edit(home, "change", |doc| {
        for d in diff(&UnifiedDoc::new(), &theirs).iter().filter(|d| !(d.section == "meta" && d.key == "schema_version")) {
            put(doc, &d.section, &d.key, d.after.as_ref());
        }
        Ok(())
    })
}

/// A copy of the file before a change of many options at once. Without one of the file yet there is none.
fn keep_copy(home: &Home) {
    let _ = crate::tools::snapshots::make(home, "settings", "");
}

/// A file edited by hand with lines that do not read loses them when it is written again: a copy is kept.
fn keep_unreadable(home: &Home, path: &Path) {
    let Ok(text) = std::fs::read_to_string(path) else { return };
    if !UnifiedDoc::parse_with_issues(&text).1.is_empty() {
        let _ = home::write_atomic(&home.launcher().join(format!("scuba.unreadable-{}.toml", home::now())), text.as_bytes());
    }
}

/// Takes back the last change made here. A key that F10 changed since stays as F10 left it.
pub fn undo(home: &Home) -> Result<(), String> {
    let last: Undo = std::fs::read(undo_file(home)).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("settings_no_undo")?;
    let (before, after) = (parse(&last.before), parse(&last.after));
    edit(home, "undo", |doc| {
        for (section, key) in &last.keys {
            if doc.get(section, key) == after.get(section, key) {
                put(doc, section, key, before.get(section, key));
            }
        }
        Ok(())
    })?;
    let _ = std::fs::remove_file(undo_file(home));
    Ok(())
}

/// The window has shown what F10 changed.
pub fn seen(home: &Home) -> Result<(), String> {
    let _one = held(&WRITE);
    home::write_atomic(&seen_file(home), load(&path(home))?.to_toml().as_bytes())
}

// ---- what the window asks ----

/// A new word for one option; none: back to the default.
#[derive(Deserialize, Clone, Debug)]
pub struct Change {
    pub id: String,
    pub value: Option<String>,
}

pub fn change(home: &Home, changes: &[Change]) -> Result<(), String> {
    if let [Change { id, value: Some(name) }] = changes {
        if id == "meta.profile" && builtin(name).is_some() {
            return apply(home, name);
        }
    }
    edit(home, "change", |doc| {
        let mut leaves_preset = false;
        // A picture mode writes other options, and the ray tracing preset and FPS mode take fields out: what the
        // same change says of those goes over them.
        let turn = |c: &&Change| match find(&c.id) {
            Some(def) if def.is_picture_mode() => 0,
            Some(Def::Own(d)) if presets::GOVERNING.contains(&d.key) => 1,
            _ => 2,
        };
        let mut ordered: Vec<&Change> = changes.iter().collect();
        ordered.sort_by_key(turn);
        for c in ordered {
            let def = find(&c.id).ok_or_else(|| format!("settings_unknown:{}", c.id))?;
            leaves_preset |= def.quality();
            match &c.value {
                Some(text) => def.set(doc, text)?,
                None => drop(doc.remove(def.section(), def.key())),
            }
        }
        raw_reflections(doc, changes)?;
        if leaves_preset && doc.get("meta", "profile").is_some() {
            doc.set("meta", "profile", "custom");
        }
        Ok(())
    })
}

/// Raw reflections turned on bring what they need, as the engine's menu does: DLSS with Ray Reconstruction and
/// at least the crisp ray tracing, unless the same change says otherwise.
fn raw_reflections(doc: &mut UnifiedDoc, changes: &[Change]) -> Result<(), String> {
    let asked = |id: &str| changes.iter().find(|c| c.id == id).and_then(|c| c.value.as_deref());
    if asked("graphics.rr_raw").is_none_or(|v| UnifiedValue::from(v).as_bool() != Some(true)) {
        return Ok(());
    }
    for (id, word) in [("graphics.upscaler", "dlss"), ("graphics.ray_reconstruction", "on"), ("graphics.rt_ultra", "crisp")] {
        let def = find(id).ok_or("settings_unknown")?;
        if asked(id).is_none() && (id != "graphics.rt_ultra" || def.read(doc) == "off") {
            def.set(doc, word)?;
        }
    }
    Ok(())
}

/// Options back to their default: the ones given, or every one the window lists.
pub fn reset(home: &Home, ids: &[String], every: bool) -> Result<(), String> {
    let mut defs = Vec::new();
    for id in ids {
        defs.push(find(id).ok_or_else(|| format!("settings_unknown:{id}"))?);
    }
    if every {
        keep_copy(home);
        defs = shown().collect();
    }
    edit(home, "reset", |doc| {
        for def in &defs {
            doc.remove(def.section(), def.key());
        }
        Ok(())
    })
}

/// What a variable of `[overrides]` may not be: the start's own (its folders and files) and what puts the
/// engine in its benchmark mode, without its menu and most settings.
pub fn refused_variable(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    name.starts_with("SCUBA_BENCH_")
        || ["SCUBA_INPUT_SCRIPT", "SCUBA_CACHE_DIR", "SCUBA_DATA_DIR", "SCUBA_CONFIG", "SCUBA_PROGRESS_FILE"].contains(&name.as_str())
}

/// Sets, empties (`Some("")`: the engine runs without the variable) or takes out a variable of `[overrides]`,
/// the file's list for what has no option.
pub fn set_variable(home: &Home, name: &str, value: Option<&str>) -> Result<(), String> {
    let name = name.trim().to_ascii_uppercase();
    let plain = name.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
    if !plain || !(name.starts_with("SCUBA_") || name.starts_with("MIMALLOC_")) || refused_variable(&name) {
        return Err(format!("switch_refused:{name}"));
    }
    if value.is_some_and(|v| v.len() > 1024 || v.chars().any(char::is_control)) {
        return Err(format!("settings_value:{name}"));
    }
    edit(home, "variable", |doc| {
        put(doc, OVERRIDES, &name, value.map(UnifiedValue::from).as_ref());
        Ok(())
    })
}

#[derive(Serialize, Debug)]
pub struct Row {
    /// `section.key`: what [`change`] and [`reset`] take.
    pub id: String,
    pub section: &'static str,
    pub key: &'static str,
    /// English, as the engine's table has it.
    pub label: &'static str,
    /// What it does, where the table says it (Scuba Private's own options and [`MORE`]).
    pub about: &'static str,
    /// "graphics", "display", "controls", "overlay", "experimental", "before_start", "advanced" (the title's own
    /// fields), "achievements" or, of Scuba Private's own, "monitor", "game", "performance", "ray_tracing",
    /// "controller", "picture", "memory".
    pub group: &'static str,
    /// "standard", "experimental" or "raw".
    pub tier: &'static str,
    /// "switch" (off, on), "choice", "number" (from `min` to `max` by `step`) or "text".
    pub kind: &'static str,
    /// The words it takes; of a "number", the ones outside its range.
    pub choices: Vec<String>,
    pub min: Option<i64>,
    pub max: Option<i64>,
    pub step: Option<i64>,
    pub unit: &'static str,
    /// "" for the title's own fields: what the title sets.
    pub default: &'static str,
    pub value: String,
    /// The file says it (`value` is not merely the default).
    pub set: bool,
    /// What the file holds when the option does not take it: the default is used.
    pub refused: Option<String>,
    /// "live" (at once), "frame_reset" (a short black screen) or "restart" (the next start).
    pub when: &'static str,
    /// Only this window has it: it is decided before the engine's menu exists.
    pub launcher_only: bool,
    /// The variable of `[overrides]` that wins over it.
    pub overridden_by: Option<String>,
    /// Why it does nothing on this card ([`fit::on_card`]).
    pub no_use: &'static str,
    /// The option, and its word, that keeps it from doing anything now ([`fit::idle`]).
    pub idle: Option<(String, String)>,
    /// The variable that takes the option's own words for one start: what a benchmark compares it with.
    pub variable: Option<&'static str>,
}

fn row(def: Def, doc: &UnifiedDoc, pc: &Pc) -> Row {
    let texts = |c: &[scuba_settings_core::registry::Choice]| c.iter().map(|c| c.text.to_string()).collect::<Vec<_>>();
    let switch = || ("switch", vec!["off".to_string(), "on".to_string()]);
    let kind = match def {
        Def::Main(d) => d.kind,
        Def::Own(d) => d.kind,
        Def::More(d) => d.kind,
        Def::Raw(d) if d.kind == BlockKind::Bool => Kind::Bool,
        Def::Raw(d) => Kind::Enum(d.choices),
    };
    let (mut min, mut max, mut step, mut unit) = (None, None, None, "");
    let (kind, choices) = match kind {
        Kind::Bool => switch(),
        Kind::Enum(c) => ("choice", texts(c)),
        Kind::FloatStep { values } => ("choice", values.iter().map(f64::to_string).collect()),
        Kind::Text => ("text", Vec::new()),
        Kind::IntRange { min: a, max: b, step: s, unit: u } => {
            (min, max, step, unit) = (Some(a), Some(b), Some(s), u);
            // A first-person view of 0 degrees is the title's own.
            let outside = def.default().parse::<i64>().ok().filter(|n| !(a..=b).contains(n));
            ("number", outside.map(|n| n.to_string()).into_iter().collect())
        }
    };
    let group = match def {
        Def::Raw(_) => "advanced",
        Def::More(_) => "achievements",
        Def::Main(d) => match d.tab {
            Tab::Graphics => "graphics",
            Tab::DisplayHdr => "display",
            Tab::Controls => "controls",
            Tab::OverlayHud => "overlay",
            Tab::Experimental => "experimental",
            Tab::PreLaunch => "before_start",
        },
        Def::Own(d) => match d.group {
            own::Group::Monitor => "monitor",
            own::Group::Game => "game",
            own::Group::Performance => "performance",
            own::Group::RayTracing => "ray_tracing",
            own::Group::Controller => "controller",
            own::Group::Picture => "picture",
            own::Group::Memory => "memory",
        },
    };
    let held = doc.get(def.section(), def.key());
    let word = held.and_then(|v| def.word(v));
    // A picture mode counts only while every option of its set still has its word.
    let word = if def.is_picture_mode() { word.map(|_| def.read(doc)).filter(|w| w != def.default()) } else { word };
    let refused = held.filter(|v| def.word(v).is_none());
    Row {
        id: def.id(),
        section: def.section(),
        key: def.key(),
        label: def.label(),
        about: match def {
            Def::Own(d) => d.about,
            Def::More(d) => d.about,
            _ => "",
        },
        group,
        tier: match def {
            Def::Raw(_) => "raw",
            Def::Main(d) if d.tier == Tier::Experimental => "experimental",
            _ => "standard",
        },
        kind,
        choices,
        min,
        max,
        step,
        unit,
        default: def.default(),
        refused: refused.map(|v| v.scalar_text().unwrap_or_else(|| "?".into())),
        set: word.is_some(),
        value: word.unwrap_or_else(|| def.default().into()),
        when: match def.when() {
            When::Live => "live",
            When::FrameReset => "frame_reset",
            When::Restart => "restart",
        },
        launcher_only: matches!(def, Def::Main(d) if d.surface == Surface::LauncherOnly),
        overridden_by: variables(def).into_iter().find(|v| override_of(doc, v).is_some()).map(str::to_string),
        no_use: fit::on_card(&def.id(), pc),
        idle: fit::idle(&def.id(), doc),
        variable: if let Def::Own(d) = def { d.env.filter(|e| e.starts_with("SCUBA_")) } else { None },
    }
}

/// Every option the window offers, as `doc` has it.
pub fn rows(doc: &UnifiedDoc, pc: &Pc) -> Vec<Row> {
    shown().map(|d| row(d, doc, pc)).collect()
}

/// A change F10 (or the player, by hand) made to the file.
#[derive(Serialize, Debug, PartialEq)]
pub struct Outside {
    pub id: String,
    pub label: String,
    pub before: String,
    pub after: String,
}

fn outside(home: &Home, doc: &UnifiedDoc) -> Vec<Outside> {
    if !seen_file(home).is_file() {
        return Vec::new();
    }
    let Ok(known) = load(&seen_file(home)) else { return Vec::new() };
    let mut out = Vec::new();
    for d in diff(&known, doc) {
        if let Some((before, after)) = d.words() {
            out.push(Outside { id: format!("{}.{}", d.section, d.key), label: at(&d.section, &d.key).map_or(d.key, |d| d.label().into()), before, after });
        }
    }
    out
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct PresetRow {
    pub name: String,
    /// "builtin" (the engine's) or "own" (one the player brought or saved).
    pub kind: &'static str,
    /// How many options it sets.
    pub options: usize,
}

#[derive(Serialize, Debug)]
pub struct Feature {
    pub key: &'static str,
    pub asked: String,
    pub gives: String,
    /// "on", "off", "adjusted", "blocked" or "override".
    pub state: &'static str,
    /// Why it is adjusted or blocked, in the engine's English words, or the variable that wins.
    pub why: String,
}

/// Everything the settings pages show.
#[derive(Serialize, Debug)]
pub struct View {
    pub path: String,
    /// An engine runs with the file: it is shown, and not written.
    pub running: bool,
    pub rows: Vec<Row>,
    /// `[overrides]`: variables that win over the options.
    pub variables: Vec<(String, String)>,
    /// The preset the options are, or "custom".
    pub preset: String,
    pub presets: Vec<PresetRow>,
    /// What F10 changed since the window last showed it ([`seen`]).
    pub outside: Vec<Outside>,
    /// What [`undo`] would take back: the kind of change and its options.
    pub undo: Option<(String, Vec<String>)>,
    /// What the upscaling, frame generation and latency choices really give on this card.
    pub pipeline: Vec<Feature>,
    /// What was brought over from the settings of earlier engines, the first time.
    pub brought: Option<crate::carry::Report>,
    /// The screens `display.monitor` can name.
    pub monitors: Vec<fit::Monitor>,
}

pub fn view(home: &Home, doc: &UnifiedDoc, pipeline: &EffectivePipeline, pc: &Pc) -> View {
    let undo: Option<Undo> = std::fs::read(undo_file(home)).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let active = presets::detect_active_preset(doc, &*presets::BUILTIN_PRESETS);
    View {
        path: path(home).display().to_string(),
        running: in_use(&path(home)),
        rows: rows(doc, pc),
        variables: doc.section(OVERRIDES).map(|(k, v)| (k.to_string(), v.scalar_text().unwrap_or_default())).collect(),
        preset: if active == "Custom" { "custom".into() } else { active.into() },
        presets: list_presets(home),
        outside: outside(home, doc),
        undo: undo.map(|u| (u.what, u.keys.iter().map(|(s, k)| format!("{s}.{k}")).collect())),
        pipeline: features(pipeline),
        brought: crate::carry::report(home),
        monitors: fit::monitors(),
    }
}

// ---- presets ----

fn builtin(name: &str) -> Option<&'static Preset> {
    presets::BUILTIN_PRESETS.iter().find(|p| p.name == name)
}

/// Scuba Private's own options a preset file carries: those that change what is drawn.
fn portable(def: &'static OwnDef) -> bool {
    def.key != own::PICTURE_MODE && (Def::Own(def).quality() || matches!(def.key, "crowd_density" | "traffic_density" | "dark_edges"))
}

/// A preset as its file holds it: its name, and its options with Scuba Private's own among them.
fn read_preset(text: &str) -> Result<(String, Preset, Vec<String>), String> {
    let doc = UnifiedDoc::parse(text);
    let mut ours = UnifiedDoc::new();
    for def in OWN.iter().filter(|d| portable(d)) {
        if let Some(v) = doc.get(own::SECTION, def.key) {
            let word = Def::Own(def).word(v).ok_or_else(|| format!("settings_value:{}.{}", own::SECTION, def.key))?;
            ours.set(own::SECTION, def.key, word.as_str());
        }
    }
    let named = doc.get("meta", "name").and_then(UnifiedValue::as_str).unwrap_or("Imported").to_string();
    let (mut preset, left) = match presets::import_preset(text) {
        Ok(found) => (found.preset, found.stripped_keys),
        Err(presets::PresetError::Empty) if ours.section(own::SECTION).next().is_some() => (Preset::new(named.clone(), UnifiedDoc::new()), Vec::new()),
        Err(presets::PresetError::Empty) => return Err("preset_empty".into()),
        Err(e) => return Err(format!("preset_wrong:{e}")),
    };
    for (key, v) in ours.section(own::SECTION) {
        preset.settings.set(own::SECTION, key, v.clone());
    }
    let left = left.into_iter().filter(|k| !ours.section(own::SECTION).any(|(o, _)| *k == format!("{}.{o}", own::SECTION))).collect();
    Ok((named, preset, left))
}

fn preset_text(path: &Path) -> Result<String, String> {
    let most = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if !most.is_file() || most.len() > PRESET_MOST {
        return Err("preset_wrong:size".into());
    }
    std::fs::read_to_string(path).map_err(|e| e.to_string())
}

fn options_of(p: &Preset) -> usize {
    all().filter(|d| p.settings.get(d.section(), d.key()).is_some()).count()
}

fn saved_presets(home: &Home) -> Vec<(PathBuf, String, Preset)> {
    let mut out: Vec<_> = std::fs::read_dir(preset_dir(home))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "toml"))
        .filter_map(|p| read_preset(&preset_text(&p).ok()?).ok().map(|(name, preset, _)| (p, name, preset)))
        .collect();
    out.sort_by_cached_key(|(_, name, _)| name.to_lowercase());
    out
}

fn list_presets(home: &Home) -> Vec<PresetRow> {
    let engines = presets::BUILTIN_PRESETS.iter().map(|p| PresetRow { name: p.name.clone(), kind: "builtin", options: options_of(p) });
    engines.chain(saved_presets(home).into_iter().map(|(_, name, p)| PresetRow { name, kind: "own", options: options_of(&p) })).collect()
}

/// Puts a preset over the options: one of the engine's resets every graphics option it does not set, one of
/// the player's changes only what it names.
pub fn apply(home: &Home, name: &str) -> Result<(), String> {
    let ours = builtin(name);
    let preset = match ours {
        Some(p) => p.clone(),
        None => saved_presets(home).into_iter().find(|(_, n, _)| n == name).ok_or("preset_none")?.2,
    };
    keep_copy(home);
    edit(home, &format!("preset:{name}"), |doc| {
        // As [`Def::set`]; the fields the preset itself names come after.
        for key in presets::GOVERNING {
            if let Some(word) = preset.settings.get(own::SECTION, key).and_then(UnifiedValue::as_str) {
                presets::clear_governed(doc, key, word);
            }
        }
        presets::apply_preset(doc, &preset);
        if ours.is_some() {
            for def in OWN.iter().filter(|d| Def::Own(d).quality()) {
                doc.remove(own::SECTION, def.key);
            }
        }
        doc.set("meta", "profile", if ours.is_some() { name } else { "custom" });
        Ok(())
    })
}

/// The present options as a preset file, without anything of this PC or the player.
fn preset_of(home: &Home, name: &str) -> Result<String, String> {
    let doc = load(&path(home))?;
    let mut out = UnifiedDoc::parse(&presets::export_preset(&doc, name));
    for def in OWN.iter().filter(|d| portable(d)) {
        if doc.get(own::SECTION, def.key).is_some() {
            out.set(own::SECTION, def.key, def.read(&doc));
        }
    }
    Ok(out.to_toml())
}

/// Writes the present options as the preset file `to`.
pub fn export(home: &Home, name: &str, to: &Path) -> Result<(), String> {
    home::write_atomic(to, preset_of(home, name)?.as_bytes())
}

/// Keeps the present options in the player's list under `name`.
pub fn save_preset(home: &Home, name: &str) -> Result<ImportedPreset, String> {
    take(home, &preset_of(home, name)?)
}

#[derive(Serialize, Debug, PartialEq)]
pub struct ImportedPreset {
    pub name: String,
    pub options: usize,
    /// Keys of the file that a preset may not carry, left out.
    pub left: Vec<String>,
}

/// Takes a preset file into the player's list, under a name of its own; [`apply`] uses it.
pub fn import(home: &Home, from: &Path) -> Result<ImportedPreset, String> {
    take(home, &preset_text(from)?)
}

fn take(home: &Home, text: &str) -> Result<ImportedPreset, String> {
    let (named, preset, left) = read_preset(text)?;
    let plain: String = named.chars().filter(|c| c.is_alphanumeric() || " -_.()".contains(*c)).take(60).collect();
    let plain = plain.trim().trim_matches('.').to_string();
    let plain = if plain.is_empty() { "Imported".to_string() } else { plain };
    let taken: Vec<String> = list_presets(home).into_iter().map(|p| p.name.to_lowercase()).chain(["custom".into()]).collect();
    let name = std::iter::once(plain.clone()).chain((2..).map(|n| format!("{plain} ({n})"))).find(|n| !taken.contains(&n.to_lowercase())).unwrap_or(plain);
    let mut doc = preset.settings.clone();
    doc.set("meta", "name", name.as_str());
    home::write_atomic(&preset_dir(home).join(format!("{name}.toml")), doc.to_toml().as_bytes())?;
    Ok(ImportedPreset { name, options: options_of(&preset), left })
}

/// Forgets a preset of the player's; the settings stay.
pub fn forget_preset(home: &Home, name: &str) -> Result<(), String> {
    let (file, ..) = saved_presets(home).into_iter().find(|(_, n, _)| n == name).ok_or("preset_none")?;
    std::fs::remove_file(file).map_err(|e| e.to_string())
}

// ---- what the choices give on this card ----

fn arch(a: crate::gpu::Arch) -> NvidiaArch {
    use crate::gpu::Arch;
    match a {
        Arch::Blackwell => NvidiaArch::Blackwell50,
        Arch::Ada => NvidiaArch::Ada40,
        Arch::Ampere => NvidiaArch::Ampere30,
        Arch::Turing => NvidiaArch::Turing20,
        Arch::TuringGtx | Arch::Older | Arch::Unknown => NvidiaArch::Older,
    }
}

/// What the engine in `root` would make of the file's choices here, by its own resolver. `unlocker`: a start
/// puts the player's MFG Unlocker beside it.
pub fn effective(root: &Path, doc: &UnifiedDoc, pc: &crate::gpu::Pc, unlocker: bool) -> EffectivePipeline {
    let dir = |name: &str| override_of(doc, name).filter(|v| !v.trim().is_empty()).map(|v| root.join(v.trim()));
    let nr = dir("SCUBA_DLSS_NR_PATH").or_else(|| dir("SCUBA_DLSS_NR_DIR"));
    let mut dlls = pipeline::probe_install_dlls_with_overrides(root, dir("SCUBA_STREAMLINE_DIR").as_deref(), dir("SCUBA_DLSS_PATH").as_deref(), nr.as_deref());
    dlls.has_external_mfg_dll |= unlocker;
    let caps = pipeline::normalize_caps(&RawHardwareProbe {
        vendor_id: pc.card.as_ref().map(|c| c.vendor),
        nvidia_arch: pc.card.as_ref().filter(|c| c.vendor == crate::gpu::NVIDIA).map(|c| arch(c.arch)),
        vram_mib: pc.card.as_ref().map_or(0, |c| c.vram_mb as u32),
        hags_registry_value: pc.hags,
        is_windows_11_or_newer: pc.windows.split('.').next().and_then(|b| b.parse::<u32>().ok()).is_some_and(|b| b >= 22_000),
        dlls,
        hdr_capable: None,
        vrr_capable: None,
        refresh_hz: (pc.refresh > 0).then_some(pc.refresh),
    });
    pipeline::resolve_pipeline(&pipeline::resolve_pipeline_intent(doc, |name| override_of(doc, name)), &caps)
}

fn features(p: &EffectivePipeline) -> Vec<Feature> {
    [
        ("upscaler", &p.upscaler),
        ("ray_reconstruction", &p.ray_reconstruction),
        ("frame_generation", &p.frame_gen),
        ("mfg_unlocker", &p.mfg_unlocker),
        ("dlss_nr", &p.dlss5_nr),
        ("latency", &p.latency),
        ("frame_warp", &p.frame_warp),
        ("hdr", &p.hdr),
    ]
    .into_iter()
    .map(|(key, t)| {
        let (state, why) = match &t.status {
            FeatureStatus::Active => ("on", String::new()),
            FeatureStatus::Off => ("off", String::new()),
            FeatureStatus::Adjusted { reason } => ("adjusted", reason.clone()),
            FeatureStatus::Blocked { reason, .. } => ("blocked", reason.clone()),
            FeatureStatus::OverriddenByEnv { env_var } => ("override", env_var.clone()),
        };
        Feature { key, asked: t.requested.clone(), gives: t.effective.clone(), state, why }
    })
    .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::{features, Arch, Card, Pc, NVIDIA};
    use crate::home::scratch::Scratch;

    fn to(id: &str, value: &str) -> Change {
        Change { id: id.into(), value: Some(value.into()) }
    }
    fn now(home: &Home) -> UnifiedDoc {
        load(&path(home)).unwrap()
    }
    fn word(home: &Home, id: &str) -> String {
        find(id).unwrap().read(&now(home))
    }
    fn pc(arch: Arch) -> Pc {
        let card = Card { name: "NVIDIA GeForce".into(), vendor: NVIDIA, arch, vram_mb: 8018, feature_level_12: true, mesh_shaders: true, ray_tracing: 11, ..Card::default() };
        Pc { features: features(Some(&card), Some(true)), card: Some(card), hags: Some(true), ..Pc::default() }
    }
    fn seen_now(home: &Home) -> View {
        let doc = now(home);
        view(home, &doc, &effective(Path::new("nowhere"), &doc, &pc(Arch::Ampere), false), &pc(Arch::Ampere))
    }

    /// Every option of the engine's three tables is listed once, with words the file takes.
    #[test]
    fn every_option_is_listed_and_takes_its_own_words() {
        let doc = UnifiedDoc::new();
        let rows: Vec<Row> = all().map(|d| row(d, &doc, &pc(Arch::Ampere))).collect();
        assert_eq!(rows.len(), REGISTRY.len() + OWN.len() + MORE.len() + RAW_BLOCK_REGISTRY.len());
        assert_eq!(shown().count(), rows.len() - LEFT_OUT.len(), "each one left out is an option");
        let mut ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), rows.len(), "an id twice");
        for r in &rows {
            let def = find(&r.id).unwrap();
            assert!(!r.set && r.refused.is_none() && r.value == r.default && !r.label.is_empty(), "{}", r.id);
            assert_eq!(r.kind == "number", r.min.is_some() && r.max.is_some() && r.step.is_some(), "{}", r.id);
            let numbers = r.min.into_iter().chain(r.max).map(|n| n.to_string());
            for text in r.choices.iter().cloned().chain(numbers).chain((!r.default.is_empty()).then(|| r.default.to_string())) {
                let v = def.value(&text).unwrap_or_else(|| panic!("{}: {text}", r.id));
                assert_eq!(def.word(&v).as_deref(), Some(text.as_str()), "{}", r.id);
            }
            // The engine reads every word of its retired blend as the only one left.
            assert!(r.kind == "text" || r.id == "graphics.rr_rt_blend" || def.value("banana").is_none(), "{}", r.id);
        }
        let of = |id: &str| rows.iter().find(|r| r.id == id).unwrap();
        assert_eq!((of("display.hdr_paper_white").min, of("display.hdr_paper_white").unit), (Some(80), "nits"));
        assert_eq!((of("meta.console").group, of("meta.console").launcher_only), ("before_start", true));
        assert_eq!((of("scuba.monitor").group, of("scuba.monitor").when), ("monitor", "live"));
        assert_eq!((of("raw_block.tree_quality").tier, of("raw_block.tree_quality").default), ("raw", ""));
    }

    #[test]
    fn a_change_is_kept_can_go_back_and_be_undone() {
        let s = Scratch::new("settings-change");
        let home = &s.0;
        change(home, &[to("graphics.upscaler", "fsr"), to("scuba.crowd_density", "50%"), to("raw_block.tree_quality", "ultra"), to("display.frame_rate", "90")]).unwrap();
        assert_eq!((word(home, "graphics.upscaler"), word(home, "scuba.crowd_density"), word(home, "raw_block.tree_quality"), word(home, "display.frame_rate")), ("fsr".into(), "50%".into(), "ultra".into(), "90".into()));
        assert_eq!(now(home).get("meta", "schema_version"), Some(&UnifiedValue::Int(1)));
        // One wrong word, and nothing of the change is written.
        assert_eq!(change(home, &[to("graphics.vignette", "off"), to("graphics.upscaler", "banana")]).unwrap_err(), "settings_value:graphics.upscaler");
        assert_eq!(change(home, &[to("graphics.nope", "1")]).unwrap_err(), "settings_unknown:graphics.nope");
        assert_eq!(word(home, "graphics.vignette"), "on");
        // An own option at its default is not in the file, as the engine's menu leaves it.
        change(home, &[to("scuba.crowd_density", "100%")]).unwrap();
        assert_eq!(now(home).get("scuba", "crowd_density"), None);
        undo(home).unwrap();
        assert_eq!(word(home, "scuba.crowd_density"), "50%");
        assert_eq!(undo(home).unwrap_err(), "settings_no_undo", "one step back");
        reset(home, &["graphics.upscaler".into(), "display.frame_rate".into()], false).unwrap();
        assert_eq!((word(home, "graphics.upscaler"), word(home, "raw_block.tree_quality")), ("dlss".into(), "ultra".into()));
        reset(home, &[], true).unwrap();
        assert!(all().all(|d| now(home).get(d.section(), d.key()).is_none()));
        undo(home).unwrap();
        assert_eq!((word(home, "raw_block.tree_quality"), word(home, "scuba.crowd_density")), ("ultra".into(), "50%".into()));
    }

    /// The options of the achievements' notices are those the engine reads, with its words and defaults.
    #[test]
    fn the_notice_options_are_the_engines() {
        let source = |path: &str| {
            let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine/crates").join(path);
            std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
        };
        let reads = source("scuba-hle/src/settings/unified_config.rs");
        let words = source("scuba-ingame-ui/src/achievements.rs");
        for d in MORE {
            assert!(reads.contains(&format!("\"achievements\", \"{}\"", d.key)), "{}", d.key);
            if let Kind::Enum(choices) = d.kind {
                assert!(choices.iter().all(|c| words.contains(&format!("=> \"{}\"", c.text))), "{}", d.key);
            }
        }
        let defaults = source("scuba-hle/src/achievements.rs");
        for line in ["toasts: ToastsMode::Auto,", "sound: true,", "volume: 50,", "position: ToastPosition::TopCenter,", "hide_secrets: true,", "progress_toasts: false,"] {
            assert!(defaults.contains(line), "{line}");
        }
    }

    /// Picking a picture mode writes its whole set; an option of the set changed after it leaves the mode.
    #[test]
    fn a_picture_mode_writes_its_set() {
        let s = Scratch::new("settings-picture");
        let home = &s.0;
        change(home, &[to("graphics.fg_multiplier", "2x"), to("display.vsync", "on")]).unwrap();
        change(home, &[to("scuba.picture_mode", "native-1440p")]).unwrap();
        assert_eq!((word(home, "scuba.picture_mode"), word(home, "display.resolution"), word(home, "graphics.scaling_mode")), ("native-1440p".into(), "2560x1440".into(), "1/1".into()));
        assert_eq!((word(home, "graphics.upscaler"), word(home, "graphics.fg_multiplier"), word(home, "display.vsync")), ("off".into(), "off".into(), "on".into()));
        change(home, &[to("graphics.upscaler", "dlss")]).unwrap();
        let v = seen_now(home);
        let picture = v.rows.iter().find(|r| r.id == "scuba.picture_mode").unwrap();
        assert_eq!((picture.value.as_str(), picture.set), ("custom", false));
        // The rest of the same change goes over the set, whatever its order.
        change(home, &[to("graphics.upscaler", "fsr"), to("scuba.picture_mode", "series-x")]).unwrap();
        assert_eq!((word(home, "graphics.upscaler"), word(home, "display.resolution")), ("fsr".into(), "match_monitor".into()));
        undo(home).unwrap();
        assert_eq!((word(home, "graphics.upscaler"), word(home, "display.resolution")), ("dlss".into(), "2560x1440".into()), "the whole set goes back");
    }

    /// Ray tracing off and FPS mode win over what a preset or a picture mode wrote before; a field of the same change
    /// or set afterwards wins over them.
    #[test]
    fn an_option_chosen_over_a_preset_takes_its_fields_back() {
        let s = Scratch::new("settings-governed");
        let home = &s.0;
        let there = |home: &Home, section: &str, key: &str| now(home).get(section, key).is_some();
        apply(home, "high_end_pc").unwrap();
        assert!(there(home, "raw_block", "bvh_quality") && there(home, "graphics", "reflection_quality"));
        change(home, &[to("scuba.ray_tracing", "off"), to("scuba.fps_mode", "on")]).unwrap();
        for field in ["bvh_quality", "rt_directional_shadows", "rt_lod_light_shadows", "rt_dynamic_shadows", "mirror_quality"] {
            assert!(!there(home, "raw_block", field), "{field}");
        }
        assert!(!there(home, "graphics", "reflection_quality") && !there(home, "graphics", "local_shadow_quality"));
        assert!(there(home, "raw_block", "texture_quality"), "the rest of the preset stays");
        assert_eq!((word(home, "meta.profile"), seen_now(home).preset), ("custom".into(), "custom".into()));
        undo(home).unwrap();
        assert_eq!((word(home, "raw_block.bvh_quality"), word(home, "scuba.ray_tracing")), ("ultra+".into(), "full".into()));

        change(home, &[to("scuba.picture_mode", "ps5-pro")]).unwrap();
        change(home, &[to("raw_block.bvh_quality", "high"), to("scuba.ray_tracing", "lite")]).unwrap();
        assert_eq!((word(home, "scuba.ray_tracing"), word(home, "raw_block.bvh_quality")), ("lite".into(), "high".into()), "whatever the order of the change");
        assert!(!there(home, "raw_block", "rt_lod_light_shadows"));
        change(home, &[to("raw_block.rt_dynamic_shadows", "on")]).unwrap();
        change(home, &[to("scuba.ray_tracing", "full")]).unwrap();
        assert_eq!(word(home, "raw_block.rt_dynamic_shadows"), "on", "the game's own takes nothing out");

        // The same from a preset of the player's, which names one of the fields.
        reset(home, &[], true).unwrap();
        change(home, &[to("scuba.ray_tracing", "off"), to("raw_block.rt_dynamic_shadows", "on")]).unwrap();
        save_preset(home, "Mine").unwrap();
        apply(home, "high_end_pc").unwrap();
        apply(home, "Mine").unwrap();
        assert_eq!((word(home, "scuba.ray_tracing"), word(home, "raw_block.rt_dynamic_shadows")), ("off".into(), "on".into()));
        assert!(!there(home, "raw_block", "bvh_quality") && there(home, "raw_block", "texture_quality"));
    }

    /// A change of one add-on says nothing of the others: one that is on because its files are there stays on.
    #[test]
    fn one_add_on_changed_leaves_the_others_unsaid() {
        let s = Scratch::new("settings-addons");
        let home = &s.0;
        change(home, &[to("addons.extra_ids", "abc, CODE123456789012345678901")]).unwrap();
        assert_eq!(now(home).get("addons", "ultimate_edition"), None);
        assert_eq!(word(home, "addons.extra_ids"), "abc, CODE123456789012345678901", "whatever length the engine takes");
        assert_eq!(change(home, &[to("addons.extra_ids", "../../x")]).unwrap_err(), "settings_value:addons.extra_ids");
    }

    /// What F10 writes is said once, is not taken back by an undo made here, and is not lost by a change here.
    #[test]
    fn what_f10_changed_is_noticed_and_kept() {
        let s = Scratch::new("settings-f10");
        let home = &s.0;
        change(home, &[to("graphics.upscaler", "fsr"), to("graphics.vignette", "off")]).unwrap();
        assert!(seen_now(home).outside.is_empty(), "our own change");
        // The engine's menu: two options, one of them ours of before.
        let mut doc = now(home);
        doc.set("graphics", "upscaler", "xess");
        doc.set("scuba", "monitor", "compact");
        save_atomic(path(home), &doc).unwrap();
        let said = |home: &Home| seen_now(home).outside.into_iter().map(|o| (o.id, o.before, o.after)).collect::<Vec<_>>();
        let both = vec![("graphics.upscaler".to_string(), "fsr".to_string(), "xess".to_string()), ("scuba.monitor".to_string(), "off".to_string(), "compact".to_string())];
        assert_eq!(said(home), both);
        // An undo leaves what the menu changed after it.
        undo(home).unwrap();
        assert_eq!((word(home, "graphics.vignette"), word(home, "graphics.upscaler")), ("on".into(), "xess".into()));
        change(home, &[to("display.vsync", "on")]).unwrap();
        assert_eq!(said(home), both, "still to be said after a change here");
        seen(home).unwrap();
        assert!(seen_now(home).outside.is_empty() && word(home, "graphics.upscaler") == "xess");
    }

    /// The way back where the game does not start with a change: what the engine kept, with a copy of the present first.
    #[test]
    fn the_stable_settings_of_the_engine_can_be_put_back() {
        let s = Scratch::new("settings-stable");
        let home = &s.0;
        change(home, &[to("graphics.upscaler", "fsr")]).unwrap();
        assert_eq!((stable_since(home), back_to_stable(home).unwrap_err()), (None, "no_stable".into()));
        let kept = "[graphics]\nupscaler = \"xess\"\n";
        std::fs::write(home.data().join("scuba.stable.toml"), kept).unwrap();
        assert!(stable_since(home).is_some_and(|at| home::now().abs_diff(at) < 60));
        back_to_stable(home).unwrap();
        assert_eq!(std::fs::read_to_string(path(home)).unwrap(), kept);
        assert!(seen_now(home).outside.is_empty(), "this window's own doing");
        let copy = crate::tools::snapshots::list(home).remove(0);
        crate::tools::snapshots::restore(home, &copy.id).unwrap();
        assert_eq!(word(home, "graphics.upscaler"), "fsr", "and the same way back");
        let copies = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine/crates/scuba-hle/src/settings/copies.rs");
        assert!(std::fs::read_to_string(copies).unwrap().contains("with_file_name(\"scuba.stable.toml\")"), "the engine's name for it");
    }

    #[test]
    fn nothing_is_written_while_an_engine_has_the_file() {
        let s = Scratch::new("settings-lock");
        let home = &s.0;
        change(home, &[to("graphics.upscaler", "fsr")]).unwrap();
        let guard = using(&path(home));
        assert!(in_use(&path(home)) && seen_now(home).running);
        assert_eq!(change(home, &[to("graphics.upscaler", "off")]).unwrap_err(), "settings_running");
        assert_eq!(undo(home).unwrap_err(), "settings_running");
        drop(guard);
        // A marker of a process that is gone, or of another program, holds nothing.
        let marker = |pid: u32, started: u64| std::fs::write(lock_path(&path(home)), format!("pid = {pid}\nstarted_unix = {started}\nimage_hint = x\n")).unwrap();
        marker(std::process::id(), home::now());
        assert!(!in_use(&path(home)), "this test is not an engine");
        // A program under an engine's name, started when the marker says.
        let exe = s.0.root.join("scuba-engine-test.exe");
        std::fs::copy(Path::new(&std::env::var("SystemRoot").unwrap()).join("System32").join("ping.exe"), &exe).unwrap();
        let mut child = std::process::Command::new(&exe).args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        marker(child.id(), home::now());
        assert!(in_use(&path(home)));
        marker(child.id(), home::now() - 3600);
        assert!(!in_use(&path(home)), "the number of an earlier process");
        marker(child.id(), home::now());
        end_engine(child.id(), Path::new("C:\\elsewhere"));
        assert!(child.try_wait().unwrap().is_none(), "not one of that folder");
        end_engine(child.id(), &s.0.root);
        child.wait().unwrap();
        assert!(!in_use(&path(home)));
        change(home, &[to("graphics.upscaler", "off")]).unwrap();
    }

    #[test]
    fn an_engine_is_told_from_this_program_by_its_name() {
        for yes in [r"C:\v\scuba-engine.exe", "Scuba-Engine-znver5.exe"] {
            assert!(is_engine(yes), "{yes}");
        }
        for no in ["Scuba-Private-Launcher.exe", r"C:\Scuba-Private-Launcher (1).exe", "game.exe", "scuba-engine.txt", ""] {
            assert!(!is_engine(no), "{no}");
        }
        let boot = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine/crates/scuba-hle/src/settings/boot.rs");
        let boot = std::fs::read_to_string(&boot).unwrap_or_else(|e| panic!("{}: {e}", boot.display()));
        assert!(boot.contains("name.starts_with(\"scuba-engine\") && name.ends_with(\".exe\")") && boot.contains("const START_TOLERANCE_SECS: u64 = 120;"));
    }

    #[test]
    fn a_value_the_engine_does_not_take_is_said_and_lines_that_do_not_read_are_kept() {
        let s = Scratch::new("settings-wrong");
        let home = &s.0;
        std::fs::create_dir_all(home.data()).unwrap();
        std::fs::write(path(home), "[graphics]\nupscaler = \"banana\"\n= broken\n[scuba]\nmonitor = \"huge\"\n[mine]\nown = 1\n").unwrap();
        let v = seen_now(home);
        let of = |id: &str| v.rows.iter().find(|r| r.id == id).unwrap();
        assert_eq!((of("graphics.upscaler").refused.as_deref(), of("graphics.upscaler").value.as_str(), of("graphics.upscaler").set), (Some("banana"), "dlss", false));
        assert_eq!(of("scuba.monitor").refused.as_deref(), Some("huge"));
        change(home, &[to("graphics.vignette", "off")]).unwrap();
        assert_eq!(now(home).get("mine", "own"), Some(&UnifiedValue::Int(1)), "what this version does not know stays");
        let kept = std::fs::read_dir(home.launcher()).unwrap().flatten().find(|e| e.file_name().to_string_lossy().starts_with("scuba.unreadable-")).unwrap();
        assert!(std::fs::read_to_string(kept.path()).unwrap().contains("= broken"));
    }

    #[test]
    fn a_variable_wins_over_its_option_and_the_starts_own_are_refused() {
        let s = Scratch::new("settings-variables");
        let home = &s.0;
        set_variable(home, "scuba_upscaler", Some("fsr")).unwrap();
        set_variable(home, "SCUBA_REFLEX", Some("")).unwrap();
        let v = seen_now(home);
        assert_eq!(v.variables, [("SCUBA_REFLEX".to_string(), String::new()), ("SCUBA_UPSCALER".to_string(), "fsr".to_string())]);
        let by = |id: &str| v.rows.iter().find(|r| r.id == id).unwrap().overridden_by.clone();
        assert_eq!((by("graphics.upscaler").as_deref(), by("graphics.vignette")), (Some("SCUBA_UPSCALER"), None));
        for bad in ["SCUBA_INPUT_SCRIPT", "scuba_bench_scene", "SCUBA_DATA_DIR", "PATH", "SCUBA_X=1", ""] {
            assert!(set_variable(home, bad, Some("1")).unwrap_err().starts_with("switch_refused:"), "{bad}");
        }
        set_variable(home, "SCUBA_UPSCALER", None).unwrap();
        assert_eq!(seen_now(home).variables.len(), 1);
    }

    #[test]
    fn raw_reflections_bring_what_they_need() {
        let s = Scratch::new("settings-rr");
        let home = &s.0;
        change(home, &[to("graphics.upscaler", "fsr")]).unwrap();
        change(home, &[to("graphics.rr_raw", "on")]).unwrap();
        assert_eq!((word(home, "graphics.upscaler"), word(home, "graphics.ray_reconstruction"), word(home, "graphics.rt_ultra")), ("dlss".into(), "on".into(), "crisp".into()));
        undo(home).unwrap();
        assert_eq!((word(home, "graphics.upscaler"), word(home, "graphics.rr_raw")), ("fsr".into(), "off".into()));
        change(home, &[to("graphics.rt_ultra", "max")]).unwrap();
        change(home, &[to("graphics.rr_raw", "on"), to("graphics.ray_reconstruction", "off")]).unwrap();
        assert_eq!((word(home, "graphics.rt_ultra"), word(home, "graphics.ray_reconstruction")), ("max".into(), "off".into()), "said otherwise in the same change");
    }

    #[test]
    fn a_preset_of_the_engine_owns_the_graphics_and_leaves_the_rest() {
        let s = Scratch::new("settings-preset");
        let home = &s.0;
        change(home, &[to("graphics.fg_multiplier", "4x"), to("scuba.fps_mode", "max"), to("controls.kbm_enabled", "off"), to("scuba.monitor", "advanced"), to("raw_block.tree_quality", "low")]).unwrap();
        apply(home, "high_end_pc").unwrap();
        assert_eq!(seen_now(home).preset, "high_end_pc");
        assert_eq!((word(home, "graphics.fg_multiplier"), word(home, "raw_block.texture_quality"), word(home, "raw_block.tree_quality")), ("2x".into(), "ultra".into(), String::new()));
        assert_eq!((word(home, "scuba.fps_mode"), word(home, "controls.kbm_enabled"), word(home, "scuba.monitor")), ("off".into(), "off".into(), "advanced".into()));
        // A graphics option changed after it leaves the preset; one of the player's own does not.
        change(home, &[to("scuba.monitor", "off")]).unwrap();
        assert_eq!(seen_now(home).preset, "high_end_pc");
        change(home, &[to("graphics.upscaler_mode", "native")]).unwrap();
        assert_eq!((seen_now(home).preset, word(home, "meta.profile")), ("custom".into(), "custom".into()));
        assert_eq!(apply(home, "nope").unwrap_err(), "preset_none");
        // The option of the table that names the preset is the same thing.
        change(home, &[to("meta.profile", "series_s")]).unwrap();
        assert_eq!((seen_now(home).preset, word(home, "meta.console")), ("series_s".into(), "series-s".into()));
        undo(home).unwrap();
        assert_eq!(word(home, "graphics.upscaler_mode"), "native", "a preset goes back whole");
    }

    #[test]
    fn a_preset_file_carries_the_options_and_nothing_of_the_pc() {
        let s = Scratch::new("settings-preset-file");
        let home = &s.0;
        change(home, &[to("graphics.upscaler", "xess"), to("scuba.draw_scale", "60%"), to("scuba.traffic_density", "50%"), to("scuba.pad_a", "B"), to("display.monitor", "DISPLAY2")]).unwrap();
        set_variable(home, "SCUBA_DLSS_PATH", Some("D:\\mine")).unwrap();
        let file = s.0.root.join("shared.toml");
        export(home, "Mine: fast", &file).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("draw_scale = \"60%\"") && !text.contains("pad_a") && !text.contains("mine") && !text.contains("DISPLAY2"), "{text}");
        reset(home, &[], true).unwrap();
        let got = import(home, &file).unwrap();
        assert_eq!((got.name.as_str(), got.options, got.left.is_empty()), ("Mine fast", 4, true), "the upscaler, Ray Reconstruction beside it, and two of ours");
        assert_eq!(import(home, &file).unwrap().name, "Mine fast (2)");
        assert_eq!(word(home, "graphics.upscaler"), "dlss", "taken into the list, not applied");
        apply(home, "Mine fast").unwrap();
        assert_eq!((word(home, "graphics.upscaler"), word(home, "scuba.draw_scale"), word(home, "scuba.traffic_density")), ("xess".into(), "60%".into(), "50%".into()));
        assert_eq!(seen_now(home).presets.iter().filter(|p| p.kind == "own").count(), 2);
        // The present options, kept under a name of the player's.
        change(home, &[to("graphics.upscaler", "fsr")]).unwrap();
        assert_eq!(save_preset(home, "Evening").unwrap().name, "Evening");
        change(home, &[to("graphics.upscaler", "off")]).unwrap();
        apply(home, "Evening").unwrap();
        assert_eq!(word(home, "graphics.upscaler"), "fsr");
        forget_preset(home, "Evening").unwrap();
        forget_preset(home, "Mine fast (2)").unwrap();
        assert_eq!(forget_preset(home, "high_end_pc").unwrap_err(), "preset_none");
        // Files that are not presets.
        std::fs::write(&file, "[graphics]\nupscaler = \"banana\"\n").unwrap();
        assert!(import(home, &file).unwrap_err().starts_with("preset_wrong:"));
        std::fs::write(&file, "[overrides]\nSCUBA_X = \"1\"\n").unwrap();
        assert_eq!(import(home, &file).unwrap_err(), "preset_empty");
        std::fs::write(&file, "[meta]\nname = \"..\\\\..\\\\x\"\n[scuba]\nfps_mode = \"on\"\nmonitor = \"compact\"\n").unwrap();
        let ours = import(home, &file).unwrap();
        assert_eq!((ours.options, preset_dir(home).join(format!("{}.toml", ours.name)).is_file()), (1, true), "{ours:?}");
        assert!(!s.0.root.join("x.toml").exists());
    }

    /// The engine's own resolver says what a choice gives here.
    #[test]
    fn the_window_says_what_a_choice_gives_on_this_card() {
        let s = Scratch::new("settings-pipeline");
        let home = &s.0;
        change(home, &[to("graphics.fg_multiplier", "4x"), to("graphics.ray_reconstruction", "on")]).unwrap();
        let v = seen_now(home);
        let of = |key: &str| v.pipeline.iter().find(|f| f.key == key).unwrap();
        assert_eq!((of("upscaler").state, of("ray_reconstruction").state), ("on", "on"));
        assert_eq!((of("frame_generation").state, of("frame_generation").gives.as_str()), ("adjusted", "fsr 2x"), "an RTX 30 without the unlocker");
        set_variable(home, "SCUBA_UPSCALER", Some("fsr")).unwrap();
        assert_eq!(seen_now(home).pipeline[0].state, "override");
    }
}