// SPDX-License-Identifier: GPL-3.0-or-later
//! One answer for a setting chosen both here and in the game's own menu (F10): the later choice.
//!
//! A start sends the options chosen here over the game's file (`VICTORY_F10_START`). When the
//! player then changes one of them in F10, the engine writes the new value and, in the file's
//! `launcher_passed` line, which value of ours it took the place of. This module reads that line,
//! takes the menu's value as the launcher's own and clears it, so that the next start and this
//! window say the same. Every other line of the file is the engine's.
//!
//! The way back after settings the game does not start with is here too: the engine's last stable
//! settings in place of the file, with both former choices kept beside them.

use crate::home::{self, Config, Home};
use crate::options;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// `LAUNCHER_PASSED_KEY` of the engines up to 2.0.0-beta, whose file this is.
const PASSED: &str = "launcher_passed";

/// A line's key and value (the engine's `settings/file.rs`: comments start with `;` or `#`).
fn entry(line: &str) -> Option<(&str, &str)> {
    let t = line.trim_start_matches('\u{feff}').trim();
    if t.starts_with([';', '#', '[']) {
        return None;
    }
    let (k, v) = t.split_once('=')?;
    Some((k.trim(), v.split([';', '#']).next().unwrap_or("").trim()))
}

fn said<'a>(ini: &'a str, key: &str) -> Option<&'a str> {
    ini.lines().filter_map(entry).filter(|(k, _)| *k == key).map(|(_, v)| v).last()
}

/// The pairs of the file's note.
fn noted(ini: &str) -> impl Iterator<Item = (&str, &str)> {
    said(ini, PASSED).unwrap_or_default().split(',').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).filter(|(k, _)| !k.is_empty())
}

/// Every launcher choice, including the independent frame generator.
fn listed(key: &str) -> bool {
    key == "picture_mode" || options::ROWS.iter().any(|r| r.key == key)
}

/// Takes into `cfg` what the game menu changed after it; whether the file noted a row of ours.
fn adopt(cfg: &mut Config, ini: &str) -> bool {
    let mut noted_here = false;
    for (key, ours) in noted(ini).filter(|(k, _)| listed(k)) {
        noted_here = true;
        if key == "picture_mode" {
            if cfg.picture == ours {
                let mode = said(ini, key).map(options::picture_name).unwrap_or_default();
                if options::PICTURES.contains(&mode) {
                    cfg.picture = mode.into();
                } else if mode == "default" {
                    cfg.picture.clear();
                }
            }
            continue;
        }
        // Changed here as well since then: ours is the later one.
        if cfg.options.get(key).is_none_or(|v| v != ours) {
            continue;
        }
        match said(ini, key).filter(|v| options::known(key, v)) {
            Some(v) => cfg.options.insert(key.into(), v.into()),
            // The title's own, or one this window does not list: as in the game menu.
            None => cfg.options.remove(key),
        };
    }
    noted_here
}

/// Keep notes for settings not exposed by this launcher.
fn cleared(ini: &str) -> String {
    let kept: Vec<String> = noted(ini).filter(|(k, _)| !listed(k)).map(|(k, v)| format!("{k}={v}")).collect();
    let note = if kept.is_empty() { "none".to_string() } else { kept.join(", ") };
    let newline = if ini.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out: Vec<String> = ini.lines().map(str::to_string).collect();
    for line in out.iter_mut().filter(|l| entry(l).is_some_and(|(k, _)| k == PASSED)) {
        *line = format!("{PASSED} = {note}");
    }
    out.join(newline) + newline
}

/// What the game's own file holds, as a start without a choice here uses it.
#[derive(Serialize, Debug, Default, PartialEq)]
pub struct InGame {
    /// The file's value of each row this window lists (`default`: the game's or the engine's own),
    /// the console profile (`picture_mode`) and the output size a start uses.
    pub values: BTreeMap<String, String>,
    /// The rows the console profile chosen here puts over the file at the next start, because the
    /// file has not seen that profile yet: `values` has the profile's value for them.
    pub profile: Vec<&'static str>,
}

pub fn in_game(home: &Home, cfg: &Config) -> InGame {
    in_game_of(&std::fs::read_to_string(crate::engine::ini_path(home)).unwrap_or_default(), cfg)
}

