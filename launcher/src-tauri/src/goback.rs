// SPDX-License-Identifier: GPL-3.0-or-later
//! Going back to an earlier launcher. Before an update takes this program's place, a copy of it is kept in
//! `launcher\previous\<version>` with the player's settings and the engine that was chosen. Saved games are never part
//! of it: nothing here reads or writes them.

use crate::engine;
use crate::home::{self, Config, Home};
use crate::{settings, update};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// How many earlier launchers are kept: about 40 MB each.
const KEPT: usize = 3;
const PROGRAM: &str = "launcher.exe";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Earlier {
    pub version: String,
    /// The engine it was used with; "" for none.
    pub engine: String,
    /// When it was put aside, seconds since 1970.
    pub at: u64,
    pub size: u64,
    pub sha256: String,
    /// That engine is still installed.
    #[serde(default)]
    pub engine_here: bool,
}

fn folder(home: &Home) -> PathBuf {
    home.launcher().join("previous")
}

/// A version is a folder's name here: digits, letters, `.` and `-`, and it starts with a digit.
fn named(version: &str) -> bool {
    version.starts_with(|c: char| c.is_ascii_digit()) && version.len() <= 40 && !version.contains("..") && version.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

fn read(dir: &Path) -> Option<Earlier> {
    let e: Earlier = serde_json::from_slice(&std::fs::read(dir.join("info.json")).ok()?).ok()?;
    let whole = std::fs::metadata(dir.join(PROGRAM)).is_ok_and(|m| m.len() == e.size);
    (named(&e.version) && dir.file_name()?.to_str()? == e.version && whole).then_some(e)
}

fn all(home: &Home) -> Vec<Earlier> {
    let mut out: Vec<Earlier> = std::fs::read_dir(folder(home)).into_iter().flatten().flatten().filter_map(|d| read(&d.path())).collect();
    out.sort_by_key(|e| std::cmp::Reverse(e.at));
    out
}

/// The launchers there are to go to, the last one used first; not the one that runs.
pub fn list(home: &Home, now: &str) -> Vec<Earlier> {
    let engines = engine::installed(home);
    let mut out = all(home);
    out.retain(|e| e.version != now);
    for e in &mut out {
        e.engine_here = engines.iter().any(|i| i.tag == e.engine);
    }
    out
}

/// Keeps `program`, which is `version`, with the settings as they are now. Whole before it gets its name.
pub fn keep(home: &Home, program: &Path, version: &str) -> Result<(), String> {
    if !named(version) {
        return Err("tag".into());
    }
    let (dir, part) = (folder(home).join(version), folder(home).join(format!("{version}.part")));
    let gone = |d: &Path| match std::fs::remove_dir_all(d) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    };
    gone(&part)?;
    std::fs::create_dir_all(&part).map_err(|e| e.to_string())?;
    let made = (|| {
        let to = part.join(PROGRAM);
        std::fs::copy(program, &to).map_err(|e| e.to_string())?;
        for (file, name) in [(home.config_file(), "config.json"), (settings::path(home), "scuba.toml")] {
            if file.is_file() {
                std::fs::copy(file, part.join(name)).map_err(|e| e.to_string())?;
            }
        }
        let e = Earlier {
            version: version.into(),
            engine: engine::chosen(home, &Config::load(home)).map(|i| i.tag).unwrap_or_default(),
            at: home::now(),
            size: std::fs::metadata(&to).map_err(|e| e.to_string())?.len(),
            sha256: update::sha256_file(&to)?,
            engine_here: false,
        };
        home::write_atomic(&part.join("info.json"), serde_json::to_string_pretty(&e).map_err(|e| e.to_string())?.as_bytes())?;
        gone(&dir)?;
        std::fs::rename(&part, &dir).map_err(|e| e.to_string())
    })();
    if let Err(why) = made {
        let _ = gone(&part);
        return Err(why);
    }
    for old in all(home).iter().skip(KEPT) {
        let _ = gone(&folder(home).join(&old.version));
    }
    Ok(())
}

