//! VIctory Suspect's visible identity. The notices of the projects it comes from stay unchanged.

/// The product name shown to the player (overlay headers, message boxes).
pub const PRODUCT_NAME: &str = "SCUBA PRIVATE";
/// What it is made from, as the menu says it under its name.
pub const BUILT_ON: &str = "on Victory Suspect 2.0.1";
pub const EDITION: &str = "NVIDIA Edition";
/// The release's, engine and launcher alike: the crates keep the number of the engine they come from.
pub const VERSION: &str = "2.0.0";
/// The version as it is shown.
pub const LABEL: &str = "v2.0.0";

/// The caption of the title's window: the edition is named on the cards it is made for.
fn window_title(nvidia: bool) -> String {
    if nvidia { format!("VIctory Suspect - {EDITION} {LABEL}") } else { format!("VIctory Suspect {LABEL}") }
}

/// [`window_title`] on this PC, ended with a NUL.
pub fn window_title_wide() -> &'static [u16] {
    static WORDS: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    WORDS.get_or_init(|| wide(&window_title(crate::hardware::nvidia())))
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// The caption with the title's own rate, before any generated frames. A Windows title has
/// exactly one final NUL.
pub(crate) fn real_fps_caption(fps: f64) -> Vec<u16> {
    caption(&window_title(crate::hardware::nvidia()), fps)
}

fn caption(title: &str, fps: f64) -> Vec<u16> {
    if fps.is_finite() && fps > 0.0 {
        wide(&format!("{title} | {fps:.1} Real FPS"))
    } else {
        wide(&format!("{title} | -- Real FPS"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_title_has_the_version_and_the_edition_only_on_its_cards() {
        assert_eq!(LABEL, format!("v{VERSION}"));
        assert_eq!(window_title(true), "VIctory Suspect - NVIDIA Edition v2.0.0");
        assert_eq!(window_title(false), "VIctory Suspect v2.0.0");
    }

    #[test]
    fn one_terminator_and_decimal_dot() {
        let v = caption(&window_title(true), 26.236);
        assert_eq!(v.last(), Some(&0));
        assert_eq!(v.iter().filter(|&&c| c == 0).count(), 1);
        assert_eq!(String::from_utf16(&v[..v.len() - 1]).unwrap(), "VIctory Suspect - NVIDIA Edition v2.0.0 | 26.2 Real FPS");
    }

    #[test]
    fn no_bogus_frame_rate_during_startup() {
        for fps in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(caption("x", fps), caption("x", 0.0));
            assert!(String::from_utf16_lossy(&caption("x", fps)).contains("-- Real FPS"));
        }
    }
}