fn in_game_of(ini: &str, cfg: &Config) -> InGame {
    let mut values: BTreeMap<String, String> = options::ROWS.iter().filter_map(|r| Some((r.key.to_string(), said(ini, r.key).filter(|v| !v.is_empty())?.to_string()))).collect();
    // As the start hands it to the engine (`engine.rs`): left at default it is the engine's auto.
    let wide = values.get(options::ULTRAWIDE).filter(|v| matches!(v.as_str(), "on" | "off")).cloned();
    values.insert(options::ULTRAWIDE.into(), wide.unwrap_or_else(|| "auto".into()));
    let file_mode = said(ini, "picture_mode").map(options::picture_name).filter(|m| options::PICTURES.contains(m));
    if let Some(m) = file_mode {
        values.insert("picture_mode".into(), m.into());
    }
    let shown = Some(cfg.picture.as_str()).filter(|p| options::PICTURES.contains(p)).or(file_mode).unwrap_or_default();
    match crate::engine::output_size(None, shown, ini) {
        Some((size, _)) => values.insert(options::RESOLUTION.into(), size),
        None => values.remove(options::RESOLUTION),
    };
    // The size apart (`output_size` has it), the profile's values are the ones the game will use.
    let mut profile = Vec::new();
    for &(key, value) in options::profile_rows(fresh_profile(cfg, ini)).iter().filter(|p| p.0 != options::RESOLUTION) {
        values.insert(key.into(), value.into());
        profile.push(key);
    }
    InGame { values, profile }
}

/// The console profile chosen here that the game's file has not seen yet ("": none).
pub(crate) fn fresh_profile<'a>(cfg: &'a Config, ini: &str) -> &'a str {
    let seen = said(ini, "picture_mode").map(options::picture_name);
    Some(cfg.picture.as_str()).filter(|p| options::PICTURES.contains(p) && seen != Some(options::picture_name(p))).unwrap_or_default()
}

/// The launcher's settings, with what the game menu changed since the last start. While a game
/// runs the file is the engine's: read again afterwards.
pub fn settled(home: &Home) -> Config {
    let mut cfg = Config::load(home);
    if crate::engine::busy() || !crate::engine::running_game().is_empty() {
        return cfg;
    }
    let _ = settle(home, &mut cfg);
    cfg
}

fn settle(home: &Home, cfg: &mut Config) -> Result<(), String> {
    let path = crate::engine::ini_path(home);
    let Ok(ini) = std::fs::read_to_string(&path) else { return Ok(()) };
    if !adopt(cfg, &ini) {
        return Ok(());
    }
    // Ours first: without the note the menu's value would be lost.
    cfg.save(home)?;
    home::write_atomic(&path, cleared(&ini).as_bytes())
}

fn stable_path(home: &Home) -> PathBuf {
    crate::engine::ini_path(home).with_file_name("settings.stable.ini")
}

/// When the last stable settings were kept (seconds since 1970), if there are any.
pub fn stable_since(home: &Home) -> Option<u64> {
    kept_since(&stable_path(home))
}

/// The date of a file that says something.
pub(crate) fn kept_since(path: &Path) -> Option<u64> {
    let at = std::fs::metadata(path).ok().filter(|m| m.is_file() && m.len() > 0)?.modified().ok()?;
    Some(at.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs())
}

/// Puts the last stable settings in place of the game's file, and the options and experiments of
/// this window back to "as in the game menu" (they were part of what ran, and are in that file).
/// The former ones stay beside them: `settings.before.ini`, `config.before-stable.json`.
pub fn back_to_stable(home: &Home, cfg: &mut Config) -> Result<(), String> {
    let path = crate::engine::ini_path(home);
    let stable = std::fs::read_to_string(stable_path(home)).map_err(|_| "no_stable")?;
    if path.is_file() {
        std::fs::copy(&path, path.with_file_name("settings.before.ini")).map_err(|e| e.to_string())?;
    }
    if home.config_file().is_file() {
        std::fs::copy(home.config_file(), home.launcher().join("config.before-stable.json")).map_err(|e| e.to_string())?;
    }
    home::write_atomic(&path, cleared(&stable).as_bytes())?;
    // The size goes with the screen, not with what the game ran with.
    cfg.options.retain(|k, _| k == options::RESOLUTION);
    cfg.experiments.clear();
    cfg.save(home)
}

