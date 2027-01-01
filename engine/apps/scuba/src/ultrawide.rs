//! Outputs that are not 16:9: the sizes the engine's own native output takes ([`crate::hooks::ultrawide_output`]), and
//! the `[scuba]` option `ultrawide` over them.
//!
//! The option chooses which size that output gets and changes nothing in how it is made. (An earlier version had its
//! own patches of the title's picture; two sets of them would change the same code twice.)

use scuba_hle::settings;

/// Fixed menu choices. Match monitor also takes the size of a screen of any other shape ([`wide`], [`tall`]).
const NATIVE: [(u32, u32); 10] = [
    (5120, 2160),
    (3840, 2400),
    (5120, 1440),
    (3840, 1600),
    (3440, 1440),
    (2560, 1600),
    (2560, 1080),
    (1920, 1200),
    (1680, 1050),
    (1280, 800),
];

/// The title's own sizes, all 16:9, the largest first.
const TITLE: [(u32, u32); 5] = [(3840, 2160), (2560, 1440), (1920, 1080), (1664, 936), (1280, 720)];

pub fn is_native(res: (u32, u32)) -> bool {
    NATIVE.contains(&res) || ((wide(res) || tall(res)) && res.0.max(res.1) <= 16384)
}

fn wide((w, h): (u32, u32)) -> bool {
    w >= 1280 && h >= 720 && u64::from(w) * 900 > u64::from(h) * 1616
}

/// Taller than 16:9 beyond 1366x768's rounding, down to 3:4: laptops, tablets and a foldable phone's inner screen held
/// either way (the Galaxy Z Fold7's 2184x1968 and 1968x2184). A phone held upright is past it.
fn tall((w, h): (u32, u32)) -> bool {
    w >= 1280 && h >= 720 && u64::from(w) * 900 < u64::from(h) * 1584 && u64::from(w) * 4 >= u64::from(h) * 3
}

/// Scale both axes at the D3D12 texture limit. Leave native pixel sizes exact.
fn fit_wide((w, h): (u32, u32), height: u32) -> Option<(u32, u32)> {
    if !wide((w, h)) { return None; }
    let ratio = f64::from(w) / f64::from(h);
    let width = (ratio * f64::from(height)).round();
    let size = if width > 16384.0 {
        (16384, (16384.0 / ratio).round() as u32)
    } else {
        (width as u32, height)
    };
    is_native(size).then_some(size)
}

/// The run's output, `resolved` being what the engine makes of the resolution option, with the player's `ultrawide`
/// choice taken in and told to whoever sizes itself by it. Before the title's image is patched for its output.
pub fn shaped(resolved: Option<(u32, u32)>, series_s: bool) -> Option<(u32, u32)> {
    let res = resolved?;
    let picked = settings::requested_resolution().is_some();
    let Some(to) = shape(settings::own::get("ultrawide"), res, picked, scuba_gpu::monitor::chosen_physical_size()) else {
        return resolved;
    };
    settings::set_shaped_output(to);
    scuba_hle::modules::d3d12x::set_default_present_cap(to.0, to.1);
    scuba_gpu::set_present_size(to.0, to.1);
    println!(
        "resolution     ultrawide {}: {}x{} in place of {}x{}{}",
        settings::own::get("ultrawide"),
        to.0,
        to.1,
        res.0,
        res.1,
        if series_s { " (Series S)" } else { "" }
    );
    Some(to)
}