/// Goes to a kept launcher: `start` puts the program in place of this one and starts it. The one that runs is kept
/// first, so that this can be taken back too. With `old_settings` the settings of then come back; without, they stay.
/// What was gone back from is not offered as an update again; the next version is. When `start` fails, all is as before.
pub fn go(home: &Home, program: &Path, now: &str, version: &str, old_settings: bool, start: impl FnOnce(&update::Release, &Path) -> Result<(), String>) -> Result<(), String> {
    let to = list(home, now).into_iter().find(|e| e.version == version).ok_or("no_release")?;
    let dir = folder(home).join(&to.version);
    // Out of the folder first: keeping the present one may push the oldest out.
    let file = folder(home).join("going.exe");
    std::fs::copy(dir.join(PROGRAM), &file).map_err(|e| e.to_string())?;
    let saved = |name: &str| std::fs::read(dir.join(name)).ok().filter(|_| old_settings);
    let (config, toml) = (saved("config.json"), saved("scuba.toml"));
    let before = (std::fs::read(home.config_file()).ok(), std::fs::read(settings::path(home)).ok());
    let engine_now = engine::chosen(home, &Config::load(home));
    let done = (|| {
        if update::sha256_file(&file)? != to.sha256 {
            return Err("download_wrong".into());
        }
        keep(home, program, now)?;
        if let Some(bytes) = &config {
            home::write_atomic(&home.config_file(), bytes)?;
        }
        if let Some(bytes) = &toml {
            settings::put_back(home, bytes)?;
        }
        let mut cfg = Config::load(home);
        let back = engine::version_key(now) > engine::version_key(&to.version);
        cfg.skipped_launcher = if back { now.into() } else { String::new() };
        cfg.skipped_engine = String::new();
        // The engine of then, when it is still here.
        if to.engine_here {
            if let Some(i) = engine_now.filter(|i| back && i.tag != to.engine) {
                cfg.skipped_engine = i.version;
            }
            cfg.selected.clone_from(&to.engine);
        }
        cfg.save(home)?;
        let r = update::Release { version: to.version.clone(), tag: format!("v{}", to.version), size: to.size, sha256: to.sha256.clone(), ..Default::default() };
        start(&r, &file)
    })();
    if done.is_err() {
        if let Some(bytes) = &before.0 {
            let _ = home::write_atomic(&home.config_file(), bytes);
        }
        if let Some(bytes) = before.1.as_ref().filter(|_| toml.is_some()) {
            let _ = settings::put_back(home, bytes);
        }
    }
    let _ = std::fs::remove_file(&file);
    done
}

