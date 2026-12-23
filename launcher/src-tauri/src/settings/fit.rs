// SPDX-License-Identifier: GPL-3.0-or-later
//! What an option can do on this PC and beside the other options: the window says it at the option, which stays
//! there to be chosen. What the upscaling and frame generation choices give is the engine's own answer
//! (`settings::effective`), not repeated here.

use super::find;
use crate::gpu::{Arch, Pc};
use serde::Serialize;
use suspect_settings_core::toml::UnifiedDoc;

/// NVIDIA's options that need an RTX card. A name that ends in `*` stands for every option that begins so.
const RTX: &[&str] = &[
    "graphics.dlss_preset",
    "graphics.ray_reconstruction",
    "graphics.rr_*",
    "graphics.dlss_nr*",
    "graphics.fg_camera",
    "suspect.neural_rendering_*",
];
const RAY_TRACING: &[&str] = &["graphics.rt_*", "suspect.ray_tracing", "suspect.host_ray_tracing", "raw_block.rt_*", "raw_block.bvh_quality"];

type While = (&'static str, &'static [&'static str]);

const NO_HDR: &[While] = &[("display.hdr", &["off"]), ("suspect.hdr_with_windows", &["off"])];
const NOT_VANILLA: &[While] = &[("display.hdr_tonemap", &["off", "renodrt", "renodx", "psychov", "aces", "dice", "reinhard"])];
const NO_WARP: &[While] = &[("graphics.latency_mode", &["off", "reflex", "reflex_boost"])];

/// Options that do nothing while others have one of these words (all of those named together).
const IDLE: &[(&str, &[While])] = &[
    ("graphics.upscaler_mode", &[("graphics.upscaler", &["off"])]),
    ("graphics.dlss_preset", &[("graphics.upscaler", &["off", "fsr", "dittosr", "xess"])]),
    ("graphics.ray_reconstruction", &[("graphics.upscaler", &["off", "fsr", "dittosr", "xess"])]),
    ("graphics.rr_mode", &[("graphics.ray_reconstruction", &["off"])]),
    ("graphics.sharpen_mode", &[("graphics.sharpening", &["0"])]),
    ("graphics.fg_backend", &[("graphics.fg_multiplier", &["off"])]),
    ("graphics.fg_camera", &[("graphics.fg_multiplier", &["off"])]),
    ("graphics.fg_multiplier", &[("graphics.fg_backend", &["off"])]),
    ("graphics.frame_warp_with_fg", NO_WARP),
    ("suspect.frame_warp_reach", NO_WARP),
    ("graphics.motion_blur_*", &[("graphics.motion_blur", &["off"])]),
    ("graphics.dlss_nr_*", &[("graphics.dlss_nr", &["off"])]),
    ("suspect.neural_rendering_*", &[("graphics.dlss_nr", &["off"])]),
    ("graphics.aniso_16", &[("suspect.anisotropy", &["2x", "4x", "8x", "16x"])]),
    ("graphics.rt_*", &[("suspect.host_ray_tracing", &["off"])]),
    ("raw_block.rt_*", &[("suspect.host_ray_tracing", &["off"])]),
    ("raw_block.bvh_quality", &[("suspect.host_ray_tracing", &["off"])]),
    ("suspect.ray_tracing", &[("suspect.host_ray_tracing", &["off"])]),
    ("display.hdr_tonemap", NO_HDR),
    ("display.hdr_peak_nits", NO_HDR),
    ("display.hdr_paper_white", NO_HDR),
    ("display.hdr_brightness", NO_HDR),
    ("suspect.game_hdr_*", NO_HDR),
    ("suspect.game_hdr_*", NOT_VANILLA),
    ("controls.keyboard_driving", &[("controls.kbm_enabled", &["off"])]),
    ("controls.preset", &[("controls.kbm_enabled", &["off"])]),
    ("controls.ds_haptics_gain", &[("controls.ds_haptics", &["off"])]),
    ("controls.ds_trigger_*", &[("controls.ds_triggers", &["off"])]),
    ("suspect.ds_strength_*", &[("controls.ds_triggers", &["off"])]),
    ("controls.ds_speaker_gain", &[("controls.ds_speaker", &["off"])]),
    ("controls.ds_police_radio", &[("controls.ds_speaker", &["off"])]),
    ("suspect.ds_lightbar_color", &[("controls.ds_lightbar", &["off"])]),
    ("suspect.native_*_key", &[("suspect.native_actions", &["off"])]),
    ("suspect.native_wheel", &[("suspect.native_actions", &["off"])]),
    ("achievements.toasts", &[("achievements.enabled", &["off"])]),
    ("achievements.progress_toasts", &[("achievements.enabled", &["off"])]),
    ("achievements.sound", &[("achievements.enabled", &["off"])]),
    ("achievements.position", &[("achievements.toasts", &["off"])]),
    ("achievements.volume", &[("achievements.sound", &["off"])]),
];

fn is(pattern: &str, id: &str) -> bool {
    match pattern.split_once('*') {
        Some((head, tail)) => id.len() >= head.len() + tail.len() && id.starts_with(head) && id.ends_with(tail),
        None => pattern == id,
    }
}

/// Why the option does nothing on this card: "rtx" (it needs an RTX card), "ray_tracing" (one with ray tracing),
/// "native" (this card does it by itself) or "" (it works, or the card is not known).
pub fn on_card(id: &str, pc: &Pc) -> &'static str {
    let Some(card) = &pc.card else { return "" };
    let any = |all: &[&str]| all.iter().any(|p| is(p, id));
    if any(RTX) && !pc.features.dlss {
        "rtx"
    } else if any(RAY_TRACING) && !pc.features.ray_tracing {
        "ray_tracing"
    } else if id == "graphics.mfg_unlocker" && card.arch == Arch::Blackwell {
        "native"
    } else if id == "graphics.mfg_unlocker" && !pc.features.dlss {
        "rtx"
    } else {
        ""
    }
}

/// The option, with its word now, that keeps this one from doing anything.
pub fn idle(id: &str, doc: &UnifiedDoc) -> Option<(String, String)> {
    let word = |other: &str| find(other).map(|d| d.read(doc)).unwrap_or_default();
    let stopped = |all: &[While]| all.iter().all(|(other, words)| words.contains(&word(other).as_str()));
    let (_, all) = IDLE.iter().find(|(p, all)| is(p, id) && stopped(all))?;
    let (other, _) = all.first()?;
    Some((other.to_string(), word(other)))
}

/// A screen of this PC, by the name `display.monitor` takes.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Monitor {
    pub device: String,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

pub fn monitors() -> Vec<Monitor> {
    use windows::core::{BOOL, PCWSTR};
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW, DEVMODEW, ENUM_CURRENT_SETTINGS, HDC, HMONITOR, MONITORINFOEXW};
    const PRIMARY: u32 = 1;
    unsafe extern "system" fn each(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the vector of the caller below, alive through the enumeration; both structures say their size.
        unsafe {
            let list = &mut *(list.0 as *mut Vec<Monitor>);
            let mut info = MONITORINFOEXW::default();
            info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(monitor, (&raw mut info).cast()).as_bool() {
                let name = &info.szDevice;
                let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
                let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
                let _ = EnumDisplaySettingsW(PCWSTR(name.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode);
                list.push(Monitor { device: String::from_utf16_lossy(&name[..len]), width: mode.dmPelsWidth, height: mode.dmPelsHeight, primary: info.monitorInfo.dwFlags & PRIMARY != 0 });
            }
        }
        true.into()
    }
    let mut list: Vec<Monitor> = Vec::new();
    // SAFETY: the callback only writes to `list`, which outlives the call.
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&raw mut list as isize));
    }
    list.sort_by(|a, b| b.primary.cmp(&a.primary).then_with(|| a.device.cmp(&b.device)));
    list
}

