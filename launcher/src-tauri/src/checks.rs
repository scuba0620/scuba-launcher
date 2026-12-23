// SPDX-License-Identifier: GPL-3.0-or-later
//! What is looked at before PLAY, from facts read on this PC alone. Only what cannot work stops a
//! start: the game already runs, there is no NVIDIA card the engine can run on, no engine, or the
//! game folder lacks a file the game cannot start without. The rest is said and the player decides.

use crate::engine::Installed;
use crate::gpu::Pc;
use serde::Serialize;
use std::path::Path;

pub const LOW_FREE_RAM_MB: u64 = 6 * 1024;
/// RAM and page file together: the game commits about 9 to 12 GB.
pub const LOW_COMMIT_MB: u64 = 8 * 1024;
pub const LOW_DISK_GB: u64 = 10;
/// `data\ttdb\graphics\ttdb_graphics.ttpf` of the game build the engine runs (1.0.2.1).
pub const TTPF_BYTES: u64 = 34_411_776;
/// Beside the game's program: the libraries it imports that neither Windows nor the engine has, and
/// the manifest with its id. Without them it closes a few seconds after the start (0x80000003).
pub const GAME_FILES: [&str; 5] = ["Bink2Scarlett.dll", "libHttpClient.GDK.dll", "XboxBvhBuilder.dll", "amd_fidelityfx_loader_xbox.dll", "MicrosoftGame.Config"];

/// `level`: "ok", "info", "warn" or "block".
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Check {
    pub code: &'static str,
    pub level: &'static str,
    /// What the text names: a number, or file names.
    pub value: String,
}

pub struct Facts<'a> {
    pub pc: &'a Pc,
    /// `engine::running_game`.
    pub running: &'static str,
    pub game_dir: &'a str,
    pub engine: Option<&'a Installed>,
    /// `None`: the engine has no preparation of its own, it makes its shaders as it starts.
    pub prepared: Option<bool>,
    pub free_disk_gb: Option<u64>,
    /// NVIDIA's files the version lacks.
    pub nvidia_missing: usize,
    /// The engine's value in NVIDIA's driver profile: there or not, None when it could not be read.
    pub driver_profile: Option<bool>,
    /// The mod menu goes into the game.
    pub menu: bool,
}

