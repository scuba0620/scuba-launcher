// SPDX-License-Identifier: GPL-3.0-or-later
//! Once, when the first engine after 2.0.0-beta is played or its settings are opened: what the player chose for
//! the earlier engines goes into `suspect.toml`. The choices are those a start of an earlier engine would use: the
//! game's `settings.ini`, the console profile, and over them the options of this window (`config.json`).
//!
//! Both files stay as they are, because the earlier engines go on using them, and a copy of each is kept beside
//! the note of what was brought and what has no equivalent (`launcher\settings-brought.json`).

use crate::home::{self, Config, Home};
use crate::settings::{self, Def};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use suspect_settings_core::own;
use suspect_settings_core::presets;
use suspect_settings_core::toml::{UnifiedDoc, UnifiedValue};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Brought {
    /// The earlier name and value, and the option it is now with its word.
    pub old: String,
    pub value: String,
    pub id: String,
    pub word: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Left {
    pub old: String,
    pub value: String,
    /// "none" (these engines have no such option), "value" (they have it without that value) or "keys" (the
    /// keyboard and mouse keys, which are set again in F10).
    pub why: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Report {
    pub at: u64,
    pub brought: Vec<Brought>,
    pub left: Vec<Left>,
    /// The folder with the copies of the earlier files ("": there was nothing to copy).
    pub copies: String,
}

fn note(home: &Home) -> PathBuf {
    home.launcher().join("settings-brought.json")
}

pub fn report(home: &Home) -> Option<Report> {
    serde_json::from_slice(&std::fs::read(note(home)).ok()?).ok()
}

/// What an earlier option is in the new file.
enum To {
    /// Options by id with their words.
    Is(Vec<(&'static str, String)>),
    /// It asks for what these engines do anyway, or it was no choice.
    Nothing,
    Left(&'static str),
}

fn is(id: &'static str, word: impl Into<String>) -> To {
    To::Is(vec![(id, word.into())])
}

fn to(key: &str, value: &str) -> To {
    let on = value == "on";
    match (key, value) {
        (_, "default" | "") => To::Nothing,
        ("resolution", _) => is("display.resolution", value),
        // Written by the first settings file of those engines, which did not take it.
        ("display_mode", "fullscreen") => To::Nothing,
        ("display_mode", _) => is("display.window_mode", value),
        // Only with Windows' own HDR on.
        ("hdr", "auto") => is("suspect.hdr_with_windows", "on"),
        ("hdr", _) => To::Is(vec![("display.hdr", if on { "on" } else { "off" }.into()), ("display.hdr_auto", if value == "off" { "off" } else { "on" }.into())]),
        // The title's own sliders; the engine's HDR options go by other units.
        ("hdr_peak_brightness", _) => is("suspect.game_hdr_peak", value),
        ("hdr_brightness", _) => is("suspect.game_hdr_brightness", value),
        ("hdr_black_level", _) => is("suspect.game_hdr_black_level", value),
        ("frame_rate", _) => is("display.frame_rate", if value == "unlimited" { "0" } else { value }),
        ("texture_bias", "off") => is("graphics.texture_bias", "0"),
        ("heat_haze", _) => is("graphics.heatwave", value),
        ("shadow_soft_shadows", _) => is("graphics.soft_shadows", value),
        ("tree_tessellation_enabled", _) => is("graphics.tree_tessellation", value),
        ("upscaler_sharpening", _) => is("graphics.sharpening", if value == "off" { "0" } else { value }),
        ("upscaler_sharpener", _) => is("graphics.sharpen_mode", value),
        ("neural_rendering", _) => is("graphics.dlss_nr", value),
        ("reflex", _) => is("graphics.latency_mode", match value { "on" => "reflex", "boost" => "reflex_boost", other => other }),
        ("frame_warp", "on") => is("graphics.latency_mode", "frame_warp"),
        ("frame_warp", _) => To::Nothing,
        // What each card can do: DLSS there chose its own way of generating, as "auto" does here.
        ("frame_generator", "dlss") => is("graphics.fg_backend", "auto"),
        ("frame_generator", _) => is("graphics.fg_backend", value),
        ("frame_generation", _) => is("graphics.fg_multiplier", value),
        ("skip_intro", _) => is("graphics.movies", if value == "off" { "all" } else { "intro" }),
        // On while a DualSense is there.
        ("ds_triggers" | "ds_haptics", "auto") => is("suspect.ds_effects", "auto"),
        ("ds_triggers" | "ds_haptics", _) => is(if key == "ds_triggers" { "controls.ds_triggers" } else { "controls.ds_haptics" }, if value == "off" { "off" } else { "on" }),
        ("ds_lightbar", _) => is("suspect.ds_lightbar_color", value),
        ("panel_scale", _) => is("suspect.monitor_scale", value),
        ("monitor_corner", _) => is("suspect.monitor_corner", value.replace("centre", "center").replace(' ', "-")),
        // The launcher's own choices shown there, and notes of the file.
        ("vram_target" | "kept_mips" | "inflate_cache" | "launcher_passed" | "resolution_picked" | "picture_mode", _) => To::Nothing,
        _ => same_name(key, value),
    }
}

/// Every other option kept its name: VIctory Suspect's own, the engine's and the title's fields.
fn same_name(key: &str, value: &str) -> To {
    let named = settings::all().filter(|d| d.key() == key);
    // F9's `monitor` is VIctory Suspect's own; the engine's `display.monitor` is the screen.
    let Some(def) = named.max_by_key(|d| matches!(d, Def::Own(_))) else { return To::Left("none") };
    match def.value(value) {
        Some(_) => To::Is(vec![(ids().iter().find(|i| **i == def.id()).map(String::as_str).unwrap_or_default(), value.into())]),
        None => To::Left("value"),
    }
}

/// The ids of the options, once.
fn ids() -> &'static [String] {
    static IDS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    IDS.get_or_init(|| settings::all().map(Def::id).collect())
}

fn values(ini: &str) -> impl Iterator<Item = (String, String)> + '_ {
    ini.lines().filter_map(|line| {
        let line = line.trim_start_matches('\u{feff}').trim();
        if line.starts_with([';', '#', '[']) {
            return None;
        }
        let (k, v) = line.split_once('=')?;
        Some((k.trim().to_string(), v.split([';', '#']).next().unwrap_or("").trim().to_string()))
    })
}

/// What the player chose for the earlier engines, by the names of then.
fn chosen(cfg: &Config, ini: &str) -> BTreeMap<String, String> {
    let mut all: BTreeMap<String, String> = values(ini).collect();
    // A size that only the first settings file put there is no choice; one picked, or that of the profile picked, is.
    all.remove(crate::options::RESOLUTION);
    let of_profile = crate::engine::picture_of(&crate::engine::shown_picture(cfg, ini)).is_some_and(|p| p.1.is_some());
    if let Some((size, _)) = crate::engine::start_size_of(cfg, ini).filter(|(_, picked)| *picked || of_profile) {
        all.insert(crate::options::RESOLUTION.into(), size);
    }
    // A console profile the file has not seen yet sets its rows at the next start.
    for (key, value) in crate::options::profile_rows(crate::agree::fresh_profile(cfg, ini)) {
        if *key != crate::options::RESOLUTION {
            all.insert((*key).into(), (*value).into());
        }
    }
    for (key, value) in cfg.options.iter().filter(|(k, v)| crate::options::known(k, v)) {
        all.insert(key.clone(), value.clone());
    }
    all.insert("skip_intro".into(), if cfg.skip_intro { "on" } else { "off" }.into());
    all
}

/// Puts the earlier choices into `doc`, over nothing it already says.
fn bring_into(doc: &mut UnifiedDoc, cfg: &Config, ini: &str) -> Report {
    let mut r = Report::default();
    let there = doc.clone();
    let put = |doc: &mut UnifiedDoc, r: &mut Report, old: &str, value: &str, id: &str, word: &str| {
        let (section, key) = id.rsplit_once('.').unwrap_or_default();
        if there.get(section, key).is_some() {
            return;
        }
        let Some((def, v)) = settings::find(id).and_then(|def| Some((def, def.value(word)?))) else {
            r.left.push(Left { old: old.into(), value: value.into(), why: "value".into() });
            return;
        };
        let word = def.word(&v).unwrap_or_else(|| word.into());
        // What the engine does anyway stays unsaid.
        if word == def.default() {
            return;
        }
        doc.set(section, key, v);
        r.brought.push(Brought { old: old.into(), value: value.into(), id: id.into(), word });
    };
    let all = chosen(cfg, ini);
    for (old, value) in &all {
        match to(old, value) {
            To::Nothing => {}
            To::Left(why) => r.left.push(Left { old: old.clone(), value: value.clone(), why: why.into() }),
            To::Is(options) => {
                for (id, word) in options {
                    // Frame Warp was over Reflex there too.
                    if old == "reflex" && all.get("frame_warp").is_some_and(|v| v == "on") {
                        continue;
                    }
                    put(doc, &mut r, old, value, id, &word);
                }
            }
        }
    }
    let picture = crate::engine::shown_picture(cfg, ini);
    if let Some((console, _)) = crate::engine::picture_of(&picture) {
        put(doc, &mut r, "picture_mode", &picture, "meta.console", console);
    }
    // The rest of a profile that the earlier file has not seen yet, and its name while its whole set holds.
    if let Some(mode) = presets::picture_mode(crate::options::picture_name(&picture)) {
        if !crate::agree::fresh_profile(cfg, ini).is_empty() {
            for (section, key, word) in mode.sets {
                let of_the_profile = matches!(*section, "raw_block" | own::SECTION) || *key == "scaling_mode";
                if of_the_profile && !all.contains_key(*key) {
                    put(doc, &mut r, "picture_mode", &picture, &format!("{section}.{key}"), word);
                }
            }
        }
        if there.get(own::SECTION, own::PICTURE_MODE).is_none() {
            doc.set(own::SECTION, own::PICTURE_MODE, mode.key);
            if presets::picture_mode_in(doc) == mode.key {
                let id = format!("{}.{}", own::SECTION, own::PICTURE_MODE);
                r.brought.push(Brought { old: "picture_mode".into(), value: picture.clone(), id, word: mode.key.into() });
            } else {
                doc.remove(own::SECTION, own::PICTURE_MODE);
            }
        }
    }
    if cfg.vram.profile == "custom" {
        let v = &cfg.vram;
        let mb = |n: u32| (n > 0).then(|| n.to_string());
        let listed = |id: &str, n: u32| mb(n).filter(|n| settings::find(id).is_some_and(|d| d.value(n).is_some()));
        // The caps here go by five.
        let share = (v.target_pct > 0).then(|| (v.target_pct / 5 * 5).clamp(50, 95).to_string());
        for (old, word, id) in [("target_pct", share, "graphics.vram_limit"), ("stream_budget_mb", mb(v.stream_budget_mb), "graphics.stream_budget"), ("card_budget_mb", mb(v.card_budget_mb), "graphics.card_budget"),
            ("kept_mips_mb", listed("suspect.kept_textures_mb", v.kept_mips_mb), "suspect.kept_textures_mb"), ("inflate_cache_mb", listed("suspect.inflate_cache_mb", v.inflate_cache_mb), "suspect.inflate_cache_mb")] {
            if let Some(word) = word {
                put(doc, &mut r, old, &word, id, &word);
            }
        }
    }
    // Without an option here, or with a size between those of the option, but read by these engines as they were:
    // exceptions, not settings.
    let tuned = [("SUSPECT_KEPT_MIPS_MB", "kept_textures_mb", cfg.vram.kept_mips_mb), ("SUSPECT_INFLATE_CACHE_MB", "inflate_cache_mb", cfg.vram.inflate_cache_mb)];
    let between = |key: &str, mb: u32| own::find(key).is_some_and(|d| d.word(&mb.to_string()).is_none());
    let tuned = tuned.into_iter().filter(|(_, key, mb)| cfg.vram.profile == "custom" && *mb > 0 && between(key, *mb)).map(|(k, _, mb)| (k.to_string(), mb.to_string()));
    for (name, value) in tuned.chain(cfg.experiments.clone()) {
        if !matches!(name.as_str(), "SUSPECT_KEPT_MIPS_MB" | "SUSPECT_INFLATE_CACHE_MB" | "SUSPECT_DSTORAGE_WORKERS") {
            r.left.push(Left { old: name, value, why: "none".into() });
        } else if settings::override_of(&there, &name).is_none() {
            doc.set(settings::OVERRIDES, &name, value.as_str());
            r.brought.push(Brought { old: name.clone(), value: value.clone(), id: format!("{}.{name}", settings::OVERRIDES), word: value });
        }
    }
    r
}

fn earlier_ini(home: &Home) -> String {
    std::fs::read_to_string(crate::engine::ini_path(home)).unwrap_or_default()
}

/// The settings a start uses now: the file's, with the earlier choices still to be brought. Writes nothing.
pub fn document(home: &Home, cfg: &Config) -> Result<UnifiedDoc, String> {
    let mut doc = settings::load(&settings::path(home))?;
    if report(home).is_none() {
        bring_into(&mut doc, cfg, &earlier_ini(home));
    }
    own_addons(&mut doc, cfg);
    Ok(doc)
}

/// The add-ons whose package is in the player's game files (`addons.rs`) are on until the player says otherwise.
fn own_addons(doc: &mut UnifiedDoc, cfg: &Config) {
    for found in crate::addons::look(Path::new(&cfg.game_dir)).iter().filter(|f| f.state == "installed") {
        let key = match found.key {
            "ultimate" => "ultimate_edition",
            "vice_city" => "vice_city_pack",
            _ => continue,
        };
        if doc.get("addons", key).is_none() {
            doc.set("addons", key, UnifiedValue::Bool(true));
        }
    }
}

/// Before the settings are shown or a start: the file is there, with the earlier choices in it. While an engine
/// runs with the file nothing is written.
pub fn settle(home: &Home, cfg: &Config) -> Result<(), String> {
    let path = settings::path(home);
    if settings::in_use(&path) {
        return Ok(());
    }
    let before = settings::load(&path)?;
    let mut doc = before.clone();
    let mut brought = None;
    if report(home).is_none() {
        let ini = earlier_ini(home);
        let mut r = bring_into(&mut doc, cfg, &ini);
        r.at = home::now();
        if home.data().join("bindings.ini").is_file() {
            r.left.push(Left { old: "bindings.ini".into(), value: String::new(), why: "keys".into() });
        }
        r.copies = copies(home)?;
        brought = Some(r);
    }
    own_addons(&mut doc, cfg);
    if doc != before || !path.is_file() {
        settings::save(&path, &doc)?;
        settings::seen(home)?;
    }
    if let Some(r) = brought {
        // After the file: a start cut between the two brings the same again.
        home::write_atomic(&note(home), serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?.as_bytes())?;
    }
    Ok(())
}

/// Copies of the files the choices are read from (and of a `suspect.toml` that was there), in a folder of their own.
fn copies(home: &Home) -> Result<String, String> {
    let dir = home.launcher().join("before-suspect-toml");
    let mut any = false;
    for from in [home.config_file(), crate::engine::ini_path(home), home.data().join("bindings.ini"), settings::path(home)] {
        let (true, Some(name)) = (from.is_file(), from.file_name()) else { continue };
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::copy(&from, dir.join(name)).map_err(|e| e.to_string())?;
        any = true;
    }
    Ok(if any { dir.display().to_string() } else { String::new() })
}

/// What an empty file gets from these choices.
#[cfg(test)]
pub fn brought_from(cfg: &Config, ini: &str) -> (UnifiedDoc, Report) {
    let mut doc = UnifiedDoc::new();
    let report = bring_into(&mut doc, cfg, ini);
    (doc, report)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;

    fn with(pairs: &[(&str, &str)]) -> Config {
        Config { options: pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..Config::default() }
    }
    fn word(doc: &UnifiedDoc, id: &str) -> String {
        settings::find(id).unwrap_or_else(|| panic!("{id}")).read(doc)
    }

    const INI: &str = "; mine\n[picture]\nlanguage = es\nresolution = 1920x1080 ; seed\ndisplay_mode = fullscreen\nupscaler = xess\nupscaler_mode = ultra quality\nmotion_blur = off\nexposure = +0.5\nframe_rate = unlimited\nhdr = off\nreflex = boost\nanisotropy = 16x\nultrawide = on\nmonitor = advanced\nmonitor_corner = top centre\npanel_scale = 125%\ncrowd_density = 50%\npad_a = B\ntree_quality = ultra\nshadow_soft_shadows = high\nds_strength_left = weak\nds_lightbar = red\nvsync = default\nlauncher_passed = none\n";

    #[test]
    fn the_choices_of_the_earlier_engines_come_along() {
        let mut cfg = with(&[("upscaler", "fsr"), ("frame_generation", "4x"), ("frame_generator", "dlss"), ("ray_tracing", "lite"), ("fps_mode", "on"), ("rt_local_shadows", "high")]);
        cfg.picture = "series-s".into();
        cfg.skip_intro = false;
        cfg.vram = crate::home::VramChoice { profile: "custom".into(), target_pct: 83, stream_budget_mb: 2500, kept_mips_mb: 512, inflate_cache_mb: 300, ..Default::default() };
        cfg.experiments = [("SUSPECT_DSTORAGE_WORKERS", "4"), ("SUSPECT_NV_FEED_QUEUES", "1")].map(|(k, v)| (k.to_string(), v.to_string())).into();
        let ini = format!("{INI}picture_mode = series-s\n");
        let (doc, report) = brought_from(&cfg, &ini);
        for (id, want) in [
            ("graphics.upscaler", "fsr"), // this window's over the file's
            ("graphics.upscaler_mode", "ultra-quality"),
            ("graphics.fg_multiplier", "4x"),
            ("graphics.fg_backend", "auto"),
            ("graphics.motion_blur", "off"),
            ("graphics.latency_mode", "reflex_boost"),
            ("graphics.movies", "all"),
            ("graphics.vram_limit", "80"),
            ("graphics.stream_budget", "2500"),
            ("graphics.soft_shadows", "high"),
            ("display.resolution", "match_monitor"), // put there by the first settings file, not picked
            ("display.window_mode", "borderless"),
            ("display.hdr_auto", "off"),
            ("meta.console", "series-s"),
            ("raw_block.tree_quality", "ultra"),
            ("raw_block.rt_local_shadows", "high"),
            ("suspect.ray_tracing", "lite"),
            ("suspect.fps_mode", "on"),
            ("suspect.monitor", "advanced"),
            ("suspect.monitor_corner", "top-center"),
            ("suspect.monitor_scale", "125%"),
            ("suspect.crowd_density", "50%"),
            ("suspect.pad_a", "B"),
            ("suspect.ds_strength_left", "weak"),
            ("suspect.ds_lightbar_color", "red"),
            ("suspect.ultrawide", "on"),
            ("suspect.anisotropy", "16x"),
            ("suspect.kept_textures_mb", "512"),
            ("display.exposure", "+0.5"),
            ("ui.language", "es"),
        ] {
            assert_eq!(word(&doc, id), want, "{id}");
        }
        let text = |section: &str, key: &str| doc.get(section, key).and_then(UnifiedValue::scalar_text);
        assert!(doc.section(settings::TITLE).next().is_none());
        assert_eq!(text(settings::OVERRIDES, "SUSPECT_DSTORAGE_WORKERS").as_deref(), Some("4"));
        assert_eq!(text(settings::OVERRIDES, "SUSPECT_KEPT_MIPS_MB"), None);
        assert_eq!(text(settings::OVERRIDES, "SUSPECT_INFLATE_CACHE_MB").as_deref(), Some("300"), "a size between those of the option");
        // What the engine does anyway is not written.
        for key in ["frame_rate", "resolution", "window_mode"] {
            assert_eq!(text("display", key), None, "{key}");
        }
        assert_eq!(text("graphics", "aniso_16"), None);
        let left: Vec<(&str, &str)> = report.left.iter().map(|l| (l.old.as_str(), l.why.as_str())).collect();
        assert_eq!(left, [("SUSPECT_NV_FEED_QUEUES", "none")]);
        assert!(report.brought.iter().any(|b| (b.old.as_str(), b.value.as_str(), b.id.as_str(), b.word.as_str()) == ("reflex", "boost", "graphics.latency_mode", "reflex_boost")));
    }

    /// A size picked in the old menu is a choice, and that of the profile picked; one the first file put there is not.
    #[test]
    fn only_a_size_the_player_picked_comes_along() {
        let size = |cfg: &Config, ini: &str| word(&brought_from(cfg, ini).0, "display.resolution");
        assert_eq!(size(&Config::default(), "resolution = 2560x1440\n"), "match_monitor");
        assert_eq!(size(&Config::default(), "resolution = 2560x1440\nresolution_picked = f10\n"), "2560x1440");
        assert_eq!(size(&with(&[("resolution", "3440x1440")]), ""), "3440x1440");
        let picks = Config { picture: "native-1440p".into(), ..Config::default() };
        assert_eq!(size(&picks, ""), "2560x1440", "the profile's own size");
        assert_eq!(word(&brought_from(&picks, "").0, "graphics.upscaler"), "off", "and its rows");
        assert_eq!(size(&Config { picture: "series-x".into(), ..Config::default() }, "resolution = 1920x1080\n"), "match_monitor");
    }

    /// A picture profile comes with its whole set and its name, unless the player changed something of it.
    #[test]
    fn a_picture_profile_comes_along_whole() {
        let of = |cfg: &Config, ini: &str| {
            let doc = brought_from(cfg, ini).0;
            ["suspect.picture_mode", "graphics.scaling_mode", "display.resolution", "meta.console"].map(|id| word(&doc, id))
        };
        let picks = |picture: &str| Config { picture: picture.into(), ..Config::default() };
        assert_eq!(of(&picks("1080p-to-1440p"), ""), ["1080p-to-1440p", "3/4", "2560x1440", "series-x"]);
        assert_eq!(of(&picks("series-s"), "")[0], "series-s");
        assert_eq!(word(&brought_from(&picks("ps5-pro"), "").0, "raw_block.bvh_quality"), "ultra");
        let own = Config { options: with(&[("upscaler", "dlss")]).options, ..picks("series-x") };
        assert_eq!(of(&own, "")[0], "custom");
    }

    #[test]
    fn hdr_and_the_dualsense_come_along_as_they_worked() {
        let of = |ini: &str, id: &str| word(&brought_from(&Config::default(), ini).0, id);
        assert_eq!((of("hdr = auto\n", "suspect.hdr_with_windows"), of("hdr = auto\n", "display.hdr")), ("on".into(), "off".into()));
        assert_eq!((of("hdr = on\n", "display.hdr"), of("hdr_peak_brightness = 1200\n", "suspect.game_hdr_peak")), ("on".into(), "1200".into()));
        assert_eq!((of("ds_triggers = auto\n", "suspect.ds_effects"), of("ds_triggers = off\n", "controls.ds_triggers")), ("auto".into(), "off".into()));
        assert_eq!((of("texture_bias = crisp\n", "graphics.texture_bias"), of("upscaler_mode = 70%\n", "graphics.upscaler_mode")), ("crisp".into(), "70%".into()));
    }

    #[test]
    fn it_happens_once_keeps_copies_and_changes_nothing_of_the_earlier_files() {
        let s = Scratch::new("carry");
        let home = &s.0;
        let ini = crate::engine::ini_path(home);
        std::fs::create_dir_all(ini.parent().unwrap()).unwrap();
        std::fs::write(&ini, INI).unwrap();
        std::fs::write(home.data().join("bindings.ini"), "Jump = Space\n").unwrap();
        let mut cfg = with(&[("vignette", "off")]);
        cfg.save(home).unwrap();
        // What a start would use is known before anything is written.
        assert_eq!(word(&document(home, &cfg).unwrap(), "graphics.vignette"), "off");
        assert!(!settings::path(home).exists() && report(home).is_none());
        settle(home, &cfg).unwrap();
        let r = report(home).unwrap();
        assert!(r.at > 0 && r.left.iter().any(|l| l.old == "bindings.ini" && l.why == "keys"));
        for name in ["config.json", "settings.ini", "bindings.ini"] {
            assert!(Path::new(&r.copies).join(name).is_file(), "{name}");
        }
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), INI);
        assert_eq!(word(&settings::load(&settings::path(home)).unwrap(), "suspect.monitor"), "advanced");
        // Later choices for an earlier engine stay with it, and an option put back here stays back.
        settings::reset(home, &["suspect.monitor".to_string()], false).unwrap();
        cfg.options.insert("vignette".into(), "on".into());
        settle(home, &cfg).unwrap();
        let doc = settings::load(&settings::path(home)).unwrap();
        assert_eq!((word(&doc, "suspect.monitor"), word(&doc, "graphics.vignette")), ("off".into(), "off".into()));
    }

    #[test]
    fn a_file_that_is_there_is_not_written_over() {
        let s = Scratch::new("carry-there");
        let path = settings::path(&s.0);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "[graphics]\nupscaler = \"off\"\n[later]\nkept = 7\n").unwrap();
        settle(&s.0, &with(&[("upscaler", "fsr"), ("vignette", "off")])).unwrap();
        let doc = settings::load(&path).unwrap();
        assert_eq!((word(&doc, "graphics.upscaler"), word(&doc, "graphics.vignette")), ("off".into(), "off".into()));
        assert_eq!(doc.get("later", "kept"), Some(&UnifiedValue::Int(7)));
        assert!(Path::new(&report(&s.0).unwrap().copies).join("suspect.toml").is_file());
    }

    /// The engine fills in its defaults only from a file that is there.
    #[test]
    fn a_new_player_gets_a_file_that_changes_nothing() {
        let s = Scratch::new("carry-new");
        settle(&s.0, &Config::default()).unwrap();
        let doc = settings::load(&settings::path(&s.0)).unwrap();
        assert_eq!(doc.get("meta", "schema_version"), Some(&UnifiedValue::Int(1)));
        assert!(settings::all().all(|d| doc.get(d.section(), d.key()).is_none()));
        let r = report(&s.0).unwrap();
        assert!(r.brought.is_empty() && r.left.is_empty() && r.copies.is_empty());
        // A file deleted by hand is made again, and nothing is brought a second time.
        std::fs::remove_file(settings::path(&s.0)).unwrap();
        settle(&s.0, &with(&[("vignette", "off")])).unwrap();
        assert_eq!(word(&settings::load(&settings::path(&s.0)).unwrap(), "graphics.vignette"), "on");
    }

    #[test]
    fn an_add_on_in_the_game_files_is_on_until_the_player_says_otherwise() {
        let s = Scratch::new("carry-addons");
        let game = s.0.root.join("game");
        std::fs::create_dir_all(game.join("DLC")).unwrap();
        std::fs::write(game.join(crate::home::GAME_EXE), "x").unwrap();
        std::fs::write(game.join("DLC").join("MicrosoftGame.config"), "<Game><StoreId>9PLVSSH8849X</StoreId></Game>").unwrap();
        let cfg = Config { game_dir: game.display().to_string(), ..Config::default() };
        settle(&s.0, &cfg).unwrap();
        let now = || settings::load(&settings::path(&s.0)).unwrap();
        assert_eq!((word(&now(), "addons.vice_city_pack"), word(&now(), "addons.ultimate_edition")), ("on".into(), "off".into()));
        settings::change(&s.0, &[settings::Change { id: "addons.vice_city_pack".into(), value: Some("off".into()) }]).unwrap();
        settle(&s.0, &cfg).unwrap();
        assert_eq!(word(&now(), "addons.vice_city_pack"), "off");
    }
}