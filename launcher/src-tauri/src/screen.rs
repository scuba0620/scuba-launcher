// SPDX-License-Identifier: GPL-3.0-or-later
//! The screen's shape and what the Ultrawide option of the engines up to 2.0.0-beta does with it, decided
//! as they decide it at start, so that this window says beforehand what the game will do. A later engine
//! has no such option: it plays in the shape of its output size, which is the screen's unless one is chosen.
//!
//! - Off: nothing, unless the output size is one the title does not list itself (21:9, 32:9,
//!   16:10): such a size always gets its shape.
//! - Auto: as On on a screen wider than 16:9, unless the player picked the output size.
//! - On: the picture, HUD and menus in the screen's shape.

use crate::options;
use serde::Serialize;
use std::collections::BTreeMap;

/// `TITLE_SIZES` of the engine's settings: the sizes the title lists itself, all 16:9.
const TITLE_SIZES: [(u32, u32); 5] = [(3840, 2160), (2560, 1440), (1920, 1080), (1664, 936), (1280, 720)];

/// `1920x1080` as a size.
pub fn size_of(v: &str) -> Option<(u32, u32)> {
    let (w, h) = v.trim().split_once('x')?;
    Some((w.parse().ok().filter(|&w| w > 0)?, h.parse().ok().filter(|&h| h > 0)?))
}

/// The engine's own test: wider than 16:9 beyond 1366x768's rounding. 16:10 is not.
pub fn wider_than_16_9((w, h): (u32, u32)) -> bool {
    u64::from(w) * 900 > u64::from(h) * 1616
}

/// The shape as screens are sold: "16:9", "16:10", "21:9" (2.33 to 2.40 to 1), "32:9", "4:3",
/// "5:4"; any other as its ratio to one ("1.90:1").
pub fn aspect((w, h): (u32, u32)) -> String {
    if w == 0 || h == 0 {
        return String::new();
    }
    // In thousandths, to compare without floating point.
    let r = u64::from(w) * 1000 / u64::from(h);
    let name = match r {
        7100..=7120 => "64:9",
        5330..=5340 => "48:9",
        3190..=3210 => "32:10",
        3300..=3800 => "32:9",
        2200..=2500 => "21:9",
        1740..=1800 => "16:9",
        1580..=1620 => "16:10",
        1320..=1340 => "4:3",
        1240..=1260 => "5:4",
        _ => {
            let hundredths = (u64::from(w) * 100 + u64::from(h) / 2) / u64::from(h);
            return format!("{}.{:02}:1", hundredths / 100, hundredths % 100);
        }
    };
    name.into()
}

/// What a start does with the picture's shape: "wide" (the Ultrawide patches, in the screen's
/// shape), "shape" (a size the title does not list: only its own shape) or "off".
pub fn outcome(wish: &str, size: Option<(u32, u32)>, picked: bool, monitor: Option<(u32, u32)>) -> &'static str {
    if size.is_some_and(|s| !TITLE_SIZES.contains(&s)) {
        return "shape";
    }
    let picked = size.is_some() && picked;
    match wish {
        "on" => "wide",
        "auto" if !picked && monitor.is_some_and(wider_than_16_9) => "wide",
        _ => "off",
    }
}

/// The engine reads only monitors within these sizes.
fn monitor(width: u32, height: u32) -> Option<(u32, u32)> {
    (width >= 640 && height >= 360).then_some((width, height))
}

#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Screen {
    pub width: u32,
    pub height: u32,
    /// "21:9" and so on; empty when the screen was not read.
    pub aspect: String,
    /// Wider than 16:9: Auto turns Ultrawide on there.
    pub wide: bool,
    /// What each choice of the Ultrawide row does at the next start, with the output size as it
    /// stands ([`outcome`]).
    pub will: BTreeMap<&'static str, &'static str>,
    /// The output size the next start uses and whether it is the player's own pick.
    pub size: String,
    pub picked: bool,
    /// The shape of each output size the window offers.
    pub sizes: BTreeMap<&'static str, String>,
}

