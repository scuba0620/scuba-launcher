// SPDX-License-Identifier: GPL-3.0-or-later
//! What Scuba adds to the launcher it is made from: the DLSS 5 color fix (an add-on this program carries and
//! puts in its own `mods` folder), the engine built from this repository, and bringing a player's saves, settings and
//! files over from Scuba Private 1, which is only read.

use crate::home::{self, Config, Home};
use crate::{cachesize, engine};
use serde::Serialize;
use std::path::{Path, PathBuf};

pub const FIX_DLL: &str = "scuba-dlss5.dll";
const FIX_INI: &str = "scuba-dlss5.ini";
const FIX_LOG: &str = "scuba-dlss5.log";
const DLL: &[u8] = include_bytes!("../addon/scuba-dlss5.dll");
const INI: &[u8] = include_bytes!("../addon/scuba-dlss5.ini");
/// Scuba Private 1's folder in the local application data, and the names it has there. (keep-name)
const FIRST: &str = "ScubaPrivate";
const FIRST_SETTINGS: &str = "suspect.toml";
const FIRST_CACHE: &str = "suspect-cache-2";

/// Puts the color fix in `mods`, or takes it out. Its settings file stays: the player may have changed it.
pub fn settle_fix(home: &Home, on: bool) -> Result<(), String> {
    let dir = home.mods();
    let dll = dir.join(FIX_DLL);
    if !on {
        return match std::fs::remove_file(&dll) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{FIX_DLL}: {e}")),
            _ => Ok(()),
        };
    }
    if std::fs::read(&dll).ok().as_deref() != Some(DLL) {
        home::write_atomic(&dll, DLL)?;
    }
    let ini = dir.join(FIX_INI);
    // Settings nobody changed since 2.1.12 or before are made new: their key, F7, was also the first person view's.
    if !ini.exists() || std::fs::read_to_string(&ini).is_ok_and(|text| former(&text)) {
        home::write_atomic(&ini, INI)?;
    }
    Ok(())
}

/// Whether the color fix's settings are still those Scuba wrote up to 2.1.12.
fn former(text: &str) -> bool {
    let mut set: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')).collect();
    set.sort_unstable();
    set == ["[dlss5]", "brightness=0.18", "enabled=1", "max_change=2.5", "strength=1.0", "toggle_key=7", "toggle_sound=1"]
}

/// Tells the engine to draw Odin in place of Scuba (`scuba-ingame-ui`, logo.rs).
pub const ODIN: &str = "SCUBA_ODIN";

/// The variables Scuba gives a start with mods.
///
/// The engine hooks the game's `PLAYER_PED_ID` for its bug reports. A mod's script thread starts from the same
/// place and does not hook it where another already has: its commands and the settings it restores then never run
/// ("6820 commands bound, hook failed" in its log). Without the engine's hook a bug report has no position in it.
pub fn variables(cfg: &Config) -> impl Iterator<Item = (String, String)> {
    let live = cfg.live_switches.then_some(("SCUBA_LIVE_SWITCHES", "1"));
    [("SCUBA_NO_SPAWN_SPOT_HOOK", "1")].into_iter().chain(live).map(|(name, value)| (name.to_string(), value.to_string()))
}

/// The mark in the tag of an engine `scripts/scuba-engine.ps1` built from `engine/`.
const BUILT: &str = "-scuba.";

/// A newly built engine is chosen once; after that the choice is the player's.
pub fn choose_built(home: &Home) {
    let newest = engine::installed(home).into_iter().filter(|i| i.tag.contains(BUILT) && i.missing.is_empty()).max_by_key(|i| i.installed);
    let Some(built) = newest else { return };
    let mut cfg = Config::load(home);
    if cfg.built_engine != built.tag {
        cfg.selected.clone_from(&built.tag);
        cfg.built_engine = built.tag;
        let _ = cfg.save(home);
    }
}

/// What the fix wrote in the last game: "working", "failed", "waiting" (DLSS 5 never ran) or "" (no game yet).
fn fix_said(home: &Home) -> &'static str {
    let Ok(log) = std::fs::read_to_string(home.mods().join(FIX_LOG)) else { return "" };
    if log.contains("FAILED") || log.contains("evaluation failed") || log.contains("hooking failed") {
        "failed"
    } else if log.contains("working:") {
        "working"
    } else {
        "waiting"
    }
}

/// Scuba Private 1, when it has something to bring.
fn first() -> Option<Home> {
    let root = home::local_app_data().ok()?.join(FIRST);
    root.join("data").is_dir().then_some(Home { root })
}