/// The size `ultrawide` puts in place of `res`; `None`: it stays. `auto` is the engine's own way. `on` gives a 16:9
/// size the monitor's shape: as high on a wider monitor, as wide on a taller one. `off`
/// keeps the title's 16:9 inside a monitor of another shape; a size the player picked stays as picked.
fn shape(choice: &str, res: (u32, u32), picked: bool, monitor: Option<(u32, u32)>) -> Option<(u32, u32)> {
    if !picked && choice != "off" && wide(res) && res.0 > 16384 {
        return fit_wide(res, res.1).or(Some((3840, 2160)));
    }
    match choice {
        "off" if !picked && !TITLE.contains(&res) => TITLE.into_iter().find(|&(w, h)| w <= res.0 && h <= res.1),
        // Preserve the console preset's automatic pixel budget, even on spanning displays.
        "auto" if !picked && wide(monitor?) => {
            let (w, h) = monitor?;
            let height = if res == (w, h) { h } else {
                let pixels = f64::from(res.0) * f64::from(res.1);
                (pixels * f64::from(h) / f64::from(w)).sqrt().floor() as u32
            };
            let to = fit_wide((w, h), height.min(h))?;
            (to != res).then_some(to)
        }
        "on" if TITLE.contains(&res) && wide(monitor?) => fit_wide(monitor?, res.1),
        // 16:10 has its own sizes in the list below.
        "on" if TITLE.contains(&res) && monitor.is_some_and(|m| tall(m) && u64::from(m.0) * 100 < u64::from(m.1) * 152) => {
            let (w, h) = monitor?;
            let to = (res.0, (f64::from(h) * f64::from(res.0) / f64::from(w)).round() as u32 & !1);
            is_native(to).then_some(to)
        }
        "on" if TITLE.contains(&res) => {
            let ratio = |(w, h): (u32, u32)| f64::from(w) / f64::from(h.max(1));
            let monitor = monitor.map(ratio)?;
            let wide = ratio(res);
            NATIVE
                .into_iter()
                .filter(|&(w, h)| if monitor > wide { h == res.1 } else { w == res.0 })
                .filter(|&size| (ratio(size) / monitor - 1.0).abs() < 0.05)
                .min_by(|&a, &b| (ratio(a) - monitor).abs().total_cmp(&(ratio(b) - monitor).abs()))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_leaves_native_modes_and_explicit_sizes_alone() {
        for res in NATIVE.into_iter().chain(TITLE) {
            for picked in [false, true] {
                assert_eq!(shape("auto", res, picked, Some(res)), None);
            }
        }
    }

    #[test]
    fn on_gives_a_16_9_size_the_monitors_shape() {
        for (monitor, res, to) in [
            ((3440, 1440), (2560, 1440), Some((3440, 1440))),
            ((3440, 1440), (1920, 1080), Some((2580, 1080))),
            ((5120, 1440), (2560, 1440), Some((5120, 1440))),
            ((5120, 2160), (3840, 2160), Some((5120, 2160))),
            ((3840, 1600), (2560, 1440), Some((3456, 1440))),
            ((2560, 1600), (2560, 1440), Some((2560, 1600))),
            ((3840, 2400), (3840, 2160), Some((3840, 2400))),
            ((1920, 1200), (1920, 1080), Some((1920, 1200))),
            ((1280, 800), (1280, 720), Some((1280, 800))),
            ((2560, 1440), (2560, 1440), None),
            ((3840, 2160), (2560, 1440), None),
            ((5120, 1440), (1920, 1080), Some((3840, 1080))),
            ((11520, 2160), (1920, 1080), Some((5760, 1080))),
            ((15360, 2160), (2560, 1440), Some((10240, 1440))),
        ] {
            assert_eq!(shape("on", res, true, Some(monitor)), to, "{res:?} on {monitor:?}");
        }
        assert_eq!(shape("on", (3440, 1440), true, Some((5120, 1440))), None, "a wide size stays as picked");
        assert_eq!(shape("on", (2560, 1440), true, None), None, "no monitor known");
    }

    #[test]
    fn spans_and_custom_modes_use_the_native_route() {
        for res in [(3440, 1440), (3840, 1080), (4096, 2160), (5120, 1600), (7680, 2160),
                    (5760, 1080), (11520, 2160), (15360, 2160), (16384, 2160)] {
            assert!(is_native(res));
            assert_eq!(shape("auto", res, false, Some(res)), None);
            assert_eq!(shape("auto", (1920, 1080), true, Some(res)), None);
        }
        let huge = (23040, 4320);
        assert_eq!(shape("auto", huge, false, Some(huge)), Some((16384, 3072)));
        for res in [huge, (0, 0), (4096, 0), (1366, 768), (3840, 2160)] {
            assert!(!is_native(res));
        }
        let s = shape("auto", (2560, 1440), false, Some((5120, 1440))).unwrap();
        assert!(s.0 * s.1 <= 2560 * 1440 && s.0.abs_diff(s.1 * 32 / 9) <= 1);
    }

    #[test]
    fn near_square_screens_use_the_native_route() {
        for res in [(2184, 1968), (1968, 2184), (2880, 1800), (2256, 1504), (2048, 1536), (1536, 2048), (1280, 1024)] {
            assert!(is_native(res), "{res:?}");
            assert_eq!(shape("auto", res, false, Some(res)), None, "{res:?}");
            assert_eq!(shape("auto", (1920, 1080), true, Some(res)), None, "a picked size stays");
        }
        for res in [(1080, 2520), (1440, 2560), (1024, 768), (1360, 768), (1366, 768), (12288, 16385)] {
            assert!(!is_native(res), "{res:?}");
        }
        assert_eq!(shape("on", (2560, 1440), true, Some((2184, 1968))), Some((2560, 2306)));
        assert_eq!(shape("on", (1920, 1080), true, Some((2184, 1968))), Some((1920, 1730)));
        assert_eq!(shape("off", (2184, 1968), false, Some((2184, 1968))), Some((1920, 1080)));
        // Series S, whose monitor size is clamped to 16:9, stays there: its HUD has no taller stage.
        assert_eq!(shape("auto", (1920, 1080), false, Some((2184, 1968))), None);
        // The cover screen, held sideways, is an ultrawide.
        assert!(is_native((2520, 1080)));
    }

    #[test]
    fn off_keeps_a_16_9_picture_on_a_wide_screen_unless_the_size_was_picked() {
        assert_eq!(shape("off", (3440, 1440), false, Some((3440, 1440))), Some((2560, 1440)));
        assert_eq!(shape("off", (5120, 2160), false, None), Some((3840, 2160)));
        assert_eq!(shape("off", (1920, 1200), false, None), Some((1920, 1080)));
        assert_eq!(shape("off", (3440, 1440), true, Some((3440, 1440))), None);
        assert_eq!(shape("off", (2560, 1440), false, Some((2560, 1440))), None);
    }

    #[test]
    fn every_size_the_resolution_option_offers_can_be_made() {
        use scuba_settings_core::registry::{Kind, SettingId, setting};
        let Kind::Enum(sizes) = setting(SettingId::Resolution).kind else { panic!("sizes") };
        for size in sizes.iter().filter(|size| size.text != "match_monitor") {
            let (w, h) = scuba_game::settings::size_of(size.value);
            assert_eq!(size.text, format!("{w}x{h}"));
            assert!(TITLE.contains(&(w, h)) || is_native((w, h)), "{}", size.text);
        }
        assert_eq!(sizes.len(), 1 + TITLE.len() + NATIVE.len());
    }
}