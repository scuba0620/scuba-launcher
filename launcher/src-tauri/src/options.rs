// SPDX-License-Identifier: GPL-3.0-or-later
//! The rows of the game's own menu (F10, `settings.ini`) the launcher can set for a start. Every
//! one starts as "as in the game menu": nothing is sent and the game keeps what its menu says. A
//! chosen one goes to the engine as `VICTORY_F10_START` (`key=value;...`): the start value of that
//! row, which stays the player's to change in the game. The output size goes as `SUSPECT_RESOLUTION`.
//!
//! Keys and values are those of the engines up to 2.0.0-beta, which these rows are for alone; a later one has its
//! settings in `suspect.toml` (`settings.rs`), and `carry.rs` says what each row is there.

use crate::gpu::Features;
use serde::Serialize;
use std::collections::BTreeMap;

/// What a row needs of the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    Any,
    /// DLSS: every RTX card.
    Dlss,
    RayTracing,
    Reflex,
    /// Frame generation: every RTX card. NVIDIA's own on RTX 40 and 50; where it is not there the
    /// engine generates with FSR at 2x (`pick` of its `dlssfg.rs`), and
    /// the player's MFG Unlocker can lift NVIDIA's limits ([`generation`]).
    FrameGeneration,
    /// DLSS 5 (neural rendering): every RTX card; NVIDIA's driver decides at the start whether it
    /// makes it (today RTX 50 alone).
    NeuralRendering,
}

pub struct Row {
    /// The launcher section it is listed in.
    pub page: &'static str,
    pub group: &'static str,
    pub key: &'static str,
    pub need: Need,
    pub values: &'static [&'static str],
}

const fn row(page: &'static str, group: &'static str, key: &'static str, need: Need, values: &'static [&'static str]) -> Row {
    Row { page, group, key, need, values }
}

const OFF_ON: &[&str] = &["off", "on"];
const DENSITY: &[&str] = &["25%", "50%", "75%", "100%", "125%", "150%"];
const DETAIL: &[&str] = &["0.5", "0.75", "1", "1.5", "2", "4"];
const LEVELS: &[&str] = &["low", "medium", "high", "ultra"];
const STRENGTH: &[&str] = &["strong", "medium", "weak", "off"];

pub const RESOLUTION: &str = "resolution";
/// Picture, HUD and menus in the screen's shape: auto (screens wider than 16:9), on or off.
/// It has no "as in the game": the window shows the game's value when nothing is chosen here.
pub const ULTRAWIDE: &str = "ultrawide";
pub const PICTURES: &[&str] = &["series-s", "series-s-upscaled", "1080p-to-1440p", "1080p-upscaled", "native-1440p", "series-x", "ps5-pro"];

/// A picture profile by its name of today: settings saved earlier may have the former one.
pub fn picture_name(saved: &str) -> &str {
    match saved {
        "series-s-fsr" => "series-s-upscaled",
        "1080p-fsr" => "1080p-upscaled",
        name => name,
    }
}

/// The rows of this window a console profile sets, with their values (`PICTURE_MODES` of the
/// engine's settings): the profile puts them over the game's file at the first start after it is
/// picked.
pub fn profile_rows(profile: &str) -> &'static [(&'static str, &'static str)] {
    match picture_name(profile) {
        "series-s-upscaled" => &[(RESOLUTION, "default"), ("upscaler", "default"), ("upscaler_mode", "quality")],
        "ps5-pro" => &[("ray_tracing", "full"), ("rt_directional_shadows", "high"), ("rt_local_shadows", "high")],
        "series-s" | "series-x" => &[(RESOLUTION, "default"), ("upscaler", "off"), ("frame_generation", "off")],
        "1080p-to-1440p" | "native-1440p" => &[(RESOLUTION, "2560x1440"), ("upscaler", "off"), ("frame_generation", "off")],
        "1080p-upscaled" => &[(RESOLUTION, "2560x1440"), ("upscaler", "default"), ("upscaler_mode", "ultra quality")],
        _ => &[],
    }
}