pub fn checks(f: &Facts) -> Vec<Check> {
    let mut out = Vec::new();
    let mut say = |code, level, value: String| out.push(Check { code, level, value });
    let none = String::new;
    match f.running {
        "suspect" => say("running", "block", none()),
        "other" => say("other_running", "warn", none()),
        _ => {}
    }
    match f.pc.features.verdict {
        "ok" => say("gpu", "ok", f.pc.card.as_ref().map(|c| c.name.clone()).unwrap_or_default()),
        "no_nvidia" => say("no_nvidia", "block", none()),
        _ => say("gpu_old", "block", f.pc.card.as_ref().map(|c| c.name.clone()).unwrap_or_default()),
    }
    let dir = Path::new(f.game_dir);
    if crate::home::game_folder_ok(dir) {
        let ttpf = std::fs::metadata(dir.join("data").join("ttdb").join("graphics").join("ttdb_graphics.ttpf")).ok().map(|m| m.len());
        let lacking: Vec<&str> = GAME_FILES.into_iter().filter(|f| !dir.join(f).is_file()).collect();
        if !lacking.is_empty() {
            say("game_files", "block", lacking.join(", "));
        } else if ttpf != Some(TTPF_BYTES) {
            say("game_build", "warn", none());
        } else if !dir.join("appdata0.rpf").is_file() {
            say("game_files", "warn", "appdata0.rpf".into());
        } else {
            say("folder", "ok", none());
        }
    } else {
        say("folder", "block", none());
    }
    match f.engine {
        None => say("no_engine", "block", none()),
        Some(e) if !e.missing.is_empty() => say("engine_files", "warn", e.missing.join(", ")),
        Some(_) => match f.prepared {
            Some(true) => say("prepared", "ok", none()),
            Some(false) => say("will_prepare", "info", none()),
            None => {}
        },
    }
    if f.engine.is_some() && f.pc.features.dlss && f.nvidia_missing > 0 {
        say("nvidia_files", "info", f.nvidia_missing.to_string());
    }
    if let Some(set) = f.driver_profile {
        say("driver_profile", if set { "ok" } else { "warn" }, none());
    }
    if f.menu {
        say("menu", "info", none());
    }
    if let Some(gb) = f.free_disk_gb {
        say("disk", if gb >= LOW_DISK_GB { "ok" } else { "warn" }, gb.to_string());
    }
    if f.pc.free_ram_mb > 0 {
        let low = f.pc.free_ram_mb < LOW_FREE_RAM_MB || f.pc.commit_free_mb < LOW_COMMIT_MB;
        say("ram", if low { "warn" } else { "ok" }, (f.pc.free_ram_mb / 1024).to_string());
    }
    if let Some(c) = f.pc.card.as_ref().filter(|c| c.budget_mb > 0 && c.budget_mb * 100 < c.vram_mb * 75) {
        say("vram_taken", "warn", c.budget_mb.to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::{features, Arch, Card, NVIDIA};

    fn pc() -> Pc {
        let card = Card { name: "RTX".into(), vendor: NVIDIA, arch: Arch::Ampere, vram_mb: 8018, budget_mb: 7250, feature_level_12: true, mesh_shaders: true, ray_tracing: 11, ..Card::default() };
        Pc { features: features(Some(&card), Some(true)), card: Some(card), free_ram_mb: 16_000, commit_free_mb: 20_000, ..Pc::default() }
    }
    fn level(f: &Facts, code: &str) -> Option<&'static str> {
        checks(f).iter().find(|c| c.code == code).map(|c| c.level)
    }

    #[test]
    fn should_stop_only_for_what_cannot_work() {
        let (good, none) = (pc(), Pc { features: features(None, None), ..Pc::default() });
        let engine = Installed { tag: "v1".into(), ..Installed::default() };
        let base = Facts { pc: &good, running: "", game_dir: "", engine: Some(&engine), prepared: Some(false), free_disk_gb: Some(3), nvidia_missing: 10, driver_profile: None, menu: true };
        assert_eq!((level(&base, "folder"), level(&base, "gpu"), level(&base, "disk")), (Some("block"), Some("ok"), Some("warn")));
        assert_eq!((level(&base, "will_prepare"), level(&base, "nvidia_files"), level(&base, "menu")), (Some("info"), Some("info"), Some("info")));
        assert_eq!(level(&Facts { running: "suspect", ..base }, "running"), Some("block"));
        let base = Facts { pc: &none, running: "other", game_dir: "", engine: None, prepared: Some(false), free_disk_gb: None, nvidia_missing: 0, driver_profile: None, menu: false };
        assert_eq!((level(&base, "no_nvidia"), level(&base, "no_engine"), level(&base, "other_running")), (Some("block"), Some("block"), Some("warn")));
    }

    #[test]
    fn should_stop_a_start_whose_game_folder_lacks_what_the_game_imports() {
        let dir = std::env::temp_dir().join(format!("vs-checks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(crate::home::GAME_EXE), "x").unwrap();
        let (p, at) = (pc(), dir.display().to_string());
        let look = || {
            let f = Facts { pc: &p, running: "", game_dir: &at, engine: None, prepared: Some(false), free_disk_gb: None, nvidia_missing: 0, driver_profile: None, menu: false };
            checks(&f).into_iter().find(|c| c.code == "game_files")
        };
        let all = look().unwrap();
        assert_eq!((all.level, all.value), ("block", GAME_FILES.join(", ")));
        for f in &GAME_FILES[1..] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        assert_eq!(look().unwrap().value, GAME_FILES[0], "only what is missing is named");
        std::fs::write(dir.join(GAME_FILES[0]), "x").unwrap();
        assert_eq!(look(), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn should_warn_about_the_driver_profile_only_when_it_is_known_to_be_missing() {
        let p = pc();
        for (known, said) in [(None, None), (Some(true), Some("ok")), (Some(false), Some("warn"))] {
            let f = Facts { pc: &p, running: "", game_dir: "", engine: None, prepared: Some(false), free_disk_gb: None, nvidia_missing: 0, driver_profile: known, menu: false };
            assert_eq!(level(&f, "driver_profile"), said);
        }
    }

    #[test]
    fn should_warn_when_other_programs_hold_the_card_and_when_ram_is_short() {
        let mut p = pc();
        p.card.as_mut().unwrap().budget_mb = 5000;
        p.free_ram_mb = 2000;
        let f = Facts { pc: &p, running: "", game_dir: "", engine: None, prepared: Some(false), free_disk_gb: None, nvidia_missing: 0, driver_profile: None, menu: false };
        assert_eq!((level(&f, "vram_taken"), level(&f, "ram")), (Some("warn"), Some("warn")));
    }
}