/// A settings file of Scuba Private 1 with this one's names: the section, and the variables in it.
fn renamed(text: &str) -> String {
    text.replace("SUSPECT", "SCUBA").replace("suspect", "scuba")
}

#[derive(Serialize)]
pub struct State {
    pub fix: bool,
    /// DLSS 5 and frame generation are switched in the game, and the chosen engine can do it.
    pub live: bool,
    pub live_engine: bool,
    pub fix_said: &'static str,
    /// Scuba Private 1 is there and was not brought yet; `played`: there were games here since.
    pub can_bring: bool,
    pub played: bool,
    /// Its settings were not brought yet.
    pub settings: bool,
    pub bring_bytes: u64,
    pub bring_shaders: u64,
}

/// Written once everything was brought: it is offered only once.
fn brought(home: &Home) -> PathBuf {
    home.launcher().join("brought-from-1.txt")
}

/// Written once the settings alone were brought.
fn settings_brought(home: &Home) -> PathBuf {
    home.launcher().join("settings-from-1.txt")
}

/// Brings only the settings of Scuba Private 1: the saves and the rest here stay as they are.
pub fn bring_settings(home: &Home) -> Result<(), String> {
    bring_settings_from(&first().ok_or("bring_none")?, home)
}

fn bring_settings_from(from: &Home, home: &Home) -> Result<(), String> {
    let text = std::fs::read_to_string(from.data().join(FIRST_SETTINGS)).map_err(|_| "bring_none")?;
    crate::settings::bring(home, &renamed(&text))?;
    home::write_atomic(&settings_brought(home), home::now().to_string().as_bytes())
}

/// Where what was here before the copy is kept.
fn before(home: &Home) -> PathBuf {
    home.launcher().join("before-bring")
}