/// Whether `version` was gone back from: it and those before it are not offered.
pub fn skipped(version: &str, skip: &str) -> bool {
    !skip.is_empty() && engine::version_key(version) <= engine::version_key(skip)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;

    fn engine(home: &Home, tag: &str, version: &str) {
        let dir = home.versions().join(tag);
        std::fs::create_dir_all(dir.join("D3D12")).unwrap();
        for file in [home::ENGINE_EXE, "SDL3.dll", "D3D12/D3D12Core.dll", "msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"] {
            std::fs::write(dir.join(file), tag).unwrap();
        }
        engine::note_installed(&dir, &engine::Installed { tag: tag.into(), version: version.into(), settings: "scuba.toml".into(), ..Default::default() }).unwrap();
    }

    fn set(home: &Home, selected: &str, toml: &str) {
        let mut cfg = Config::load(home);
        cfg.selected = selected.into();
        cfg.save(home).unwrap();
        std::fs::create_dir_all(home.data().join("7952987A/saves")).unwrap();
        std::fs::write(settings::path(home), toml).unwrap();
    }
    fn toml(home: &Home) -> String {
        std::fs::read_to_string(settings::path(home)).unwrap()
    }

    /// An update from 3.0.0 with engine 3.0.0 to 3.1.0 with engine 3.1.0, and a program beside it.
    fn updated(name: &str) -> (Scratch, PathBuf) {
        let s = Scratch::new(name);
        let program = s.0.root.join("app.exe");
        std::fs::write(&program, "launcher 3.0.0").unwrap();
        engine(&s.0, "v3.0.0", "3.0.0");
        engine(&s.0, "v3.1.0", "3.1.0");
        set(&s.0, "v3.0.0", "[graphics]\nupscaler = \"dlss\"\n");
        std::fs::write(s.0.data().join("7952987A/saves/x"), "my save").unwrap();
        keep(&s.0, &program, "3.0.0").unwrap();
        std::fs::write(&program, "launcher 3.1.0").unwrap();
        set(&s.0, "v3.1.0", "[graphics]\nupscaler = \"fsr\"\n");
        (s, program)
    }

    #[test]
    fn going_back_brings_the_launcher_and_its_engine_and_leaves_settings_and_saves() {
        let (s, program) = updated("back-plain");
        let l = list(&s.0, "3.1.0");
        assert_eq!(l.iter().map(|e| (e.version.as_str(), e.engine.as_str(), e.engine_here)).collect::<Vec<_>>(), [("3.0.0", "v3.0.0", true)]);
        let mut put = String::new();
        go(&s.0, &program, "3.1.0", "3.0.0", false, |r, file| {
            put = std::fs::read_to_string(file).unwrap();
            assert_eq!((r.version.as_str(), r.size), ("3.0.0", 14));
            Ok(())
        }).unwrap();
        assert_eq!(put, "launcher 3.0.0");
        let cfg = Config::load(&s.0);
        assert_eq!((cfg.selected.as_str(), cfg.skipped_launcher.as_str(), cfg.skipped_engine.as_str()), ("v3.0.0", "3.1.0", "3.1.0"));
        assert!(toml(&s.0).contains("fsr"), "the settings stay");
        assert_eq!(std::fs::read_to_string(s.0.data().join("7952987A/saves/x")).unwrap(), "my save");
        // And forward again: it was kept, and nothing is skipped any more.
        assert_eq!(list(&s.0, "3.0.0")[0].version, "3.1.0");
        go(&s.0, &program, "3.0.0", "3.1.0", false, |_, _| Ok(())).unwrap();
        let cfg = Config::load(&s.0);
        assert_eq!((cfg.selected.as_str(), cfg.skipped_launcher.as_str(), cfg.skipped_engine.as_str()), ("v3.1.0", "", ""));
    }

    #[test]
    fn the_settings_of_then_come_back_when_asked() {
        let (s, program) = updated("back-settings");
        go(&s.0, &program, "3.1.0", "3.0.0", true, |_, _| Ok(())).unwrap();
        assert!(toml(&s.0).contains("dlss"));
        assert_eq!(Config::load(&s.0).skipped_launcher, "3.1.0");
    }

    #[test]
    fn one_that_does_not_start_changes_nothing() {
        let (s, program) = updated("back-fails");
        assert_eq!(go(&s.0, &program, "3.1.0", "3.0.0", true, |_, _| Err("no".into())).unwrap_err(), "no");
        let cfg = Config::load(&s.0);
        assert_eq!((cfg.selected.as_str(), cfg.skipped_launcher.as_str()), ("v3.1.0", ""));
        assert!(toml(&s.0).contains("fsr"));
        // One whose bytes changed is never started.
        std::fs::write(folder(&s.0).join("3.0.0").join(PROGRAM), "launcher 6.6.6").unwrap();
        assert_eq!(go(&s.0, &program, "3.1.0", "3.0.0", false, |_, _| panic!("started")).unwrap_err(), "download_wrong");
        assert_eq!(go(&s.0, &program, "3.1.0", "../x", false, |_, _| panic!("started")).unwrap_err(), "no_release");
    }

    #[test]
    fn an_engine_that_was_deleted_leaves_the_present_one() {
        let (s, program) = updated("back-engine");
        std::fs::remove_dir_all(s.0.versions().join("v3.0.0")).unwrap();
        go(&s.0, &program, "3.1.0", "3.0.0", false, |_, _| Ok(())).unwrap();
        let cfg = Config::load(&s.0);
        assert_eq!((cfg.selected.as_str(), cfg.skipped_engine.as_str()), ("v3.1.0", ""));
    }

    #[test]
    fn only_the_last_ones_are_kept_and_what_was_left_is_not_offered() {
        let s = Scratch::new("back-kept");
        let program = s.0.root.join("app.exe");
        std::fs::write(&program, "x").unwrap();
        for (i, v) in ["3.0.0", "3.0.1", "3.0.2", "3.0.3"].iter().enumerate() {
            keep(&s.0, &program, v).unwrap();
            let info = folder(&s.0).join(v).join("info.json");
            let mut e: Earlier = serde_json::from_slice(&std::fs::read(&info).unwrap()).unwrap();
            e.at = 100 + i as u64;
            std::fs::write(&info, serde_json::to_vec(&e).unwrap()).unwrap();
        }
        assert_eq!(all(&s.0).len(), KEPT);
        assert!(keep(&s.0, &program, "../3").is_err() && keep(&s.0, &program, "").is_err());
        assert!(skipped("3.1.0", "3.1.0") && skipped("3.0.9", "3.1.0") && !skipped("3.1.1", "3.1.0") && !skipped("3.1.0", ""));
    }
}