/// The newest files of the game menu's benchmark, for the report: their names in it and their paths.
pub fn benchmarks(home: &Home, most: usize) -> Vec<(String, PathBuf)> {
    let folder = crate::engine::ini_path(home).with_file_name("benchmarks");
    let own = |p: &Path| {
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
        stem.len() >= 15 && stem.bytes().all(|b| b.is_ascii_digit() || b == b'-')
    };
    let mut stems: Vec<PathBuf> = std::fs::read_dir(&folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json") && own(p))
        .collect();
    stems.sort();
    stems
        .iter()
        .rev()
        .take(most)
        .flat_map(|p| [p.with_extension("txt"), p.clone()])
        .filter_map(|p| Some((format!("benchmarks/{}", p.file_name()?.to_str()?), p)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;

    fn put(home: &Home, name: &str, text: &str) {
        let path = crate::engine::ini_path(home).with_file_name(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    fn file(home: &Home, name: &str) -> String {
        std::fs::read_to_string(crate::engine::ini_path(home).with_file_name(name)).unwrap()
    }
    #[test]
    fn picture_from_f10_wins_only_over_its_own_launch_choice() {
        let mut cfg = Config::default();
        cfg.picture = "series-s".into();
        let note = "launcher_passed = picture_mode=series-s\npicture_mode = ps5-pro\n";
        assert!(adopt(&mut cfg, note));
        assert_eq!(cfg.picture, "ps5-pro");
        assert!(!cleared(note).contains("picture_mode=series-s"));
        cfg.picture = "native-1440p".into();
        assert!(adopt(&mut cfg, note));
        assert_eq!(cfg.picture, "native-1440p");
        cfg.picture = "ps5-pro".into();
        assert!(adopt(&mut cfg, "launcher_passed = picture_mode=ps5-pro\npicture_mode = series-x\n"));
        assert_eq!(cfg.picture, "series-x");
    }

    fn with(pairs: &[(&str, &str)]) -> Config {
        Config { options: pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..Config::default() }
    }

    /// The other half of the engine's `should_keep_the_menus_later_choice_over_the_launchers_earlier_one`:
    /// the line is the one that test finds in the file.
    #[test]
    fn should_take_the_game_menus_later_choice_as_the_launchers_own() {
        let s = Scratch::new("agree");
        put(&s.0, "settings.ini", "; mine\r\n[picture]\r\nupscaler_mode = performance ; later\r\nlauncher_passed = upscaler_mode=balanced\r\nfuture_key = 7\r\n");
        let mut cfg = with(&[("upscaler_mode", "balanced"), ("motion_blur", "off")]);
        settle(&s.0, &mut cfg).unwrap();
        assert_eq!(cfg.options, with(&[("upscaler_mode", "performance"), ("motion_blur", "off")]).options);
        assert_eq!(Config::load(&s.0).options, cfg.options, "kept");
        assert_eq!(file(&s.0, "settings.ini"), "; mine\r\n[picture]\r\nupscaler_mode = performance ; later\r\nlauncher_passed = none\r\nfuture_key = 7\r\n");
        // Chosen here again: ours is the later one now, and nothing takes it back.
        cfg.options.insert("upscaler_mode".into(), "balanced".into());
        settle(&s.0, &mut cfg).unwrap();
        assert_eq!(cfg.options["upscaler_mode"], "balanced");
    }

    #[test]
    fn should_leave_to_the_menu_what_this_window_does_not_list() {
        let mut cfg = with(&[("upscaler", "dlss"), ("texture_detail", "full"), ("gamma", "15")]);
        let ini = "upscaler = xess\ntexture_detail = default\ngamma = 17\nlauncher_passed = upscaler=dlss, texture_detail=full, gamma=13\n";
        assert!(adopt(&mut cfg, ini));
        assert_eq!(cfg.options, with(&[("gamma", "15"), ("upscaler", "xess")]).options, "gamma changed here after that start");
        assert!(!adopt(&mut cfg, "gamma = 17\nlauncher_passed = none\n") && !adopt(&mut cfg, "gamma = 17\n"));
    }

    /// The new rows come back from the game menu like the others.
    #[test]
    fn should_take_back_the_ultrawide_and_dlss_5_choices_changed_in_the_game_menu() {
        let mut cfg = with(&[("ultrawide", "on"), ("neural_rendering", "on"), ("neural_rendering_scale", "100%"), ("ray_reconstruction", "on")]);
        let ini = "ultrawide = off\nneural_rendering = off\nneural_rendering_scale = 50%\nray_reconstruction = default\nlauncher_passed = ultrawide=on, neural_rendering=on, neural_rendering_scale=100%, ray_reconstruction=on\n";
        assert!(adopt(&mut cfg, ini));
        assert_eq!(cfg.options, with(&[("ultrawide", "off"), ("neural_rendering", "off"), ("neural_rendering_scale", "50%")]).options, "default is the game's own: as in the game");
        assert_eq!(cleared(ini).lines().last(), Some("launcher_passed = none"));
    }

    #[test]
    fn generator_and_multiplier_follow_f10_without_overwriting_newer_launcher_choices() {
        let s = Scratch::new("agree-generator");
        let mut cfg = with(&[("frame_generator", "dlss"), ("frame_generation", "2x")]);
        put(&s.0, "settings.ini", "frame_generator = xess\nlauncher_passed = frame_generator=dlss\n");
        settle(&s.0, &mut cfg).unwrap();
        assert_eq!(cfg.options["frame_generator"], "xess");
        assert_eq!(cfg.options["frame_generation"], "2x");
        assert!(file(&s.0, "settings.ini").contains("launcher_passed = none"));
        put(&s.0, "settings.ini", "frame_generation = 3x\nframe_generator = fsr\nlauncher_passed = frame_generation=2x, frame_generator=dlss\n");
        settle(&s.0, &mut cfg).unwrap();
        assert_eq!(cfg.options["frame_generation"], "3x");
        assert_eq!(cfg.options["frame_generator"], "xess");
    }

    #[test]
    fn should_show_what_the_game_file_holds_for_a_start_without_a_choice() {
        let ini = "[picture]\npicture_mode = series-s-fsr\nresolution = 2560x1440\nresolution_picked = f10\nupscaler_mode = ultra quality ; menu\nultrawide = default\nupscaler = xess\nnot_ours = 1\n";
        let now = in_game_of(ini, &Config::default());
        assert_eq!(now.values["upscaler_mode"], "ultra quality", "a value of two words");
        assert_eq!((now.values["upscaler"].as_str(), now.values["ultrawide"].as_str()), ("xess", "auto"), "one not offered here is shown too; default ultrawide is auto");
        assert_eq!(now.values["picture_mode"], "series-s-upscaled", "by its name of today");
        assert!(!now.values.contains_key("resolution"), "picked for no profile: Series S plays at the title's own size");
        assert!(!now.values.contains_key("not_ours") && now.profile.is_empty());
        let picked = in_game_of("resolution = 2560x1440\nresolution_picked = f10\n", &Config::default());
        assert_eq!(picked.values["resolution"], "2560x1440", "picked in the game menu");
        // A profile chosen here that the file has not seen yet sets its rows at the next start.
        let cfg = Config { picture: "native-1440p".into(), ..Config::default() };
        let fresh = in_game_of(ini, &cfg);
        assert_eq!((fresh.profile.as_slice(), fresh.values["resolution"].as_str()), (["upscaler", "frame_generation"].as_slice(), "2560x1440"));
        assert_eq!((fresh.values["upscaler"].as_str(), fresh.values["frame_generation"].as_str(), fresh.values["upscaler_mode"].as_str()), ("off", "off", "ultra quality"), "the profile's, the rest the file's");
        assert!(in_game_of("picture_mode = native-1440p\n", &cfg).profile.is_empty(), "seen: the file's values are the player's");
        assert_eq!(in_game_of("", &Config::default()).values.len(), 1, "only ultrawide, which is auto");
    }


    #[test]
    fn should_go_back_to_the_stable_settings_and_keep_the_former_ones() {
        let s = Scratch::new("stable");
        let mut cfg = with(&[("upscaler", "dlss"), ("resolution", "1920x1080")]);
        cfg.experiments.insert("SUSPECT_NV_FEED_QUEUES".into(), "1".into());
        cfg.save(&s.0).unwrap();
        put(&s.0, "settings.ini", "ray_tracing = full\n");
        assert_eq!((stable_since(&s.0), back_to_stable(&s.0, &mut cfg)), (None, Err("no_stable".into())));
        assert_eq!((file(&s.0, "settings.ini").as_str(), cfg.options.len()), ("ray_tracing = full\n", 2), "nothing changed");
        put(&s.0, "settings.stable.ini", "ray_tracing = off\nlauncher_passed = upscaler=dlss\n");
        assert!(stable_since(&s.0).is_some());
        back_to_stable(&s.0, &mut cfg).unwrap();
        assert_eq!(file(&s.0, "settings.ini"), "ray_tracing = off\nlauncher_passed = none\n");
        assert_eq!(file(&s.0, "settings.before.ini"), "ray_tracing = full\n");
        assert_eq!((cfg.options.len(), cfg.experiments.len()), (1, 0));
        assert_eq!(Config::load(&s.0), cfg);
        let former = std::fs::read_to_string(s.0.launcher().join("config.before-stable.json")).unwrap();
        assert!(former.contains("SUSPECT_NV_FEED_QUEUES") && former.contains("dlss"));
    }

    #[test]
    fn should_give_the_report_only_the_newest_benchmarks() {
        let s = Scratch::new("bench-files");
        for name in ["benchmarks/20261217-180409", "benchmarks/20261218-090000", "benchmarks/20261216-120000", "benchmarks/notes"] {
            for end in ["json", "txt"] {
                put(&s.0, &format!("{name}.{end}"), "{}");
            }
        }
        let names: Vec<String> = benchmarks(&s.0, 2).into_iter().map(|b| b.0).collect();
        assert_eq!(names, ["20261218-090000.txt", "20261218-090000.json", "20261217-180409.txt", "20261217-180409.json"].map(|n| format!("benchmarks/{n}")));
    }
}