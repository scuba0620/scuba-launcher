// SPDX-License-Identifier: GPL-3.0-or-later
//! The card's memory, by what the card has and by what Windows really lets the game use (the
//! budget, which moves with the other programs open). A profile changes caches and protections
//! only. Anything that would change the picture (texture detail, ray tracing, render scale) is a
//! suggestion the player applies, never something done behind their back.

use crate::gpu::Pc;
use crate::home::VramChoice;
use serde::Serialize;
use scuba_settings_core::adaptive::{self, Machine, Preference, Tier};

/// The class of a card of `vram_mb` in GB (`adaptive.rs`: 4 to 32, a driver's slightly smaller
/// number allowed for).
pub fn tier(vram_mb: u64) -> u32 {
    Tier::of(vram_mb).gigabytes()
}

/// The class the start goes by: the card's own, lowered when the budget of this moment is much
/// smaller (other programs hold the card, or it is shared).
pub fn effective_tier(vram_mb: u64, budget_mb: u64) -> u32 {
    Tier::effective(vram_mb, budget_mb).gigabytes()
}

pub const KEPT_MIPS: (u32, u32) = (128, 4096);
pub const STREAM_BUDGET: (u32, u32) = (1000, 16_000);
pub const CARD_BUDGET: (u32, u32) = (2048, 49_152);
pub const INFLATE_CACHE: (u32, u32) = (128, 2048);
pub const TARGET_PCT: (u32, u32) = (50, 95);

/// What a start sends: engine switches and arguments.
#[derive(Debug, Default, PartialEq, Clone)]
pub struct Plan {
    pub env: Vec<(String, String)>,
    pub args: Vec<String>,
}

fn within(value: u32, range: (u32, u32)) -> Option<u32> {
    (value > 0).then(|| value.clamp(range.0, range.1))
}

/// The start's memory settings. "auto": the VRAM guard where the card needs it, which past 90% of
/// the budget drops caches (textures kept in case they are needed again) and gives empty memory
/// back until 85%; nothing the player sees is lowered. The engine decides it by the card's first
/// budget (`SCUBA_NV_VRAM_GUARD=auto`: on under 10 GiB), so a card of 12 GB or more keeps its
/// caches. "engine": nothing is sent. "custom": the player's values.
pub fn plan(choice: &VramChoice) -> Plan {
    let mut p = Plan::default();
    let mut set = |k: &str, v: String| p.env.push((k.into(), v));
    match choice.profile.as_str() {
        "engine" => {}
        "custom" => {
            set("SCUBA_NV_VRAM_GUARD", if choice.guard { "1" } else { "0" }.into());
            if let Some(v) = within(choice.target_pct, TARGET_PCT) {
                set("SCUBA_VRAM_TARGET_PCT", v.to_string());
            }
            if let Some(v) = within(choice.kept_mips_mb, KEPT_MIPS) {
                set("SCUBA_KEPT_MIPS_MB", v.to_string());
            }
            if let Some(v) = within(choice.inflate_cache_mb, INFLATE_CACHE) {
                set("SCUBA_INFLATE_CACHE_MB", v.to_string());
            }
            for (flag, value, range) in [("--stream-budget", choice.stream_budget_mb, STREAM_BUDGET), ("--card-budget", choice.card_budget_mb, CARD_BUDGET)] {
                if let Some(v) = within(value, range) {
                    p.args.extend([flag.to_string(), v.to_string()]);
                }
            }
        }
        _ => set("SCUBA_NV_VRAM_GUARD", "auto".into()),
    }
    p
}