pub const ROWS: &[Row] = &[
    row("graphics", "picture", RESOLUTION, Need::Any, &["1280x720", "1920x1080", "1920x1200", "2560x1080", "2560x1440", "2560x1600", "3440x1440", "3840x1600", "3840x2160", "3840x2400", "5120x1440"]),
    row("graphics", "picture", ULTRAWIDE, Need::Any, &["auto", "on", "off"]),
    row("graphics", "picture", "display_mode", Need::Any, &["borderless", "windowed"]),
    row("graphics", "picture", "hdr", Need::Any, &["auto", "off", "on"]),
    row("graphics", "picture", "exposure", Need::Any, &["-1.0", "-0.5", "-0.25", "0.0", "+0.25", "+0.5", "+1.0"]),
    row("graphics", "picture", "gamma", Need::Any, &["9", "11", "13", "15", "17", "19", "21"]),
    row("graphics", "detail", "texture_detail", Need::Any, &["full", "1 level down", "2 levels down"]),
    row("graphics", "detail", "texture_bias", Need::Any, &["off", "nyquist", "crisp"]),
    row("graphics", "detail", "anisotropy", Need::Any, &["2x", "4x", "8x", "16x"]),
    row("graphics", "detail", "lod_scale", Need::Any, DETAIL),
    row("graphics", "rt", "ray_tracing", Need::RayTracing, &["off", "lite", "full"]),
    row("graphics", "rt", "rt_directional_shadows", Need::RayTracing, LEVELS),
    row("graphics", "rt", "rt_local_shadows", Need::RayTracing, LEVELS),
    row("graphics", "effects", "motion_blur", Need::Any, OFF_ON),
    row("graphics", "effects", "depth_of_field", Need::Any, OFF_ON),
    row("graphics", "effects", "vignette", Need::Any, OFF_ON),
    row("graphics", "effects", "aim_vignette", Need::Any, OFF_ON),
    row("graphics", "effects", "dark_edges", Need::Any, OFF_ON),
    row("graphics", "effects", "heat_haze", Need::Any, OFF_ON),
    row("nvidia", "upscaling", "upscaler", Need::Any, &["off", "dlss", "fsr", "xess"]),
    row("nvidia", "upscaling", "upscaler_mode", Need::Any, &["native", "ultra quality", "70%", "quality", "balanced", "performance", "ultra performance"]),
    row("nvidia", "upscaling", "dlss_preset", Need::Dlss, &["J", "K", "L", "M"]),
    row("nvidia", "upscaling", "upscaler_sharpening", Need::Any, &["off", "0.2", "0.4", "0.6", "0.8", "1"]),
    row("nvidia", "upscaling", "ray_reconstruction", Need::Dlss, OFF_ON),
    row("nvidia", "upscaling", "rr_raw", Need::Dlss, OFF_ON),
    row("nvidia", "neural", "neural_rendering", Need::NeuralRendering, OFF_ON),
    row("nvidia", "neural", "neural_rendering_scale", Need::NeuralRendering, &["100%", "75%", "50%", "25%"]),
    row("nvidia", "latency", "reflex", Need::Reflex, &["off", "on", "boost"]),
    row("nvidia", "fg", "frame_generator", Need::FrameGeneration, &["auto", "dlss", "fsr", "xess"]),
    row("nvidia", "fg", "frame_generation", Need::FrameGeneration, &["off", "2x", "3x", "4x", "6x"]),
    row("performance", "limits", "frame_rate", Need::Any, &["20", "30", "40", "60", "120", "unlimited"]),
    row("performance", "limits", "vsync", Need::Any, OFF_ON),
    row("performance", "world", "fps_mode", Need::Any, &["off", "on", "max"]),
    row("performance", "world", "crowd_density", Need::Any, DENSITY),
    row("performance", "world", "traffic_density", Need::Any, DENSITY),
    row("performance", "world", "draw_scale", Need::Any, &["40%", "50%", "60%", "80%", "100%", "125%", "150%"]),
    row("settings", "game", "language", Need::Any, &["en", "es"]),
    row("settings", "game", "first_person", Need::Any, OFF_ON),
    row("settings", "game", "first_person_fov", Need::Any, &["80", "90", "100", "110", "120"]),
    row("settings", "game", "weather_fix", Need::Any, OFF_ON),
    row("settings", "game", "rain_fix", Need::Any, OFF_ON),
    row("settings", "game", "discord_presence", Need::Any, OFF_ON),
    row("settings", "game", "panel_scale", Need::Any, &["75%", "100%", "125%", "150%", "200%"]),
    // Where F9's monitor is. Its size (`monitor`) is not a row here: F9 saves it without a
    // `launcher_passed` note, so a value sent at each start would undo the player's F9 choice.
    row("settings", "game", "monitor_corner", Need::Any, &["top left", "top centre", "top right", "bottom left", "bottom right"]),
    row("settings", "controller", "ds_triggers", Need::Any, &["on", "off", "auto"]),
    row("settings", "controller", "ds_haptics", Need::Any, &["auto", "on", "off"]),
    row("settings", "controller", "ds_lightbar", Need::Any, &["blue", "red", "amber", "magenta", "white", "off"]),
    row("settings", "controller", "ds_strength_left", Need::Any, STRENGTH),
    row("settings", "controller", "ds_strength_right", Need::Any, STRENGTH),
];

