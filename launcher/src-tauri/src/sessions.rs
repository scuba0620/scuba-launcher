// SPDX-License-Identifier: GPL-3.0-or-later
//! The history of sessions: what each was played with, its numbers (from its own log and frame
//! times file) and how it ended. On this PC only.

use crate::frametimes::Stats;
use crate::home::{self, Home};
use crate::logscan::Summary;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MOST: usize = 300;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Session {
    /// Seconds since 1970 of its end, and its key.
    pub id: u64,
    pub engine: String,
    pub exe_sha256: String,
    pub gpu: String,
    pub driver: String,
    /// "" or the benchmark run it was (`bench.rs`).
    pub label: String,
    /// The log's file name.
    pub log: String,
    pub outcome: String,
    pub exit_code: u32,
    pub settings: BTreeMap<String, String>,
    pub summary: Summary,
    /// From the frame times file; `None`: not measured.
    pub stats: Option<Stats>,
}

fn file(home: &Home) -> std::path::PathBuf {
    home.launcher().join("sessions.json")
}

/// Oldest first. An unreadable file is set aside, never overwritten.
pub fn load(home: &Home) -> Vec<Session> {
    let path = file(home);
    let Ok(bytes) = std::fs::read(&path) else { return Vec::new() };
    let mut all: Vec<Session> = serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        let _ = std::fs::rename(&path, path.with_extension(format!("broken-{}.json", home::now())));
        Vec::new()
    });
    all.iter_mut().filter_map(|s| s.settings.get_mut("mods")).for_each(menu_of_then);
    all
}

/// An earlier launcher noted a session with the name of the menu it had ("<name> + 2").
fn menu_of_then(mods: &mut String) {
    let name = mods.split(" + ").next().unwrap_or_default();
    if name != crate::mods::MENU && name.parse::<u32>().is_err() {
        mods.replace_range(..name.len(), "Mod menu");
    }
}

pub fn add(home: &Home, mut s: Session) -> Result<Session, String> {
    let mut all = load(home);
    while all.iter().any(|o| o.id == s.id) {
        s.id += 1;
    }
    all.push(s.clone());
    if all.len() > MOST {
        all.drain(..all.len() - MOST);
    }
    save(home, &all)?;
    Ok(s)
}

pub fn save(home: &Home, all: &[Session]) -> Result<(), String> {
    home::write_atomic(&file(home), serde_json::to_string(all).map_err(|e| e.to_string())?.as_bytes())
}

/// Forgets sessions (an empty list: all of them). The logs stay until they are cleaned.
pub fn forget(home: &Home, ids: &[u64]) -> Result<(), String> {
    let mut all = load(home);
    all.retain(|s| !ids.is_empty() && !ids.contains(&s.id));
    save(home, &all)
}

/// Reads a finished run into a session and keeps it.
pub fn record(home: &Home, start: &crate::engine::Start, ended: &crate::engine::Ended, pc: &crate::gpu::Pc, label: &str) -> Result<Session, String> {
    let summary = crate::logscan::scan_file(&ended.log).unwrap_or_default();
    let stats = ended.frames.as_ref().and_then(|f| crate::frametimes::of_file(f, 0.0, 0.0));
    let card = pc.card.clone().unwrap_or_default();
    let mut settings = start.settings.clone();
    if ended.dred {
        // It slows the run down: a difference worth naming in a comparison.
        settings.insert("dred".into(), "1".into());
    }
    add(
        home,
        Session {
            id: home::now(),
            engine: start.tag.clone(),
            exe_sha256: start.exe_sha256.clone(),
            gpu: card.name,
            driver: card.driver,
            label: label.into(),
            log: ended.log.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            outcome: crate::engine::outcome(ended.code, summary.device_lost).into(),
            exit_code: ended.code,
            settings,
            summary,
            stats,
        },
    )
}

/// One line of a comparison: the two values and the change in percent when both are there.
#[derive(Serialize, Debug, PartialEq)]
pub struct Line {
    pub key: &'static str,
    pub a: Option<f64>,
    pub b: Option<f64>,
    pub change_pct: Option<f64>,
    /// Whether a higher value is the better one; `None`: neither.
    pub higher_is_better: Option<bool>,
}

#[derive(Serialize, Debug)]
pub struct Comparison {
    pub lines: Vec<Line>,
    /// Settings that are not the same in both: the numbers then compare more than one thing.
    pub different: Vec<(String, String, String)>,
    pub same_engine: bool,
    pub same_driver: bool,
}