/// A starting point for the game's options on a class of card. `options` are game menu rows
/// (`options.rs`), `picture` the console profile. Not a measurement: the page says so.
#[derive(Debug, Serialize, PartialEq, Clone)]
pub struct Suggestion {
    pub tier: u32,
    pub picture: &'static str,
    pub options: Vec<(&'static str, &'static str)>,
    /// The same for an engine with `scuba.toml`: options by id with their words (`settings.rs`), the console among
    /// them.
    pub settings: Vec<(String, &'static str)>,
    /// The three starts the window offers, from the fastest to the best looking; empty without a card.
    pub starts: Vec<Start>,
}

/// One of the three starts: whole sets of the same options, so that one takes the place of another.
#[derive(Debug, Serialize, PartialEq, Clone)]
pub struct Start {
    pub key: &'static str,
    pub settings: Vec<(String, &'static str)>,
}

/// The starts for `machine`: the profiles of the game menu, with NVIDIA's frame generation at 2x on the cards that
/// have it of their own, and with what the sessions played with Scuba say on top. At 4K an RTX 5070 Ti drew about 27
/// frames a second at DLSS Balanced and 35 at Performance: a slower card is not asked for more than Performance there,
/// nor one of its speed for more than Balanced.
fn starts(machine: &Machine, f: &crate::gpu::Features, tier: u32, speed: u8, picture: &'static str) -> Vec<Start> {
    let strong = tier >= 12 && speed >= 3;
    [("smooth", Preference::Performance), ("balanced", Preference::Balanced), ("best", Preference::Quality)]
        .map(|(key, preference)| {
            let best = key == "best";
            let mut set: Vec<(String, &'static str)> = Vec::new();
            for a in adaptive::plan(machine, preference).advice {
                let value = match a.key {
                    "ray_tracing" if !f.ray_tracing => continue,
                    "latency_mode" if !f.reflex => continue,
                    "fg_multiplier" => continue,
                    "upscaler" if !f.dlss => "fsr",
                    "upscaler_mode" if machine.height > 1600 && speed <= 3 => "perf",
                    "upscaler_mode" if machine.height > 1600 && speed == 4 && a.value != "perf" => "balanced",
                    "ray_tracing" if best && strong && a.value == "off" => "lite",
                    _ => a.value,
                };
                set.push((format!("{}.{}", a.section, a.key), value));
            }
            if f.ray_reconstruction {
                set.push(("graphics.ray_reconstruction".into(), if best && strong { "on" } else { "off" }));
            }
            // It takes memory of its own: not on a card with little of it.
            set.push(("graphics.fg_multiplier".into(), if f.frame_generation >= 2 && tier >= 8 { "2x" } else { "off" }));
            set.push(("meta.console".into(), picture));
            Start { key, settings: set }
        })
        .into()
}

/// A recommendation as the engines up to 2.0.0-beta name it.
fn former(key: &'static str, value: &'static str) -> (&'static str, &'static str) {
    match (key, value) {
        ("latency_mode", "reflex") => ("reflex", "on"),
        ("latency_mode", "reflex_boost") => ("reflex", "boost"),
        ("latency_mode", _) => ("reflex", "off"),
        ("fg_multiplier", _) => ("frame_generation", value),
        ("upscaler_mode", "perf") => (key, "performance"),
        ("upscaler_mode", "ultra-quality") => (key, "ultra quality"),
        _ => (key, value),
    }
}

/// The game menu's Balanced profile for this PC (`adaptive.rs`, the same there and here), and the
/// console profile of the class. `output`: the size chosen in this window, else the screen's.
pub fn suggestion(pc: &Pc, output: Option<&str>) -> Suggestion {
    let (card, f) = (pc.card.clone().unwrap_or_default(), &pc.features);
    let size = output.and_then(|o| o.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
    let (width, height) = size.unwrap_or((pc.width, pc.height));
    let laptop = card.name.contains("Laptop") || card.name.contains("Max-Q");
    let speed = adaptive::speed(&card.name, laptop);
    let machine = Machine { gpu: card.name, nvidia: true, vram_mb: card.vram_mb, budget_mb: card.budget_mb, laptop, on_battery: false, threads: pc.threads, width, height };
    let tier = Tier::effective(card.vram_mb, card.budget_mb).gigabytes();
    let works = |key: &str| match key {
        "ray_tracing" => f.ray_tracing,
        "latency_mode" => f.reflex,
        "fg_multiplier" => f.frame_generation >= 2,
        _ => true,
    };
    let advice: Vec<_> = adaptive::plan(&machine, Preference::Balanced)
        .advice
        .into_iter()
        .filter(|a| works(a.key))
        .map(|a| if a.key == "upscaler" && !f.dlss { adaptive::Advice { value: "fsr", ..a } } else { a })
        .collect();
    // The larger console profile draws more: for the memory and the speed, not one of them.
    let picture = if tier >= 12 && speed.unwrap_or(3) >= 3 { "series-x" } else { "series-s" };
    let options = advice.iter().map(|a| former(a.key, a.value)).filter(|(k, v)| crate::options::known(k, v)).collect();
    let settings = advice.iter().map(|a| (format!("{}.{}", a.section, a.key), a.value)).chain([("meta.console".to_string(), picture)]).collect();
    let starts = if pc.card.is_some() { starts(&machine, f, tier, speed.unwrap_or(3), picture) } else { Vec::new() };
    Suggestion { tier, picture, options, settings, starts }
}

/// How a session's peak use stands against its budget, in percent: "ok", "tight" (90 and over:
/// the driver starts moving memory to the PC) or "over" (past the budget: long stalls, and the
/// device can be removed).
pub fn state(peak_mb: u64, budget_mb: u64) -> &'static str {
    if budget_mb == 0 {
        return "unknown";
    }
    match peak_mb * 100 / budget_mb {
        0..=89 => "ok",
        90..=100 => "tight",
        _ => "over",
    }
}

/// What is worth trying after a session, as codes the page explains. It separates a card whose
/// memory overflowed from a device lost with memory to spare, which lowering textures would not fix.
pub fn advice(peak_mb: u64, budget_mb: u64, shared_mb: u64, device_lost: bool, streamline_errors: u32, guard: bool) -> Vec<&'static str> {
    let mut out = Vec::new();
    let memory = state(peak_mb, budget_mb);
    match memory {
        "over" => {
            if !guard {
                out.push("guard");
            }
            out.extend(["textures", "close_programs"]);
        }
        "tight" if !guard => out.push("guard"),
        _ => {}
    }
    if memory != "over" && shared_mb > 1536 {
        out.push("shared");
    }
    if device_lost && memory != "over" {
        // The memory did not overflow: look at the driver path instead.
        if streamline_errors > 0 {
            out.push("streamline");
        }
        out.extend(["dred", "async_compute", "driver"]);
    } else if device_lost {
        out.push("dred");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::{features, Arch, Card};

    #[test]
    fn should_put_each_card_in_its_class() {
        for (mb, t) in [(3962, 4), (5980, 6), (8018, 8), (10_053, 10), (12_072, 12), (16_048, 16), (20_470, 20), (24_142, 24), (32_000, 32), (2048, 4), (11_053, 10)] {
            assert_eq!(tier(mb), t, "{mb} MB");
        }
    }

    #[test]
    fn should_go_by_the_budget_when_other_programs_hold_the_card() {
        assert_eq!(effective_tier(8018, 7250), 8);
        assert_eq!(effective_tier(8018, 0), 8, "budget not known");
        assert_eq!(effective_tier(8018, 5200), 6, "a third of the card is taken by others");
        assert_eq!(effective_tier(16_048, 13_279), 16);
        assert_eq!(effective_tier(5980, 5155), 6);
    }

    #[test]
    fn should_send_only_protections_in_auto_and_nothing_in_engine() {
        let mut c = VramChoice::default();
        // The engine's own rule decides the guard by the budget: on under 10 GiB, so not on a 24 GB card.
        assert_eq!(plan(&c).env, [("SCUBA_NV_VRAM_GUARD".to_string(), "auto".to_string())]);
        assert!(plan(&c).args.is_empty());
        c.profile = "engine".into();
        assert_eq!(plan(&c), Plan::default());
        c = VramChoice { profile: "custom".into(), guard: false, target_pct: 99, kept_mips_mb: 1, stream_budget_mb: 2500, card_budget_mb: 0, inflate_cache_mb: 512 };
        let p = plan(&c);
        assert_eq!(p.args, ["--stream-budget", "2500"]);
        assert!(p.env.contains(&("SCUBA_VRAM_TARGET_PCT".into(), "95".into())) && p.env.contains(&("SCUBA_KEPT_MIPS_MB".into(), "128".into())));
        assert!(p.env.contains(&("SCUBA_NV_VRAM_GUARD".into(), "0".into())));
    }

    fn pc(name: &str, vram_mb: u64, arch: Arch) -> Pc {
        let card = Card { name: format!("NVIDIA GeForce {name}"), arch, vram_mb, budget_mb: vram_mb * 9 / 10, feature_level_12: true, mesh_shaders: true, ray_tracing: if arch.rtx() { 11 } else { 0 }, ..Card::default() };
        Pc { features: features(Some(&card), Some(true)), card: Some(card), width: 1920, height: 1080, threads: 12, ..Pc::default() }
    }

    #[test]
    fn should_suggest_what_the_game_menu_recommends_and_only_values_it_has() {
        for (name, mb, arch) in [("GTX 1650", 3962, Arch::TuringGtx), ("RTX 3060 Laptop GPU", 5980, Arch::Ampere), ("RTX 3070", 8018, Arch::Ampere), ("RTX 3060", 12_072, Arch::Ampere), ("RTX 5070 Ti", 16_048, Arch::Blackwell), ("RTX 4090", 24_142, Arch::Ada)] {
            let s = suggestion(&pc(name, mb, arch), None);
            assert!(s.options.iter().all(|(k, v)| crate::options::known(k, v)) && s.options.len() >= 4, "{name}: {s:?}");
            assert_eq!(s.options.iter().any(|o| o.0 == "ray_tracing"), arch.rtx(), "{name}");
        }
        let of = |s: &Suggestion, key: &str| s.options.iter().find(|o| o.0 == key).map(|o| o.1);
        let mine = suggestion(&pc("RTX 3070", 8018, Arch::Ampere), None);
        assert_eq!((mine.tier, mine.picture, of(&mine, "upscaler_mode"), of(&mine, "texture_detail"), of(&mine, "ray_tracing")), (8, "series-s", Some("balanced"), Some("1 level down"), Some("off")));
        let slow = suggestion(&pc("RTX 3060", 12_072, Arch::Ampere), None);
        assert_eq!((slow.picture, of(&slow, "texture_detail")), ("series-s", Some("full")), "memory for its textures, not the speed for more pixels");
        let uhd = suggestion(&pc("RTX 3070", 8018, Arch::Ampere), Some("3840x2160"));
        assert_eq!(of(&uhd, "upscaler_mode"), Some("performance"), "by the size chosen here");
        assert_eq!(of(&suggestion(&pc("GTX 1650", 3962, Arch::TuringGtx), None), "upscaler"), Some("fsr"));
        assert_eq!(of(&mine, "reflex"), Some("on"));
    }

    /// The same advice in the words of `scuba.toml`: every option and value is one it has.
    #[test]
    fn should_suggest_only_what_the_settings_file_takes() {
        for (name, mb, arch) in [("GTX 1650", 3962, Arch::TuringGtx), ("RTX 3070", 8018, Arch::Ampere), ("RTX 5070 Ti", 16_048, Arch::Blackwell)] {
            let s = suggestion(&pc(name, mb, arch), None);
            for (id, value) in &s.settings {
                let def = crate::settings::find(id).unwrap_or_else(|| panic!("{id}"));
                assert_eq!(def.value(value).and_then(|v| def.word(&v)).as_deref(), Some(*value), "{id}");
            }
            assert_eq!(s.settings.iter().any(|(id, _)| id == "scuba.ray_tracing"), arch.rtx(), "{name}");
            assert!(s.settings.len() >= s.options.len());
        }
    }

    #[test]
    fn the_three_starts_are_for_the_card_and_take_each_others_place() {
        let cards = [("GTX 1650", 3962, Arch::TuringGtx), ("RTX 2060", 6144, Arch::Turing), ("RTX 3070", 8018, Arch::Ampere), ("RTX 4060 Laptop GPU", 8018, Arch::Ada), ("RTX 4070", 12_282, Arch::Ada), ("RTX 5070 Ti", 16_048, Arch::Blackwell), ("RTX 5090", 32_607, Arch::Blackwell)];
        for (name, mb, arch) in cards {
            for size in ["1920x1080", "2560x1440", "3840x2160"] {
                let starts = suggestion(&pc(name, mb, arch), Some(size)).starts;
                assert_eq!(starts.iter().map(|s| s.key).collect::<Vec<_>>(), ["smooth", "balanced", "best"]);
                let ids = |s: &Start| s.settings.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>();
                assert!(starts.iter().all(|s| ids(s) == ids(&starts[0])), "{name}: the same options in each");
                for (id, value) in starts.iter().flat_map(|s| &s.settings) {
                    let def = crate::settings::find(id).unwrap_or_else(|| panic!("{id}"));
                    assert_eq!(def.value(value).and_then(|v| def.word(&v)).as_deref(), Some(*value), "{name}: {id}");
                }
            }
        }
        let of = |name, mb, arch, size, n: usize, id: &str| suggestion(&pc(name, mb, arch), Some(size)).starts[n].settings.iter().find(|s| s.0 == id).map(|s| s.1);
        let mine = |size, n, id| of("RTX 4070", 12_282, Arch::Ada, size, n, id);
        for n in 0..3 {
            assert_eq!(mine("3840x2160", n, "graphics.upscaler_mode"), Some("perf"), "4K is Performance on this card");
            assert_eq!(mine("2560x1440", n, "graphics.fg_multiplier"), Some("2x"));
            assert_eq!(of("RTX 3070", 8018, Arch::Ampere, "2560x1440", n, "graphics.fg_multiplier"), Some("off"), "NVIDIA's own is not there");
        }
        assert_eq!([0, 1, 2].map(|n| mine("2560x1440", n, "graphics.upscaler_mode").unwrap()), ["perf", "balanced", "quality"]);
        assert_eq!([0, 1, 2].map(|n| mine("2560x1440", n, "graphics.ray_reconstruction").unwrap()), ["off", "off", "on"]);
        assert_eq!(of("RTX 5070 Ti", 16_048, Arch::Blackwell, "3840x2160", 2, "graphics.upscaler_mode"), Some("balanced"));
        assert_eq!(of("GTX 1650", 3962, Arch::TuringGtx, "1920x1080", 2, "graphics.ray_reconstruction"), None);
        assert!(suggestion(&Pc::default(), None).starts.is_empty());
    }

    /// Community case 1: RTX 3060 Laptop 6 GB, 5491 MB used over a budget of 5155 (106%), guard off.
    #[test]
    fn case_1_a_6_gb_laptop_past_its_budget_is_a_memory_case() {
        assert_eq!(state(5491, 5155), "over");
        let a = advice(5491, 5155, 0, true, 0, false);
        assert_eq!(a, ["guard", "textures", "close_programs", "dred"]);
    }

    /// Community case 2: RTX 4080 SUPER 16 GB, 12306 MB of 13279 (92%), Streamline errors. Not the
    /// same cause taken for granted: the budget was not passed, so the driver path comes first.
    #[test]
    fn case_2_a_16_gb_card_under_its_budget_is_not_called_out_of_memory() {
        assert_eq!(state(12_306, 13_279), "tight");
        let a = advice(12_306, 13_279, 0, true, 3, false);
        assert_eq!(a, ["guard", "streamline", "dred", "async_compute", "driver"]);
        assert!(!a.contains(&"textures"));
    }
}