/// Puts aside what is here already: the launcher writes settings at its first start, and there may have been a game.
/// A copy that was cut short and is started again finds it done.
fn put_aside(home: &Home, shaders: bool) -> Result<(), String> {
    let (kept, making) = (before(home), home.launcher().join("before-bring.part"));
    if kept.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(&making).map_err(|e| e.to_string())?;
    let mut here = vec![(home.data(), "data"), (home.launcher().join("settings-undo.json"), "settings-undo.json"), (home.launcher().join("settings-seen.toml"), "settings-seen.toml")];
    if shaders {
        here.push((cachesize::toml_cache_in(&home.root), "shader-cache"));
    }
    for (path, name) in here {
        if path.exists() {
            std::fs::rename(&path, making.join(name)).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    if home.config_file().exists() {
        std::fs::copy(home.config_file(), making.join("config.json")).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&making, &kept).map_err(|e| e.to_string())
}

pub fn state(home: &Home, cfg: &Config) -> State {
    let mut s = State { fix: cfg.dlss5_fix, live: cfg.live_switches, live_engine: engine::chosen(home, cfg).is_some(), fix_said: fix_said(home), can_bring: false, played: false, settings: false, bring_bytes: 0, bring_shaders: 0 };
    if let Some(from) = first().filter(|_| !brought(home).exists()) {
        s.settings = from.data().join(FIRST_SETTINGS).is_file() && !settings_brought(home).exists();
        s.played = home.launcher().join("sessions.json").exists();
        let files = plan(&from, home, false);
        s.can_bring = !files.is_empty();
        s.bring_bytes = files.iter().map(|f| f.2).sum();
        s.bring_shaders = plan(&from, home, true).iter().map(|f| f.2).sum::<u64>() - s.bring_bytes;
    }
    s
}

/// Every file below `from`, without following links.
fn walk(from: &Path, to: &Path, skip: &dyn Fn(&str) -> bool, out: &mut Vec<(PathBuf, PathBuf, u64)>) {
    let Ok(list) = std::fs::read_dir(from) else { return };
    for entry in list.flatten() {
        let name = entry.file_name();
        let (Ok(kind), Ok(meta)) = (entry.file_type(), entry.metadata()) else { continue };
        if kind.is_symlink() || skip(&name.to_string_lossy()) {
            continue;
        }
        if kind.is_dir() {
            walk(&entry.path(), &to.join(&name), skip, out);
        } else if kind.is_file() {
            out.push((entry.path(), to.join(&name), meta.len()));
        }
    }
}

/// What is brought: from, to and size. The engine is not: this one's own is built.
fn plan(from: &Home, to: &Home, shaders: bool) -> Vec<(PathBuf, PathBuf, u64)> {
    let mut files = Vec::new();
    walk(&from.data(), &to.data(), &|n| n.ends_with(".running") || n.ends_with(".part") || n.ends_with(".owner"), &mut files);
    walk(&from.mods(), &to.mods(), &|n| n.ends_with(".log") || n == FIX_DLL, &mut files);
    walk(&from.launcher().join("saves"), &to.launcher().join("saves"), &|_| false, &mut files);
    for (_, dst, _) in &mut files {
        if dst.file_name().is_some_and(|n| n == FIRST_SETTINGS) {
            dst.set_file_name("scuba.toml");
        }
    }
    if shaders {
        // The game's unpacked files (`dstorage`) are left: the engine writes its own as it plays.
        let leave = |n: &str| n == "dstorage" || n.ends_with(".part");
        walk(&from.root.join(FIRST_CACHE), &cachesize::toml_cache_in(&to.root), &leave, &mut files);
    }
    files
}

/// Copies what Scuba Private 1 has of the player's. It is only read, and what is here already is put aside.
pub fn bring(home: &Home, shaders: bool, say: &dyn Fn(u64, u64)) -> Result<(), String> {
    bring_from(&first().ok_or("bring_none")?, home, shaders, say)
}

fn bring_from(from: &Home, home: &Home, shaders: bool, say: &dyn Fn(u64, u64)) -> Result<(), String> {
    if brought(home).exists() {
        return Err("bring_not_fresh".into());
    }
    let files = plan(from, home, shaders);
    let total: u64 = files.iter().map(|f| f.2).sum();
    std::fs::create_dir_all(&home.root).map_err(|e| e.to_string())?;
    if crate::gpu::free_gb(&home.root).is_some_and(|gb| gb < (total >> 30) + 5) {
        return Err("bring_space".into());
    }
    put_aside(home, shaders)?;
    // The settings file goes last, and the mark that all of it is here after it: a copy cut short can be started again.
    let settings = home.data().join("scuba.toml");
    let mut done = 0;
    let (last, others): (Vec<_>, Vec<_>) = files.into_iter().partition(|f| f.1 == settings);
    for (src, dst, size) in others {
        if std::fs::metadata(&dst).ok().map(|m| m.len()) != Some(size) {
            std::fs::create_dir_all(dst.parent().ok_or("no folder")?).map_err(|e| e.to_string())?;
            std::fs::copy(&src, &dst).map_err(|e| format!("{}: {e}", src.file_name().unwrap_or_default().to_string_lossy()))?;
            unlock(&dst);
        }
        done += size;
        say(done, total);
    }
    // The launcher's choices, with this one's engine and folders.
    // (Loading a file brings it up to date on disk, so that is done with a copy: the first one's stays as it is.)
    let built = Config::load(home);
    if let Ok(text) = std::fs::read_to_string(from.config_file()) {
        home::write_atomic(&home.config_file(), renamed(&text).as_bytes())?;
    }
    let mut cfg = Config::load(home);
    let theirs = from.root.display().to_string().to_lowercase();
    if cfg.mfg_unlocker.to_lowercase().starts_with(&theirs) {
        cfg.mfg_unlocker = String::new();
    }
    cfg.backups_dir = String::new();
    (cfg.selected, cfg.built_engine) = (built.selected, built.built_engine);
    cfg.save(home)?;
    for (src, dst, size) in last {
        let text = std::fs::read_to_string(&src).map_err(|e| e.to_string())?;
        home::write_atomic(&dst, renamed(&text).as_bytes())?;
        done += size;
        say(done, total);
    }
    home::write_atomic(&brought(home), home::now().to_string().as_bytes())
}

#[allow(clippy::permissions_set_readonly_false)]
fn unlock(path: &Path) {
    if let Ok(meta) = std::fs::metadata(path) {
        let mut may = meta.permissions();
        if may.readonly() {
            may.set_readonly(false);
            let _ = std::fs::set_permissions(path, may);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_color_fix_goes_in_and_out_and_keeps_its_settings() {
        let s = crate::home::scratch::Scratch::new("scuba-fix");
        let home = &s.0;
        settle_fix(home, false).unwrap();
        settle_fix(home, true).unwrap();
        assert_eq!(std::fs::read(home.mods().join(FIX_DLL)).unwrap(), DLL);
        std::fs::write(home.mods().join(FIX_INI), "mine").unwrap();
        settle_fix(home, true).unwrap();
        assert_eq!(std::fs::read(home.mods().join(FIX_INI)).unwrap(), b"mine");
        let old = "; old\r\n[dlss5]\r\nenabled=1\r\ntoggle_key=7\r\ntoggle_sound=1\r\nbrightness=0.18\r\nstrength=1.0\r\nmax_change=2.5\r\n";
        for (text, renewed) in [(old.to_string(), true), (old.replace("0.18", "0.25"), false), (old.replace("key=7", "key=9"), false)] {
            std::fs::write(home.mods().join(FIX_INI), &text).unwrap();
            settle_fix(home, true).unwrap();
            let now = std::fs::read(home.mods().join(FIX_INI)).unwrap();
            assert_eq!(now, if renewed { INI } else { text.as_bytes() }, "{text}");
        }
        settle_fix(home, false).unwrap();
        assert!(!home.mods().join(FIX_DLL).exists() && home.mods().join(FIX_INI).exists());
        assert_eq!(fix_said(home), "");
        std::fs::write(home.mods().join(FIX_LOG), "ready\nworking: first").unwrap();
        assert_eq!(fix_said(home), "working");
    }

    #[test]
    fn a_built_engine_is_chosen_once() {
        let s = crate::home::scratch::Scratch::new("scuba-built");
        let home = &s.0;
        let add = |tag: &str, installed| {
            let dir = home.versions().join(tag);
            std::fs::create_dir_all(dir.join("D3D12")).unwrap();
            for file in [home::ENGINE_EXE, "SDL3.dll", "D3D12/D3D12Core.dll", "msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"] {
                std::fs::write(dir.join(file), tag).unwrap();
            }
            let note = engine::Installed { tag: tag.into(), version: "2.0.1".into(), settings: "scuba.toml".into(), installed, ..engine::Installed::default() };
            engine::note_installed(&dir, &note).unwrap();
        };
        let chosen = || engine::chosen(home, &Config::load(home)).unwrap().tag;
        add("v2.0.1", 5);
        choose_built(home);
        assert_eq!(chosen(), "v2.0.1");
        add("v2.0.1-scuba.20261222-2200", 10);
        choose_built(home);
        assert_eq!(chosen(), "v2.0.1-scuba.20261222-2200");
        assert!(state(home, &Config::load(home)).live_engine);
        // Back to the official one: it stays so.
        let mut cfg = Config::load(home);
        cfg.selected = "v2.0.1".into();
        cfg.save(home).unwrap();
        choose_built(home);
        assert_eq!(chosen(), "v2.0.1");
        add("v2.0.1-scuba.20261223-0900", 20);
        choose_built(home);
        assert_eq!(chosen(), "v2.0.1-scuba.20261223-0900");
    }

    #[test]
    fn the_games_hook_is_left_to_the_mods() {
        let vars = |live| variables(&Config { live_switches: live, ..Config::default() }).map(|(name, _)| name).collect::<Vec<_>>();
        assert_eq!(vars(true), ["SCUBA_NO_SPAWN_SPOT_HOOK", "SCUBA_LIVE_SWITCHES"]);
        assert_eq!(vars(false), ["SCUBA_NO_SPAWN_SPOT_HOOK"]);
    }

    #[test]
    fn only_the_settings_can_come_and_what_is_here_alone_stays() {
        let s = crate::home::scratch::Scratch::new("scuba-bring-settings");
        let (from, to) = (Home { root: s.0.root.join("first") }, Home { root: s.0.root.join("ours") });
        for (home, name, text) in [
            (&from, FIRST_SETTINGS, "[meta]\nprofile = \"custom\"\nschema_version = 1\n\n[display]\nhdr = true\n\n[raw_block]\nbvh_quality = \"ultra\"\n\n[suspect]\npicture_mode = \"ps5-pro\"\nfps_mode = \"on\"\n"),
            (&to, "scuba.toml", "[meta]\nschema_version = 1\n\n[graphics]\nlatency_mode = \"reflex\"\n\n[addons]\nvice_city_pack = true\n\n[scuba]\nfps_mode = \"off\"\n"),
        ] {
            std::fs::create_dir_all(home.data().join("7952987A/saves")).unwrap();
            std::fs::write(home.data().join(name), text).unwrap();
        }
        std::fs::write(to.data().join("7952987A/saves/x"), "mine").unwrap();
        bring_settings_from(&from, &to).unwrap();
        let now = std::fs::read_to_string(to.data().join("scuba.toml")).unwrap();
        for line in ["hdr = true", "bvh_quality = \"ultra\"", "[scuba]", "picture_mode = \"ps5-pro\"", "fps_mode = \"on\"", "latency_mode = \"reflex\"", "vice_city_pack = true"] {
            assert!(now.contains(line), "{line}: {now}");
        }
        assert_eq!(std::fs::read_to_string(to.data().join("7952987A/saves/x")).unwrap(), "mine");
        crate::settings::undo(&to).unwrap();
        let back = std::fs::read_to_string(to.data().join("scuba.toml")).unwrap();
        assert!(!back.contains("hdr = true") && back.contains("fps_mode = \"off\"") && back.contains("vice_city_pack"), "{back}");
    }

    #[test]
    fn what_the_first_one_has_comes_with_new_names_and_stays_as_it_was() {
        let s = crate::home::scratch::Scratch::new("scuba-bring");
        let from = Home { root: s.0.root.join("first") };
        let to = Home { root: s.0.root.join("ours") };
        let toml = "[graphics]\ndlss_nr = true\n\n[suspect]\nfps_mode = \"on\"\n\n[overrides]\nSUSPECT_X = \"1\"\n";
        let config = r#"{"game_dir":"F:\\Game","selected":"v2.0.1","backups_dir":"C:\\x","dlss5_fix":false,"experiments":{"SUSPECT_A":"1"}}"#;
        let had = [
            ("data/suspect.toml", toml), ("data/suspect.toml.running", "b"), ("data/7952987A/saves/x", "ccc"), ("data/7952987A/nr-session.owner", "n"),
            ("mods/trainer.dll", "d"), ("mods/trainer.log", "l"), ("mods/scuba-dlss5.dll", "old"), ("mods/scuba-dlss5.ini", "mine"),
            ("launcher/config.json", config), ("launcher/saves/copy-1/name.txt", "one"), ("logs/x.log", "f"), ("versions/v2.0.1/a", "e"),
            ("suspect-cache-2/dstorage/data.bin", "big"), ("suspect-cache-2/pipelines/00", "ee"),
        ];
        for (path, text) in had {
            let p = from.root.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        // The engine was built before.
        std::fs::create_dir_all(to.launcher()).unwrap();
        std::fs::write(to.config_file(), r#"{"selected":"v2.0.0-scuba.1","built_engine":"v2.0.0-scuba.1"}"#).unwrap();
        // And the launcher was opened with it, which writes settings.
        for (path, text) in [("data/scuba.toml", "[graphics]\n"), ("data/7952987A/saves/x", "new"), ("scuba-cache-2/pipelines/00", "zz")] {
            let p = to.root.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        bring_from(&from, &to, true, &|_, _| ()).unwrap();
        for (path, text) in had {
            assert_eq!(std::fs::read_to_string(from.root.join(path)).unwrap(), text, "{path}");
        }
        assert_eq!(std::fs::read_to_string(to.data().join("scuba.toml")).unwrap(), renamed(toml));
        let doc = std::fs::read_to_string(to.data().join("scuba.toml")).unwrap();
        assert!(doc.contains("[scuba]") && doc.contains("SCUBA_X"), "{doc}");
        for there in ["data/7952987A/saves/x", "mods/trainer.dll", "mods/scuba-dlss5.ini", "launcher/saves/copy-1/name.txt", "scuba-cache-2/pipelines/00"] {
            assert!(to.root.join(there).is_file(), "{there}");
        }
        for not in ["mods/trainer.log", "mods/scuba-dlss5.dll", "scuba-cache-2/dstorage", "versions/v2.0.1", "logs", "data/7952987A/nr-session.owner"] {
            assert!(!to.root.join(not).exists(), "{not}");
        }
        // What was here is put aside, and nothing of it is mixed with what came.
        for (path, text) in [("data/scuba.toml", "[graphics]\n"), ("data/7952987A/saves/x", "new"), ("shader-cache/pipelines/00", "zz")] {
            assert_eq!(std::fs::read_to_string(before(&to).join(path)).unwrap(), text, "{path}");
        }
        assert_eq!(std::fs::read_to_string(to.data().join("7952987A/saves/x")).unwrap(), "ccc");
        assert_eq!(std::fs::read_to_string(to.root.join("scuba-cache-2/pipelines/00")).unwrap(), "ee");
        let cfg = Config::load(&to);
        assert_eq!((cfg.game_dir.as_str(), cfg.selected.as_str(), cfg.backups_dir.as_str(), cfg.dlss5_fix), ("F:\\Game", "v2.0.0-scuba.1", "", false));
        assert!(cfg.experiments.contains_key("SCUBA_A"));
        assert_eq!(bring_from(&from, &to, true, &|_, _| ()).unwrap_err(), "bring_not_fresh");
    }
}