fn has(f: &Features, need: Need) -> bool {
    match need {
        Need::Any => true,
        Need::Dlss => f.dlss,
        Need::RayTracing => f.ray_tracing,
        Need::Reflex => f.reflex,
        Need::FrameGeneration => f.dlss,
        Need::NeuralRendering => !f.neural_rendering.is_empty(),
    }
}

/// DLSS requires RTX. FSR and XeSS are independent of that choice.
fn value_works(key: &str, value: &str, f: &Features) -> bool {
    match (key, value) {
        ("upscaler", "dlss") => f.dlss,
        ("frame_generator", "dlss") => f.dlss,
        _ => true,
    }
}

/// What a frame generation count gives on this card, as the engine decides it (`dlssfg.rs`):
/// "" NVIDIA's own generation, as asked (on RTX 50 up to 6x where the driver offers it);
/// "unlocker" NVIDIA's generation past the card's limits through the player's MFG Unlocker
/// (unofficial; FSR at 2x where it does not make NVIDIA's generation run); "fsr" AMD's FSR at 2x,
/// which the engine takes where NVIDIA's is not there; "stays_2x" FSR at 2x as well, because more
/// needs an RTX 50 or the MFG Unlocker (or, with `frame_generation_why` "hags", the GPU
/// scheduling NVIDIA's generation needs).
pub fn generation(value: &str, f: &Features, unlocker: bool) -> &'static str {
    let Some(count) = value.strip_suffix('x').and_then(|n| n.parse::<u32>().ok()) else { return "" };
    if f.frame_generation >= count {
        ""
    } else if unlocker && f.dlss && f.frame_generation_why != "hags" {
        "unlocker"
    } else if count == 2 {
        "fsr"
    } else {
        "stays_2x"
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Listed {
    pub page: &'static str,
    pub group: &'static str,
    pub key: &'static str,
    pub values: Vec<&'static str>,
    /// What a value gives on this card where it is not simply what it says ([`generation`]).
    pub notes: BTreeMap<&'static str, &'static str>,
}

/// The rows and values that work on this card; `unlocker`: the player's MFG Unlocker is set.
pub fn listed(f: &Features, unlocker: bool) -> Vec<Listed> {
    ROWS.iter()
        .filter(|r| has(f, r.need))
        .map(|r| {
            let values: Vec<&str> = r.values.iter().copied().filter(|v| value_works(r.key, v, f)).collect();
            let notes = if r.key == "frame_generation" { values.iter().map(|v| (*v, generation(v, f, unlocker))).filter(|(_, n)| !n.is_empty()).collect() } else { BTreeMap::new() };
            Listed { page: r.page, group: r.group, key: r.key, values, notes }
        })
        .collect()
}

pub fn known(key: &str, value: &str) -> bool {
    ROWS.iter().any(|r| r.key == key && r.values.contains(&value))
}

/// What a start sends of the choices, those that work on this card: the output size apart, then
/// the `key=value;...` list (`None`: nothing chosen).
pub fn plan(chosen: &BTreeMap<String, String>, f: &Features) -> (Option<String>, Option<String>) {
    let mut size = None;
    let mut pairs = Vec::new();
    for r in ROWS.iter().filter(|r| has(f, r.need)) {
        let Some(value) = chosen.get(r.key).filter(|v| r.values.contains(&v.as_str()) && value_works(r.key, v, f)) else { continue };
        if r.key == RESOLUTION {
            size = Some(value.clone());
            continue;
        }
        pairs.push(format!("{}={value}", r.key));
    }
    (size, (!pairs.is_empty()).then(|| pairs.join(";")))
}

/// The part of a start's options that changes what a preparation makes: the screen effects are
/// translated into the shaders.
pub fn prepared_part(start: &str) -> String {
    const SHADERS: [&str; 4] = ["depth_of_field", "vignette", "dark_edges", "heat_haze"];
    start.split(';').filter(|p| p.split_once('=').is_some_and(|(k, _)| SHADERS.contains(&k))).collect::<Vec<_>>().join(";")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::{features, Arch, Card};

    fn card(arch: Arch) -> Features {
        let c = Card { arch, feature_level_12: true, mesh_shaders: true, ray_tracing: if arch.rtx() { 11 } else { 0 }, ..Card::default() };
        features(Some(&c), Some(true))
    }
    fn offers(f: &Features, key: &str, value: &str) -> bool {
        listed(f, false).iter().any(|r| r.key == key && r.values.contains(&value))
    }
    /// The frame generation row's notes, value by value ("": as it says).
    fn notes(f: &Features, unlocker: bool) -> Vec<(&'static str, &'static str)> {
        let rows = listed(f, unlocker);
        let Some(row) = rows.iter().find(|r| r.key == "frame_generation") else { return Vec::new() };
        row.values.iter().map(|v| (*v, row.notes.get(v).copied().unwrap_or(""))).collect()
    }
    fn chosen(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect()
    }

    #[test]
    fn should_list_only_what_the_card_supports() {
        let (rtx30, rtx40, rtx50, gtx) = (card(Arch::Ampere), card(Arch::Ada), card(Arch::Blackwell), card(Arch::TuringGtx));
        assert!(offers(&rtx30, "upscaler", "dlss") && offers(&rtx30, "upscaler", "fsr"));
        for f in [&rtx30, &rtx40, &rtx50] {
            assert!(["off", "2x", "3x", "4x", "6x"].iter().all(|v| offers(f, "frame_generation", v)), "every count on every RTX card, said for what it gives");
        }
        assert!(!listed(&gtx, true).iter().any(|r| r.key == "frame_generation"), "no frame generation offered without RTX");
        assert!(offers(&gtx, "upscaler", "fsr") && !offers(&gtx, "upscaler", "dlss") && !offers(&gtx, "ray_tracing", "full"));
    }

    /// What each count gives on each card, with and without the player's MFG Unlocker.
    #[test]
    fn should_say_what_each_frame_generation_count_gives_on_each_card() {
        let both = |arch: Arch| (notes(&card(arch), false), notes(&card(arch), true));
        let off_fsr_stays = vec![("off", ""), ("2x", "fsr"), ("3x", "stays_2x"), ("4x", "stays_2x"), ("6x", "stays_2x")];
        let unlocked = vec![("off", ""), ("2x", "unlocker"), ("3x", "unlocker"), ("4x", "unlocker"), ("6x", "unlocker")];
        for arch in [Arch::Turing, Arch::Ampere] {
            assert_eq!(both(arch), (off_fsr_stays.clone(), unlocked.clone()), "{arch:?}: FSR at 2x; NVIDIA's only through the unlocker");
        }
        let (alone, with) = both(Arch::Ada);
        assert_eq!(alone, vec![("off", ""), ("2x", ""), ("3x", "stays_2x"), ("4x", "stays_2x"), ("6x", "stays_2x")], "RTX 40: 2x NVIDIA's own");
        assert_eq!(with, vec![("off", ""), ("2x", ""), ("3x", "unlocker"), ("4x", "unlocker"), ("6x", "unlocker")]);
        let native = vec![("off", ""), ("2x", ""), ("3x", ""), ("4x", ""), ("6x", "")];
        assert_eq!(both(Arch::Blackwell), (native.clone(), native), "RTX 50: up to 6x NVIDIA's own, unlocker or not");
        // Without the GPU scheduling NVIDIA's generation needs, FSR at 2x whatever is set.
        let mut no_hags = card(Arch::Blackwell);
        (no_hags.frame_generation, no_hags.frame_generation_why) = (1, "hags");
        assert_eq!(notes(&no_hags, true), off_fsr_stays);
        assert!(notes(&card(Arch::TuringGtx), true).is_empty());
    }

    #[test]
    fn should_know_the_former_names_of_the_picture_profiles() {
        for old in ["series-s-fsr", "1080p-fsr"] {
            assert!(!PICTURES.contains(&old) && PICTURES.contains(&picture_name(old)), "{old}");
        }
        for now in PICTURES {
            assert_eq!(picture_name(now), *now);
        }
    }

    #[test]
    fn explicit_generator_and_multiplier_round_trip_independently() {
        let f = card(Arch::Ampere);
        for generator in ["auto", "dlss", "fsr", "xess"] {
            let picks = chosen(&[("upscaler", "xess"), ("frame_generator", generator), ("frame_generation", "2x")]);
            let sent = plan(&picks, &f).1.unwrap();
            assert_eq!(sent, format!("upscaler=xess;frame_generator={generator};frame_generation=2x"));
        }
        assert_eq!(plan(&chosen(&[("frame_generator","xess")]), &f).1.as_deref(), Some("frame_generator=xess"));
        assert!(!known("frame_generator","unavailable"));
        assert!(!known("texture_bias","unavailable"));
    }

    #[test]
    fn should_send_only_what_was_chosen_and_works_here() {
        let picks = chosen(&[("resolution", "1920x1080"), ("upscaler", "dlss"), ("upscaler_mode", "native"), ("frame_generation", "4x"), ("gamma", "99"), ("nope", "1")]);
        let sent = "upscaler=dlss;upscaler_mode=native;frame_generation=4x";
        assert_eq!(plan(&picks, &card(Arch::Blackwell)).1.unwrap(), sent);
        // Changing the count alone must preserve the engine selection.
        assert_eq!(plan(&picks, &card(Arch::Ampere)), (Some("1920x1080".into()), Some(sent.into())));
        assert_eq!(plan(&picks, &card(Arch::Ada)).1.unwrap(), sent);
        assert_eq!(plan(&picks, &card(Arch::TuringGtx)).1.unwrap(), "upscaler_mode=native", "no DLSS and no frame generation without RTX");
        assert_eq!(plan(&chosen(&[("frame_generation", "off")]), &card(Arch::Ampere)).1.unwrap(), "frame_generation=off");
        assert_eq!(plan(&chosen(&[]), &card(Arch::Ada)), (None, None));
    }

    /// Every row, with each of its values, is an option of the later engines: a player who goes on to one keeps
    /// the choice.
    #[test]
    fn every_row_is_an_option_of_the_later_engines() {
        let carried = |key: &str, value: &str| {
            let picks = crate::home::Config { options: chosen(&[(key, value)]), ..Default::default() };
            let (_, report) = crate::carry::brought_from(&picks, "");
            !report.left.iter().any(|l| l.old == key)
        };
        for r in ROWS {
            for v in r.values {
                assert!(carried(r.key, v), "{}={v}", r.key);
            }
        }
    }

    /// The console profiles' rows are values this window knows.
    #[test]
    fn should_know_the_rows_a_console_profile_sets() {
        for p in PICTURES {
            for (k, v) in profile_rows(p) {
                assert!(*v == "default" || known(k, v), "{p}: {k}={v}");
            }
            assert!(crate::engine::picture_of(p).is_some(), "{p}");
        }
        assert!(profile_rows("").is_empty() && profile_rows("custom").is_empty());
    }
    /// DLSS 5 on every RTX card (NVIDIA's driver decides at the start), each one apart from Ray
    /// Reconstruction; neither without RTX.
    #[test]
    fn should_offer_dlss_5_and_ray_reconstruction_on_every_rtx_card() {
        let picks = chosen(&[("ray_reconstruction", "on"), ("neural_rendering", "on"), ("neural_rendering_scale", "75%")]);
        for arch in [Arch::Turing, Arch::Ampere, Arch::Ada, Arch::Blackwell] {
            let f = card(arch);
            assert!(offers(&f, "ray_reconstruction", "on") && offers(&f, "neural_rendering", "on") && offers(&f, "neural_rendering_scale", "50%"), "{arch:?}");
            assert_eq!(plan(&picks, &f).1.unwrap(), "ray_reconstruction=on;neural_rendering=on;neural_rendering_scale=75%", "{arch:?}: each one apart");
        }
        let gtx = card(Arch::TuringGtx);
        assert!(!listed(&gtx, true).iter().any(|r| r.key == "ray_reconstruction" || r.key.starts_with("neural")));
        assert_eq!(plan(&picks, &gtx), (None, None), "not sent without RTX");
    }

    #[test]
    fn should_send_the_ultrawide_choice_without_touching_what_is_prepared() {
        let gtx = card(Arch::TuringGtx);
        assert!(offers(&gtx, ULTRAWIDE, "auto") && offers(&gtx, ULTRAWIDE, "on") && offers(&gtx, ULTRAWIDE, "off"), "every card");
        let (size, rows) = plan(&chosen(&[(ULTRAWIDE, "on"), ("resolution", "3440x1440")]), &gtx);
        assert_eq!((size.as_deref(), rows.as_deref()), (Some("3440x1440"), Some("ultrawide=on")));
        assert_eq!(plan(&chosen(&[(ULTRAWIDE, "wide")]), &gtx), (None, None), "not a value of the row");
        let rows = rows.unwrap();
        assert_eq!(prepared_part(&rows), "", "the shaders do not depend on it");
        assert_eq!(prepared_part("neural_rendering=on;neural_rendering_scale=50%;vignette=off"), "vignette=off");
    }

    /// F9's monitor at the top centre (or a corner) on every card, sent as the engine's row and
    /// without touching what is prepared; its size stays F9's own.
    #[test]
    fn should_send_the_monitor_position_without_touching_what_is_prepared() {
        let gtx = card(Arch::TuringGtx);
        for v in ["top left", "top centre", "top right", "bottom left", "bottom right"] {
            assert!(offers(&gtx, "monitor_corner", v), "{v}");
            let (_, rows) = plan(&chosen(&[("monitor_corner", v), ("vignette", "off")]), &card(Arch::Ada));
            let rows = rows.unwrap();
            assert!(rows.contains(&format!("monitor_corner={v}")), "{rows}");
            assert_eq!(prepared_part(&rows), "vignette=off", "{v}: the shaders do not depend on it");
        }
        let listed = listed(&gtx, false);
        let row = listed.iter().find(|r| r.key == "monitor_corner").unwrap();
        assert_eq!((row.page, row.group), ("settings", "game"));
        assert_eq!(plan(&chosen(&[("monitor_corner", "top center")]), &gtx), (None, None), "the engine's spelling alone");
        assert!(!ROWS.iter().any(|r| r.key == "monitor"), "F9 keeps its own size");
    }
}