/// B against A.
pub fn compare(a: &Session, b: &Session) -> Comparison {
    let stat = |f: fn(&Stats) -> f64| (a.stats.as_ref().map(f), b.stats.as_ref().map(f));
    let (fps_a, fps_b) = match stat(|s| s.avg_fps) {
        (Some(x), Some(y)) => (Some(x), Some(y)),
        // Without both frame files: the logs' medians, never one of each.
        _ => (a.summary.real_fps, b.summary.real_fps),
    };
    let mb = |v: u64| (v > 0).then_some(v as f64);
    let rows = [
        ("real_fps", (fps_a, fps_b), Some(true)),
        ("presented_fps", (a.summary.presented_fps, b.summary.presented_fps), Some(true)),
        ("low1", stat(|s| s.low1_fps), Some(true)),
        ("low01", (a.stats.as_ref().and_then(|s| s.low01_fps), b.stats.as_ref().and_then(|s| s.low01_fps)), Some(true)),
        ("mean_ms", stat(|s| s.mean_ms), Some(false)),
        ("p95_ms", stat(|s| s.p95_ms), Some(false)),
        ("p99_ms", stat(|s| s.p99_ms), Some(false)),
        ("prep_ms", (a.summary.prep_ms, b.summary.prep_ms), Some(false)),
        ("gpu_ms", (a.summary.gpu_ms, b.summary.gpu_ms), Some(false)),
        ("gpu_wait_ms", (a.summary.gpu_wait_ms, b.summary.gpu_wait_ms), None),
        ("draws", (a.summary.draws, b.summary.draws), None),
        ("vram", (mb(a.summary.vram_peak_mb), mb(b.summary.vram_peak_mb)), None),
        ("shared", (mb(a.summary.shared_peak_mb), mb(b.summary.shared_peak_mb)), Some(false)),
        ("over_50", stat(|s| s.over_50 as f64 / (s.seconds / 60.0).max(0.1)), Some(false)),
    ];
    let lines = rows
        .into_iter()
        .filter(|(_, (x, y), _)| x.is_some() || y.is_some())
        .map(|(key, (x, y), higher_is_better)| {
            let change_pct = x.zip(y).filter(|(x, _)| *x > 0.0).map(|(x, y)| ((y - x) / x * 1000.0).round() / 10.0);
            Line { key, a: x, b: y, change_pct, higher_is_better }
        })
        .collect();
    let keys: std::collections::BTreeSet<&String> = a.settings.keys().chain(b.settings.keys()).collect();
    let of = |s: &Session, k: &String| s.settings.get(k).cloned().unwrap_or_default();
    let different = keys.into_iter().filter(|k| of(a, k) != of(b, k)).map(|k| (k.clone(), of(a, k), of(b, k))).collect();
    Comparison { lines, different, same_engine: a.exe_sha256 == b.exe_sha256 && a.engine == b.engine, same_driver: a.driver == b.driver }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;

    fn session(id: u64, fps: f64) -> Session {
        let stats = Stats { avg_fps: fps, low1_fps: fps / 2.0, seconds: 60.0, ..Stats::default() };
        Session { id, engine: "v1".into(), stats: Some(stats), settings: [("upscaler".to_string(), "dlss".to_string())].into(), ..Session::default() }
    }

    #[test]
    fn should_keep_the_newest_sessions_each_with_its_own_key() {
        let s = Scratch::new("sessions");
        for _ in 0..3 {
            add(&s.0, session(7, 30.0)).unwrap();
        }
        assert_eq!(load(&s.0).iter().map(|s| s.id).collect::<Vec<_>>(), [7, 8, 9]);
        forget(&s.0, &[8]).unwrap();
        assert_eq!(load(&s.0).len(), 2);
        forget(&s.0, &[]).unwrap();
        assert!(load(&s.0).is_empty());
        std::fs::write(file(&s.0), "[{").unwrap();
        assert!(load(&s.0).is_empty() && !file(&s.0).exists(), "set aside");
    }

    #[test]
    fn should_name_an_earlier_menu_by_what_it_was() {
        let s = Scratch::new("sessions-menu");
        for mods in ["3", "SUSPECT Menu", "SUSPECT Menu + 1", "Older Menu", "Older Menu + 2"] {
            let settings = BTreeMap::from([("mods".to_string(), mods.to_string())]);
            add(&s.0, Session { settings, ..session(1, 30.0) }).unwrap();
        }
        let now: Vec<String> = load(&s.0).iter().map(|s| s.settings["mods"].clone()).collect();
        assert_eq!(now, ["3", "SUSPECT Menu", "SUSPECT Menu + 1", "Mod menu", "Mod menu + 2"]);
    }

    #[test]
    fn should_compare_two_sessions_and_name_what_else_differs() {
        let (a, mut b) = (session(1, 20.0), session(2, 25.0));
        b.settings.insert("upscaler".into(), "off".into());
        b.driver = "621.47".into();
        let c = compare(&a, &b);
        assert_eq!(c.lines[0], Line { key: "real_fps", a: Some(20.0), b: Some(25.0), change_pct: Some(25.0), higher_is_better: Some(true) });
        assert_eq!(c.different, [("upscaler".to_string(), "dlss".to_string(), "off".to_string())]);
        assert!(c.same_engine && !c.same_driver);
        assert!(!c.lines.iter().any(|l| l.key == "gpu_ms"), "not measured: not listed");
    }

    #[test]
    fn should_not_mix_a_frame_file_with_a_log_median() {
        let mut b = session(2, 25.0);
        b.stats = None;
        b.summary.real_fps = Some(40.0);
        assert_eq!(compare(&session(1, 20.0), &b).lines.iter().find(|l| l.key == "real_fps").map(|l| (l.a, l.b)), Some((None, Some(40.0))));
    }
}
