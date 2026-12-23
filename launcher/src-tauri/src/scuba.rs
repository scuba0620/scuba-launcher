// SPDX-License-Identifier: GPL-3.0-or-later
//! What Scuba Private adds to VIctory Suspect's launcher: the DLSS 5 color fix (an add-on this program carries and
//! puts in its own `mods` folder), and bringing a player's games, settings and files over from a VIctory Suspect
//! install, which is only read.

use crate::home::{self, Config, Home};
use crate::{cachesize, engine};
use serde::Serialize;
use std::path::{Path, PathBuf};

pub const FIX_DLL: &str = "scuba-dlss5.dll";
const FIX_INI: &str = "scuba-dlss5.ini";
const FIX_LOG: &str = "scuba-dlss5.log";
const DLL: &[u8] = include_bytes!("../addon/scuba-dlss5.dll");
const INI: &[u8] = include_bytes!("../addon/scuba-dlss5.ini");
/// The folder of the original, beside ours.
const SUSPECT: &str = "VIctorySuspect";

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
    if !ini.exists() {
        home::write_atomic(&ini, INI)?;
    }
    Ok(())
}

/// The variables Scuba Private gives a start with mods.
///
/// The engine hooks the game's `PLAYER_PED_ID` for its bug reports. WorldSmith's script thread starts from the same
/// place and does not hook it where another already has: its commands and the settings it restores then never run
/// ("6820 commands bound, hook failed" in its log). Without the engine's hook a bug report has no position in it.
pub fn variables(cfg: &Config) -> impl Iterator<Item = (String, String)> {
    let live = cfg.live_switches.then_some(("SUSPECT_LIVE_SWITCHES", "1"));
    [("SUSPECT_NO_SPAWN_SPOT_HOOK", "1")].into_iter().chain(live).map(|(name, value)| (name.to_string(), value.to_string()))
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

/// The original's folder, when it has something to bring.
fn suspect() -> Option<Home> {
    let root = home::local_app_data().ok()?.join(SUSPECT);
    (root.join("versions").is_dir() || root.join("data").is_dir()).then_some(Home { root })
}

#[derive(Serialize)]
pub struct State {
    pub fix: bool,
    /// DLSS 5 and frame generation are switched in the game, and the chosen engine can do it.
    pub live: bool,
    pub live_engine: bool,
    pub fix_said: &'static str,
    /// A VIctory Suspect install is there and nothing of a player's is here yet.
    pub can_bring: bool,
    pub bring_engine: String,
    pub bring_bytes: u64,
    pub bring_shaders: u64,
}

fn fresh(home: &Home) -> bool {
    engine::installed(home).is_empty() && !home.data().join("suspect.toml").exists()
}

pub fn state(home: &Home, cfg: &Config) -> State {
    let mut s = State { fix: cfg.dlss5_fix, live: cfg.live_switches, live_engine: engine::chosen(home, cfg).is_some_and(|i| i.tag.contains(BUILT)), fix_said: fix_said(home), can_bring: false, bring_engine: String::new(), bring_bytes: 0, bring_shaders: 0 };
    if let Some(from) = suspect().filter(|_| fresh(home)) {
        let (files, tag) = plan(&from, home, false);
        s.can_bring = !files.is_empty();
        s.bring_engine = tag;
        s.bring_bytes = files.iter().map(|f| f.2).sum();
        s.bring_shaders = plan(&from, home, true).0.iter().map(|f| f.2).sum::<u64>() - s.bring_bytes;
    }
    s
}

/// The newest engine from 2.0.0 on: those before keep their settings in other files.
fn newest(from: &Home) -> Option<String> {
    let found = engine::installed(from).into_iter().filter(|i| engine::version_key(&i.version) >= engine::version_key("2.0.0"));
    found.max_by_key(|i| engine::version_key(&i.version)).map(|i| i.tag)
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

fn plan(from: &Home, to: &Home, shaders: bool) -> (Vec<(PathBuf, PathBuf, u64)>, String) {
    let mut files = Vec::new();
    let tag = newest(from).unwrap_or_default();
    if !tag.is_empty() {
        walk(&from.versions().join(&tag), &to.versions().join(&tag), &|_| false, &mut files);
    }
    walk(&from.data(), &to.data(), &|n| n.ends_with(".running") || n.ends_with(".part"), &mut files);
    walk(&from.mods(), &to.mods(), &|n| n.ends_with(".log"), &mut files);
    if shaders {
        // The game's unpacked files (`dstorage`, many GB) are left: the engine writes its own as it plays.
        let leave = |n: &str| n == "dstorage" || n.ends_with(".part");
        walk(&cachesize::toml_cache_in(&from.root), &cachesize::toml_cache_in(&to.root), &leave, &mut files);
    }
    (files, tag)
}

/// Copies a VIctory Suspect install into ours. The original is only read, and nothing here is written over.
pub fn bring(home: &Home, shaders: bool, say: &dyn Fn(u64, u64)) -> Result<(), String> {
    bring_from(&suspect().ok_or("bring_none")?, home, shaders, say)
}

fn bring_from(from: &Home, home: &Home, shaders: bool, say: &dyn Fn(u64, u64)) -> Result<(), String> {
    if !fresh(home) {
        return Err("bring_not_fresh".into());
    }
    let (files, tag) = plan(from, home, shaders);
    let total: u64 = files.iter().map(|f| f.2).sum();
    std::fs::create_dir_all(&home.root).map_err(|e| e.to_string())?;
    if crate::gpu::free_gb(&home.root).is_some_and(|gb| gb < (total >> 30) + 5) {
        return Err("bring_space".into());
    }
    // The settings file goes last: with it there, this is no fresh install any more, and a copy cut short can be
    // started again. The same for the engine, which is put together in a folder of its own.
    let bringing = home.downloads().join("bringing");
    let building = |to: &Path| -> PathBuf {
        match to.strip_prefix(home.versions().join(&tag)) {
            Ok(rest) if !tag.is_empty() => bringing.join(rest),
            _ => to.to_path_buf(),
        }
    };
    let settings = home.data().join("suspect.toml");
    let mut done = 0;
    let (last, first): (Vec<_>, Vec<_>) = files.into_iter().partition(|f| f.1 == settings);
    for (src, dst, size) in first {
        let dst = building(&dst);
        if std::fs::metadata(&dst).ok().map(|m| m.len()) != Some(size) {
            let dir = dst.parent().ok_or("no folder")?;
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            std::fs::copy(&src, &dst).map_err(|e| format!("{}: {e}", src.file_name().unwrap_or_default().to_string_lossy()))?;
            // The original's engine folders are read-only; ours is changed when NVIDIA's files are added.
            unlock(&dst);
        }
        done += size;
        say(done, total);
    }
    if !tag.is_empty() {
        std::fs::create_dir_all(home.versions()).map_err(|e| e.to_string())?;
        std::fs::rename(&bringing, home.versions().join(&tag)).map_err(|e| format!("{tag}: {e}"))?;
    }
    // Their launcher's choices, without what names a file of theirs.
    // (Loading a file brings it up to date on disk, so that is done with a copy: theirs stays as it is.)
    if let Ok(bytes) = std::fs::read(from.config_file()) {
        home::write_atomic(&home.config_file(), &bytes)?;
    }
    let mut cfg = Config::load(home);
    let theirs = from.root.display().to_string().to_lowercase();
    if cfg.mfg_unlocker.to_lowercase().starts_with(&theirs) {
        cfg.mfg_unlocker = String::new();
    }
    cfg.backups_dir = String::new();
    cfg.selected = tag;
    cfg.dlss5_fix = true;
    cfg.save(home)?;
    for (src, dst, size) in last {
        let bytes = std::fs::read(&src).map_err(|e| e.to_string())?;
        home::write_atomic(&dst, &bytes)?;
        done += size;
        say(done, total);
    }
    Ok(())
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
            let note = engine::Installed { tag: tag.into(), version: "2.0.1".into(), settings: "suspect.toml".into(), installed, ..engine::Installed::default() };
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
        assert_eq!(vars(true), ["SUSPECT_NO_SPAWN_SPOT_HOOK", "SUSPECT_LIVE_SWITCHES"]);
        assert_eq!(vars(false), ["SUSPECT_NO_SPAWN_SPOT_HOOK"]);
    }

    #[test]
    fn what_is_brought_leaves_the_unpacked_game_and_running_marks() {
        let s = crate::home::scratch::Scratch::new("scuba-plan");
        let from = Home { root: s.0.root.join("theirs") };
        let to = Home { root: s.0.root.join("ours") };
        for (path, text) in [("data/suspect.toml", "a"), ("data/suspect.toml.running", "b"), ("data/T/saves/x", "ccc"), ("mods/trainer.dll", "d"),
            ("suspect-cache-2/dstorage/data.bin", "big"), ("suspect-cache-2/pipelines/00", "ee"), ("logs/x.log", "f")] {
            let p = from.root.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let names = |shaders| {
            let mut n: Vec<String> = plan(&from, &to, shaders).0.iter().map(|f| f.1.strip_prefix(&to.root).unwrap().display().to_string().replace('\\', "/")).collect();
            n.sort();
            n
        };
        assert_eq!(names(false), ["data/T/saves/x", "data/suspect.toml", "mods/trainer.dll"]);
        assert_eq!(names(true), ["data/T/saves/x", "data/suspect.toml", "mods/trainer.dll", "suspect-cache-2/pipelines/00"]);
        assert!(fresh(&to));
    }

    #[test]
    fn a_suspect_install_is_copied_whole_and_left_as_it_was() {
        let s = crate::home::scratch::Scratch::new("scuba-bring");
        let from = Home { root: s.0.root.join("theirs") };
        let to = Home { root: s.0.root.join("ours") };
        for (path, text) in [("versions/v1.1.0/victory-suspect.exe", "old"), ("versions/v2.0.1/victory-suspect.exe", "engine"), ("versions/v2.0.1/dlssnr/fp8/nvngx_dlssnr.dll", "nr"),
            ("versions/v2.0.1/suspect-install.json", r#"{"tag":"v2.0.1","version":"2.0.1","source":"signed","exe_sha256":"","installed":1,"settings":"suspect.toml","missing":[]}"#),
            ("data/suspect.toml", "[graphics]\ndlss_nr = false\n"), ("data/7952987A/saves/a/b", "save"), ("mods/worldsmith.dll", "mod"), ("suspect-cache-2/shaders/x", "shader"),
            ("launcher/config.json", r#"{"game_dir":"F:\\Game","selected":"v1.1.0","backups_dir":"C:\\x"}"#)] {
            let p = from.root.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let mut locked = std::fs::metadata(from.versions().join("v2.0.1/victory-suspect.exe")).unwrap().permissions();
        locked.set_readonly(true);
        std::fs::set_permissions(from.versions().join("v2.0.1/victory-suspect.exe"), locked).unwrap();
        let mut before = Vec::new();
        walk(&from.root, &from.root, &|_| false, &mut before);
        let last = std::cell::Cell::new((0, 0));
        bring_from(&from, &to, true, &|d, t| last.set((d, t))).unwrap();
        assert!(last.get().0 == last.get().1 && last.get().1 > 0);
        let read = |p: &str| std::fs::read_to_string(to.root.join(p)).unwrap();
        assert_eq!((read("versions/v2.0.1/victory-suspect.exe"), read("data/7952987A/saves/a/b"), read("mods/worldsmith.dll"), read("suspect-cache-2/shaders/x")), ("engine".into(), "save".into(), "mod".into(), "shader".into()));
        assert!(!to.versions().join("v1.1.0").exists() && !to.downloads().join("bringing").exists());
        assert!(!std::fs::metadata(to.versions().join("v2.0.1/victory-suspect.exe")).unwrap().permissions().readonly());
        let cfg = Config::load(&to);
        assert_eq!((cfg.game_dir.as_str(), cfg.selected.as_str(), cfg.backups_dir.as_str(), cfg.dlss5_fix), ("F:\\Game", "v2.0.1", "", true));
        assert_eq!(bring_from(&from, &to, true, &|_, _| ()), Err("bring_not_fresh".into()));
        let mut after = Vec::new();
        walk(&from.root, &from.root, &|_| false, &mut after);
        assert_eq!(before, after, "theirs is as it was");
    }
}
