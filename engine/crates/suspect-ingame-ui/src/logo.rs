//! The SUSPECT mark, the S of `launcher/branding/SUSPECT.svg`, drawn with the painter's rectangles: the painter has no
//! picture and no free shape. Each pixel row of the output is worked out from the mark's outline, so its edges are as
//! fine as the screen's pixels at any size. Nothing is allocated.

use suspect_ui::primitives::Rect;
use suspect_ui::theme::Rgba;
use suspect_ui::views::Painter;

pub const INK: Rgba = Rgba::hex(0xB9F529);
/// The drawing's own size, a tenth of the SVG's; [`paint`] scales it.
pub const WIDE: f32 = 108.0;
pub const HIGH: f32 = 61.6;

/// The upper half of the S (`mantenimiento/logo_suspect.py --outline`).
const UPPER: [(f32, f32); 53] = [
    (108.00, 0.00), (37.80, 0.00), (35.71, 0.08), (33.62, 0.32), (31.53, 0.72), (29.47, 1.26), (27.44, 1.93),
    (25.45, 2.74), (23.52, 3.68), (21.66, 4.73), (19.88, 5.89), (18.19, 7.15), (16.60, 8.51), (15.13, 9.96),
    (13.79, 11.49), (12.59, 13.09), (11.55, 14.77), (10.66, 16.50), (9.95, 18.29), (9.43, 20.12), (9.11, 21.99),
    (9.00, 23.90), (9.13, 26.00), (9.51, 27.98), (10.12, 29.82), (10.97, 31.53), (12.02, 33.09), (13.28, 34.48),
    (14.72, 35.68), (16.33, 36.70), (18.11, 37.51), (20.04, 38.11), (22.11, 38.48), (24.30, 38.60), (42.00, 38.60),
    (59.60, 23.00), (35.10, 23.00), (34.02, 22.93), (33.11, 22.74), (32.38, 22.43), (31.82, 22.02), (31.45, 21.50),
    (31.27, 20.89), (31.30, 20.20), (31.58, 19.37), (32.11, 18.55), (32.85, 17.78), (33.76, 17.07), (34.81, 16.48),
    (35.95, 16.01), (37.16, 15.71), (38.40, 15.60), (94.60, 15.60),
];

/// The lower half: the same turned half round.
const LOWER: [(f32, f32); UPPER.len()] = {
    let mut turned = UPPER;
    let mut i = 0;
    while i < turned.len() {
        turned[i] = (WIDE - UPPER[i].0, HIGH - UPPER[i].1);
        i += 1;
    }
    turned
};

/// The two halves, in the drawing's units.
pub const OUTLINES: [&[(f32, f32)]; 2] = [&UPPER, &LOWER];

/// The most pixels a row may have.
const MOST: usize = 640;
/// The lines each pixel row is measured on, and the steps its edges fade in.
const LINES: usize = 4;
const STEPS: f32 = 16.0;

/// Adds the part of each pixel that `from..to` covers, times `share`.
fn cover(row: &mut [f32; MOST], from: f32, to: f32, share: f32) {
    let (from, to) = (from.clamp(0.0, MOST as f32), to.clamp(0.0, MOST as f32));
    let mut x = from;
    while x < to {
        let pixel = x as usize;
        let end = to.min((pixel + 1) as f32);
        if let Some(c) = row.get_mut(pixel) {
            *c += (end - x) * share;
        }
        x = end;
    }
}

/// The spans of the line `y` inside an outline, in the drawing's units.
fn spans(outline: &[(f32, f32)], y: f32, mut span: impl FnMut(f32, f32)) {
    let mut at = [0.0f32; 8];
    let mut n = 0;
    for (i, &(x0, y0)) in outline.iter().enumerate() {
        let (x1, y1) = outline[(i + 1) % outline.len()];
        if (y0 <= y) != (y1 <= y) && n < at.len() {
            at[n] = x0 + (y - y0) / (y1 - y0) * (x1 - x0);
            n += 1;
        }
    }
    at[..n].sort_unstable_by(f32::total_cmp);
    for pair in at[..n].chunks_exact(2) {
        span(pair[0], pair[1]);
    }
}

/// The logo `high` tall, its left top corner at `x`, `y`.
pub fn paint(p: &mut Painter, x: f32, y: f32, high: f32, color: Rgba) {
    let s = p.s;
    let (left, top) = ((x * s).round(), (y * s).round());
    let scale = (high * s / HIGH).min(MOST as f32 / WIDE);
    if scale <= 0.0 {
        return;
    }
    let step = STEPS as u8;
    for line in 0..(HIGH * scale).ceil() as usize {
        let mut row = [0.0f32; MOST];
        for k in 0..LINES {
            let y = (line as f32 + (k as f32 + 0.5) / LINES as f32) / scale;
            for outline in OUTLINES {
                spans(outline, y, |a, b| cover(&mut row, a * scale, b * scale, 1.0 / LINES as f32));
            }
        }
        let level = |x: usize| row.get(x).map_or(0, |c| (c * STEPS).round().min(STEPS) as u8);
        let mut start = 0;
        while start < MOST {
            let l = level(start);
            let mut end = start + 1;
            while end < MOST && level(end) == l {
                end += 1;
            }
            if l > 0 {
                let alpha = (u16::from(color.a) * u16::from(l) / u16::from(step)) as u8;
                let r = Rect::new((left + start as f32) / s, (top + line as f32) / s, (end - start) as f32 / s, 1.0 / s);
                p.rect(r, color.with_alpha(alpha), 0.0);
            }
            start = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(outline: &[(f32, f32)]) -> f32 {
        let twice: f32 = (0..outline.len())
            .map(|i| {
                let ((x0, y0), (x1, y1)) = (outline[i], outline[(i + 1) % outline.len()]);
                x0 * y1 - x1 * y0
            })
            .sum();
        twice.abs() * 0.5
    }

    #[test]
    fn the_rows_cover_the_area_of_the_outline() {
        for outline in OUTLINES {
            let (scale, mut sum) = (2.0, 0.0);
            for line in 0..(HIGH * scale).ceil() as usize {
                let mut row = [0.0f32; MOST];
                for k in 0..LINES {
                    let y = (line as f32 + (k as f32 + 0.5) / LINES as f32) / scale;
                    spans(outline, y, |a, b| cover(&mut row, a * scale, b * scale, 1.0 / LINES as f32));
                }
                assert!(row.iter().all(|&c| c <= 1.001));
                sum += row.iter().sum::<f32>() / (scale * scale);
            }
            assert!((sum - area(outline)).abs() < area(outline) * 0.01, "{sum} for {}", area(outline));
        }
    }

    #[test]
    fn the_outlines_stay_inside_the_drawing() {
        for &(x, y) in OUTLINES.into_iter().flatten() {
            assert!((0.0..=WIDE).contains(&x) && (0.0..=HIGH).contains(&y), "{x}, {y}");
        }
    }
}