#[cfg(test)]
mod tests {
    use super::super::{all, parse};
    use super::*;
    use crate::gpu::{features, Card, NVIDIA};

    fn pc(arch: Arch) -> Pc {
        let card = Card { vendor: NVIDIA, arch, feature_level_12: true, mesh_shaders: true, ray_tracing: if arch.rtx() { 11 } else { 0 }, ..Card::default() };
        Pc { features: features(Some(&card), Some(true)), card: Some(card), ..Pc::default() }
    }

    /// Every name in the lists is an option of the engine, and every word one it takes.
    #[test]
    fn the_lists_name_options_and_words_that_exist() {
        let ids: Vec<String> = all().map(|d| d.id()).collect();
        for pattern in RTX.iter().chain(RAY_TRACING).copied().chain(IDLE.iter().map(|(p, _)| *p)) {
            assert!(ids.iter().any(|id| is(pattern, id)), "{pattern}");
        }
        for (pattern, others) in IDLE {
            for (other, words) in *others {
                let def = find(other).unwrap_or_else(|| panic!("{other}"));
                for w in *words {
                    let v = def.value(w).unwrap_or_else(|| panic!("{other}={w}"));
                    assert_eq!(def.word(&v).as_deref(), Some(*w), "{other}={w}");
                }
                assert!(!is(pattern, other), "{other} would stop itself");
            }
        }
    }

    #[test]
    fn an_option_says_what_it_waits_for() {
        let of = |id: &str, text: &str| idle(id, &parse(text));
        let said = |id: &str, word: &str| Some((id.to_string(), word.to_string()));
        assert_eq!(of("graphics.upscaler_mode", ""), None);
        assert_eq!(of("graphics.upscaler_mode", "[graphics]\nupscaler = \"off\"\n"), said("graphics.upscaler", "off"));
        assert_eq!(of("graphics.rr_mode", ""), said("graphics.ray_reconstruction", "off"));
        // HDR by either way is enough; then the game's own sliders need its own tone mapping.
        assert_eq!(of("display.hdr_peak_nits", ""), said("display.hdr", "off"));
        assert_eq!(of("display.hdr_peak_nits", "[suspect]\nhdr_with_windows = \"on\"\n"), None);
        assert_eq!(of("suspect.game_hdr_peak", "[display]\nhdr = true\nhdr_tonemap = \"aces\"\n"), said("display.hdr_tonemap", "aces"));
        assert_eq!(of("suspect.game_hdr_peak", "[display]\nhdr = true\n"), None);
        assert_eq!(of("graphics.dlss_nr", ""), None, "the switch itself is not stopped by being off");
        assert_eq!(of("suspect.native_actions", ""), None);
    }

    #[test]
    fn an_option_says_what_the_card_lacks() {
        for (arch, id, want) in [
            (Arch::TuringGtx, "graphics.dlss_preset", "rtx"),
            (Arch::TuringGtx, "graphics.dlss_nr_tone", "rtx"),
            (Arch::TuringGtx, "graphics.rt_ultra", "ray_tracing"),
            (Arch::TuringGtx, "graphics.sharpening", ""),
            (Arch::Ampere, "graphics.dlss_preset", ""),
            (Arch::Ampere, "graphics.mfg_unlocker", ""),
            (Arch::Blackwell, "graphics.mfg_unlocker", "native"),
        ] {
            assert_eq!(on_card(id, &pc(arch)), want, "{arch:?} {id}");
        }
        assert_eq!(on_card("graphics.dlss_preset", &Pc::default()), "", "a card that is not known");
    }
}