/// The screen and the Ultrawide row's outcomes for a start at `size` (`picked`: the player's pick).
pub fn screen(width: u32, height: u32, size: Option<(String, bool)>) -> Screen {
    let m = monitor(width, height);
    let (text, picked) = size.unwrap_or_default();
    let s = size_of(&text);
    let sizes = options::ROWS.iter().filter(|r| r.key == options::RESOLUTION).flat_map(|r| r.values.iter()).filter_map(|v| Some((*v, aspect(size_of(v)?)))).collect();
    Screen {
        width,
        height,
        aspect: m.map(aspect).unwrap_or_default(),
        wide: m.is_some_and(wider_than_16_9),
        will: ["auto", "on", "off"].into_iter().map(|w| (w, outcome(w, s, picked, m))).collect(),
        size: s.map(|_| text).unwrap_or_default(),
        picked,
        sizes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The engine's own lists.
    #[test]
    fn should_call_wide_what_the_engine_calls_wide() {
        for s in [(2560, 1080), (3440, 1440), (3840, 1600), (3840, 1080), (5120, 1440), (5120, 2160), (4096, 2160)] {
            assert!(wider_than_16_9(s), "{s:?}");
        }
        for s in [(1920, 1080), (2560, 1440), (3840, 2160), (1366, 768), (1360, 768), (1920, 1200), (2560, 1600), (1280, 1024)] {
            assert!(!wider_than_16_9(s), "{s:?}");
        }
    }

    #[test]
    fn should_name_the_shape_of_each_screen() {
        for (s, name) in [
            ((1920, 1080), "16:9"),
            ((1366, 768), "16:9"),
            ((1360, 768), "16:9"),
            ((3840, 2160), "16:9"),
            ((1920, 1200), "16:10"),
            ((2560, 1600), "16:10"),
            ((1680, 1050), "16:10"),
            ((2560, 1080), "21:9"),
            ((3440, 1440), "21:9"),
            ((3840, 1600), "21:9"),
            ((5120, 2160), "21:9"),
            ((3840, 1080), "32:9"),
            ((5120, 1440), "32:9"),
            ((7680, 2160), "32:9"),
            ((1024, 768), "4:3"),
            ((1280, 1024), "5:4"),
            ((4096, 2160), "1.90:1"),
            ((5760, 1080), "48:9"),
        ] {
            assert_eq!(aspect(s), name, "{s:?}");
        }
        assert_eq!(aspect((0, 0)), "");
    }

    #[test]
    fn should_tell_what_each_ultrawide_choice_does_as_the_engine_plans_it() {
        let uw = Some((3440, 1440));
        let hd = Some((1920, 1080));
        let at_1080 = Some((1920, 1080));
        // The engine's `plan`: Off nothing, Auto only on a wide screen and a size not picked, On always.
        assert_eq!(outcome("off", at_1080, false, uw), "off");
        assert_eq!(outcome("auto", at_1080, false, uw), "wide");
        assert_eq!(outcome("auto", at_1080, false, hd), "off", "a 16:9 screen");
        assert_eq!(outcome("auto", at_1080, true, uw), "off", "a size the player picked is used as it is");
        assert_eq!(outcome("on", at_1080, true, hd), "wide");
        assert_eq!(outcome("auto", None, false, uw), "wide", "no size: the screen's");
        assert_eq!(outcome("auto", None, true, uw), "wide", "nothing picked without a size");
        assert_eq!(outcome("auto", None, false, None), "off", "the screen was not read");
        // A size the title does not list gets its shape whatever the row says.
        for wish in ["off", "auto", "on"] {
            assert_eq!(outcome(wish, Some((3440, 1440)), true, hd), "shape");
            assert_eq!(outcome(wish, Some((5120, 1440)), false, uw), "shape");
        }
    }

    #[test]
    fn spanning_desktops_are_detected() {
        for (w, h, expected) in [(5120, 1600, "32:10"), (11520, 2160, "48:9"), (15360, 2160, "64:9")] {
            let s = screen(w, h, None);
            assert_eq!(s.aspect, expected);
            assert_eq!(s.will["auto"], "wide");
        }
    }

    #[test]
    fn should_show_the_screen_and_the_shape_of_every_size_offered() {
        let s = screen(5120, 1440, Some(("1920x1080".into(), false)));
        assert_eq!((s.aspect.as_str(), s.wide, s.size.as_str(), s.picked), ("32:9", true, "1920x1080", false));
        assert_eq!((s.will["auto"], s.will["on"], s.will["off"]), ("wide", "wide", "off"));
        assert_eq!((s.sizes["3440x1440"].as_str(), s.sizes["5120x1440"].as_str(), s.sizes["1920x1200"].as_str()), ("21:9", "32:9", "16:10"));
        assert!(s.sizes.contains_key("2560x1080") && s.sizes.contains_key("3840x1600"), "21:9 sizes offered");
        let flat = screen(1920, 1080, Some(("2560x1440".into(), true)));
        assert_eq!((flat.aspect.as_str(), flat.wide, flat.will["auto"], flat.will["on"]), ("16:9", false, "off", "wide"));
        let unread = screen(0, 0, None);
        assert_eq!((unread.aspect.as_str(), unread.wide, unread.will["auto"], unread.size.as_str()), ("", false, "off", ""));
    }

    /// The engine's list of output sizes has the title's own five, and every size of its table has a shape.
    #[test]
    fn should_know_the_sizes_the_title_lists() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine/crates/suspect-game/src/settings.rs");
        let engine = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for (w, h) in TITLE_SIZES {
            assert!(engine.contains(&format!("c(\"{w}x{h}\", size({w}, {h}))")), "{w}x{h}");
        }
        let def = suspect_settings_core::registry::setting(suspect_settings_core::registry::SettingId::Resolution);
        let suspect_settings_core::registry::Kind::Enum(sizes) = def.kind else { panic!("not a list") };
        assert!(sizes.iter().filter_map(|c| size_of(c.text)).all(|s| ["16:9", "16:10", "21:9", "32:9"].contains(&aspect(s).as_str())));
    }
}
