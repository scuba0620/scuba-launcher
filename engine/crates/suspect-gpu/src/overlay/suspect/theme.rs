//! Scuba Private's look, the launcher's: every colour the engine's own panels
//! are drawn with, in one place. Grounds of deep water near black, white and
//! grey text, foam for what is chosen and what is live, amber for what waits,
//! red only for what is wrong and in the dive flag.
//!
//! The accents keep the names they have in Victory Suspect (`GREEN`, `BRIGHT`,
//! `DEEP`), where they were green, so that its later changes still merge.
//!
//! Colours are display (sRGB) values.

/// An sRGB colour.
pub type Rgb = [u8; 3];

// --- Grounds ----------------------------------------------------------------

/// A panel's ground.
pub const GROUND: Rgb = [0x0B, 0x11, 0x15];
/// The header, the side bar and the footer: darker than the ground.
pub const EDGE: Rgb = [0x07, 0x0B, 0x0E];
/// What is selected, and the strip that describes it.
pub const LIFT: Rgb = [0x17, 0x22, 0x2A];
/// Hairlines between rows and sections.
pub const LINE: Rgb = [0x2B, 0x37, 0x3F];
/// The empty part of a bar, and a keycap's ground.
pub const TRACK: Rgb = [0x1F, 0x2B, 0x33];
/// The outline of what can be switched or pressed.
pub const RIM: Rgb = [0x6A, 0x7A, 0x83];

/// A question over a panel: as dark as the ground, and opaque.
pub const SOLID: Rgb = [0x0F, 0x17, 0x1C];
/// Text on the accent.
pub const INK: Rgb = [0x06, 0x13, 0x0F];

/// Whether `c` is a ground: what a translucent panel lets the game through.
/// Text, marks and figures stay opaque over it.
pub fn is_ground(c: Rgb) -> bool {
    [GROUND, EDGE, LIFT, TRACK].contains(&c)
}

// --- The accent -------------------------------------------------------------

/// The accent, foam (#BFE3DA): bars, marks, the active item.
pub const GREEN: Rgb = [0xBF, 0xE3, 0xDA];
/// A lighter one: the value being changed, what is prepared.
pub const BRIGHT: Rgb = [0xE4, 0xF6, 0xF1];
/// A darker one, beside the accent where two are to be told apart.
pub const DEEP: Rgb = [0x6F, 0xB1, 0xA6];

/// The dive flag's red: the mark alone.
pub const FLAG: Rgb = [0xE4, 0x40, 0x2F];

// --- Text -------------------------------------------------------------------

pub const WHITE: Rgb = [0xF3, 0xF7, 0xF7];
pub const TEXT: Rgb = [0xCB, 0xD5, 0xD9];
pub const DIM: Rgb = [0x93, 0xA2, 0xA9];

// --- Status -----------------------------------------------------------------

/// Waits for a restart, or is near its limit.
pub const AMBER: Rgb = [0xF0, 0xB2, 0x4B];
/// Wrong, or over its limit.
pub const RED: Rgb = [0xFF, 0x7A, 0x6B];

// --- The memory bar's pools (F9) --------------------------------------------

pub const POOL_STREAMED: Rgb = GREEN;
pub const POOL_TEXTURES: Rgb = DEEP;
pub const POOL_COPIES: Rgb = [0x3C, 0x6E, 0x8F];
pub const POOL_FED_HEAP: Rgb = [0xC7, 0xCD, 0xD1];
pub const POOL_GEOMETRY: Rgb = [0x83, 0x90, 0x9A];
pub const POOL_RAY_TRACING: Rgb = AMBER;
pub const POOL_BIND: Rgb = [0x4E, 0x86, 0xC6];
pub const POOL_FRAME_GEN: Rgb = [0x8F, 0xB8, 0xF0];
pub const POOL_SHARPEN: Rgb = [0xE9, 0xDD, 0xB4];
pub const POOL_UPLOAD: Rgb = [0x7A, 0x78, 0xB8];
pub const POOL_READ_BACK: Rgb = [0xB0, 0x85, 0x4C];
pub const POOL_DIAGNOSTICS: Rgb = [0x9C, 0x97, 0x8D];
pub const POOL_ALIAS: Rgb = [0xA9, 0xC3, 0xD6];
pub const POOL_FREE: Rgb = [0x3B, 0x48, 0x50];
pub const POOL_OTHER: Rgb = [0x56, 0x65, 0x6E];
pub const POOL_SMALLER: Rgb = DIM;

#[cfg(test)]
mod tests {
    use super::*;

    /// The relative luminance of `c` (WCAG 2.x).
    fn luminance(c: Rgb) -> f32 {
        let lin = |v: u8| {
            let c = f32::from(v) / 255.0;
            if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
    }

    /// The WCAG contrast ratio of `a` on `b`.
    fn contrast(a: Rgb, b: Rgb) -> f32 {
        let (la, lb) = (luminance(a), luminance(b));
        let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn the_accents_are_the_marks() {
        let (r, g, b) = (suspect_ingame_ui::logo::INK.r, suspect_ingame_ui::logo::INK.g, suspect_ingame_ui::logo::INK.b);
        assert_eq!(GREEN, [r, g, b], "the logo's");
        assert!(luminance(DEEP) < luminance(GREEN) && luminance(GREEN) < luminance(BRIGHT));
    }

    /// Every text colour stays readable (WCAG 2.2 AA, 4.5:1) on every ground
    /// it is drawn on.
    #[test]
    fn should_keep_aa_contrast_when_text_sits_on_any_ground() {
        for ground in [GROUND, EDGE, LIFT, TRACK] {
            for (name, text) in [
                ("white", WHITE),
                ("text", TEXT),
                ("dim", DIM),
                ("green", GREEN),
                ("bright", BRIGHT),
                ("deep", DEEP),
                ("amber", AMBER),
                ("red", RED),
            ] {
                let ratio = contrast(text, ground);
                assert!(ratio >= 4.5, "{name} on {ground:?}: {ratio:.2}");
            }
        }
    }

    /// The words on an accented field, the chosen value and the main button.
    #[test]
    fn ink_reads_on_the_accent() {
        assert!(contrast(INK, GREEN) >= 7.0, "{:.2}", contrast(INK, GREEN));
    }

    /// A control is told from its ground without its colour (WCAG 2.2, 1.4.11: 3:1).
    #[test]
    fn the_outline_of_a_control_stands_out_of_the_ground() {
        assert!(contrast(RIM, GROUND) >= 3.0, "{:.2}", contrast(RIM, GROUND));
    }

    #[test]
    fn should_keep_hairlines_quiet_but_visible_when_on_the_ground() {
        let ratio = contrast(LINE, GROUND);
        assert!((1.4..3.0).contains(&ratio), "{ratio:.2}");
    }
}
