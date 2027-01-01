//! Free-positioned panels in proportional system type: the F10 settings menu
//! and the F9 performance monitor. A [`Scene`] is laid out in logical units
//! (pixels at 1080p / 100%) and rasterized on the processor at the scale the
//! output asks for; the result is blended over the frame.

use super::font;

pub use super::theme::Rgb;

/// A rectangle in logical units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn area(x: f32, y: f32, w: f32, h: f32) -> Area {
    Area { x, y, w, h }
}

/// How far a slanted side moves to the left for each unit down. Scuba's panels stand straight; the first design
/// has 0.36 here.
pub const LEAN: f32 = 0.0;

/// The closed line around `a` with corners of `radius`.
pub fn rounded(a: Area, radius: f32) -> Vec<[f32; 2]> {
    const STEPS: usize = 12;
    let r = radius.min(a.w / 2.0).min(a.h / 2.0);
    let corners = [(a.x + a.w - r, a.y + r, 3.0), (a.x + a.w - r, a.y + a.h - r, 0.0), (a.x + r, a.y + a.h - r, 1.0), (a.x + r, a.y + r, 2.0)];
    corners
        .into_iter()
        .flat_map(|(x, y, quarter)| {
            (0..=STEPS).map(move |i| {
                let (sin, cos) = ((quarter + i as f32 / STEPS as f32) * std::f32::consts::FRAC_PI_2).sin_cos();
                [x + r * cos, y + r * sin]
            })
        })
        .collect()
}

/// Two closed lines as one: from the end of the first to the second and back the same way, which holds nothing.
pub fn both(mut first: Vec<[f32; 2]>, second: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let (Some(&a), Some(&b)) = (first.first(), second.first()) else { return first };
    first.push(a);
    first.extend(second);
    first.push(b);
    first
}

/// The puppy (`scripts/engine-mark.py`): `PUPPY_SIDE` squared pixels, red green blue alpha.
static PUPPY: &[u8] = include_bytes!("../../../assets/puppy.rgba");
/// Odin of the launcher's Odin mode, drawn in the puppy's place.
static ODIN: &[u8] = include_bytes!("../../../assets/odin.rgba");
const PUPPY_SIDE: usize = 160;

/// How a shape is filled: from one colour to the other, across it or down it, each covering what is under it by its
/// share (1: all of it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fill {
    pub colours: [Rgb; 2],
    pub cover: [f32; 2],
    pub down: bool,
}

impl Fill {
    pub const fn solid(colour: Rgb) -> Fill {
        Fill::veil(colour, 1.0)
    }

    pub const fn veil(colour: Rgb, cover: f32) -> Fill {
        Fill { colours: [colour; 2], cover: [cover; 2], down: false }
    }

    /// One colour, fading from one share to the other, left to right.
    pub const fn across(colour: Rgb, from: f32, to: f32) -> Fill {
        Fill { colours: [colour; 2], cover: [from, to], down: false }
    }

    /// The same, top to bottom.
    pub const fn falling(colour: Rgb, from: f32, to: f32) -> Fill {
        Fill { colours: [colour; 2], cover: [from, to], down: true }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weight {
    Regular,
    Semibold,
    Bold,
    /// Display type (the wordmark, the frame rate).
    Display,
    /// A glyph of Windows' own icon font.
    Icon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// What is on a button of a pad: a letter, or one of the four shapes of a PlayStation's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Letter(char),
    Cross,
    Circle,
    Square,
    Triangle,
}

/// One piece of a [`Item::Flow`], laid left to right by its measured width.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Text { text: String, size: f32, weight: Weight, colour: Rgb, spacing: f32 },
    /// Text cut with "..." past `max`.
    Cut { text: String, size: f32, weight: Weight, colour: Rgb, max: f32 },
    /// Small words on the line that a figure `beside` units high stands on.
    Unit { text: String, size: f32, colour: Rgb, beside: f32 },
    /// The slanted stroke that parts two figures, `height` high.
    Stroke { height: f32, colour: Rgb },
    /// A key or button as a keycap.
    Key { text: String, size: f32 },
    /// A button of a pad, `size` as the words beside it.
    Face { face: Face, size: f32 },
    /// A small square of a colour, ahead of the words it marks.
    Mark(Rgb),
    Gap(f32),
}

/// One of the pieces of an [`Item::Stack`].
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// Words wrapped to the stack's width, at most `lines` lines, the last one cut.
    Words { text: String, size: f32, weight: Weight, colour: Rgb, lines: usize },
    /// Groups of parts side by side, `gap` between them; one that does not fit goes to the next line.
    Runs { runs: Vec<Vec<Part>>, gap: f32 },
    /// Room before the next one.
    Space(f32),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Rect { area: Area, radius: f32, colour: Rgb },
    Border { area: Area, radius: f32, width: f32, colour: Rgb },
    /// The rectangle `area` with its upper side moved to the right and its lower one to the left by [`LEAN`] of its
    /// height between them.
    Slant { area: Area, fill: Fill },
    /// The inside of the closed line through `points`.
    Shape { points: Vec<[f32; 2]>, fill: Fill },
    /// Light of `colour` around a point, `cover` of it in the middle and none `radius` away.
    Glow { x: f32, y: f32, radius: f32, colour: Rgb, cover: f32 },
    /// A line of text whose anchor is `(x, y)`: `y` is the line's middle and
    /// `x` its start, middle or end by `align`. Cut with "..." past `max`
    /// (0: never).
    Text { x: f32, y: f32, text: String, size: f32, weight: Weight, colour: Rgb, align: Align, max: f32 },
    /// Text wrapped to `width`, at most `lines` lines, `pitch` apart; `y` is
    /// the first line's middle.
    Paragraph { x: f32, y: f32, width: f32, pitch: f32, lines: usize, text: String, size: f32, colour: Rgb },
    /// Pieces one under another in `area`, each as many lines (`pitch` apart) as its words turn out to need; what
    /// passes the area's end is left out.
    Stack { area: Area, pitch: f32, blocks: Vec<Block> },
    /// Parts in a row, centred on `y`; `align` says what `x` is.
    Flow { x: f32, y: f32, align: Align, gap: f32, parts: Vec<Part> },
    /// A line through `points`, `width` units wide (the monitor's graphs).
    Line { points: Vec<[f32; 2]>, width: f32, colour: Rgb },
    /// Light on the edge of a pane of glass: strong at its upper left, a little of it again at the lower right, with a
    /// sheen under its upper side.
    Rim { area: Area, radius: f32, strength: f32 },
    /// Scuba, the puppy, in its colours, as large as fits into `area` and in its middle.
    Puppy { area: Area },
    /// The SCUBA mark in `colour`, as large as fits into `area` and in its middle.
    Logo { area: Area, colour: Rgb },
}

/// A panel of items, `width` x `height` logical units.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub width: f32,
    pub height: f32,
    pub items: Vec<Item>,
    /// The panel's own outline: outside it the game is seen. Empty: the whole rectangle.
    pub outline: Vec<[f32; 2]>,
    /// A second part of the panel beside the first.
    pub aside: Vec<[f32; 2]>,
    /// How opaque the grounds are, in place of what the drawing is asked: from one place across the panel to another.
    pub veil: Option<Veil>,
    /// The game is softened behind what is not opaque (the menu alone).
    pub glass: bool,
}

/// The grounds' cover, 0 to 1: `opacity[0]` up to `x[0]` and `opacity[1]` from `x[1]` on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Veil {
    pub x: [f32; 2],
    pub opacity: [f32; 2],
}

impl Scene {
    pub fn new(width: f32, height: f32) -> Scene {
        Scene { width, height, items: Vec::new(), outline: Vec::new(), aside: Vec::new(), veil: None, glass: false }
    }

    pub fn rect(&mut self, area: Area, radius: f32, colour: Rgb) {
        self.items.push(Item::Rect { area, radius, colour });
    }

    pub fn border(&mut self, area: Area, radius: f32, width: f32, colour: Rgb) {
        self.items.push(Item::Border { area, radius, width, colour });
    }

    pub fn slant(&mut self, area: Area, fill: Fill) {
        self.items.push(Item::Slant { area, fill });
    }

    pub fn shape(&mut self, points: Vec<[f32; 2]>, fill: Fill) {
        self.items.push(Item::Shape { points, fill });
    }

    /// The line around a [`Self::slant`], just inside it.
    pub fn slant_border(&mut self, a: Area, width: f32, colour: Rgb) {
        let lean = LEAN * a.h / 2.0;
        let (l, t, r, b) = (a.x + width * 0.6, a.y + width / 2.0, a.x + a.w - width * 0.6, a.y + a.h - width / 2.0);
        self.line(vec![[l + lean, t], [r + lean, t], [r - lean, b], [l - lean, b], [l + lean, t]], width, colour);
    }

    /// A share as slanted marks side by side: those reached in `colour`, those past `limit` (0 to 1) in `past`.
    pub fn marks(&mut self, a: Area, count: usize, share: f32, colour: Rgb, (limit, past): (f32, Rgb)) {
        const GAP: f32 = 3.0;
        let wide = (a.w - GAP * (count.max(1) - 1) as f32) / count.max(1) as f32;
        let reached = (share.clamp(0.0, 1.0) * count as f32).round() as usize;
        for i in 0..count {
            let mark = area(a.x + (wide + GAP) * i as f32, a.y, wide, a.h);
            let fill = match i < reached {
                true if i as f32 >= limit * count as f32 => Fill::solid(past),
                true => Fill::solid(colour),
                false => Fill::veil(super::theme::WHITE, 0.12),
            };
            self.slant(mark, fill);
        }
    }

    /// The slanted stroke that parts two figures, its middle at `(x, y)`.
    pub fn stroke(&mut self, x: f32, y: f32, height: f32, colour: Rgb) {
        self.slant(area(x - 1.0, y - height / 2.0, 2.0, height), Fill::veil(colour, 0.85));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, x: f32, y: f32, text: impl Into<String>, size: f32, weight: Weight, colour: Rgb, align: Align) {
        self.items.push(Item::Text { x, y, text: text.into(), size, weight, colour, align, max: 0.0 });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text_max(&mut self, x: f32, y: f32, text: impl Into<String>, size: f32, weight: Weight, colour: Rgb, max: f32) {
        self.items.push(Item::Text { x, y, text: text.into(), size, weight, colour, align: Align::Left, max });
    }

    /// `text` in the regular weight, wrapped ([`Item::Paragraph`]).
    #[allow(clippy::too_many_arguments)]
    pub fn paragraph(&mut self, x: f32, y: f32, width: f32, pitch: f32, lines: usize, text: impl Into<String>, size: f32, colour: Rgb) {
        self.items.push(Item::Paragraph { x, y, width, pitch, lines, text: text.into(), size, colour });
    }

    pub fn stack(&mut self, area: Area, pitch: f32, blocks: Vec<Block>) {
        self.items.push(Item::Stack { area, pitch, blocks });
    }

    pub fn flow(&mut self, x: f32, y: f32, align: Align, gap: f32, parts: Vec<Part>) {
        self.items.push(Item::Flow { x, y, align, gap, parts });
    }

    pub fn line(&mut self, points: Vec<[f32; 2]>, width: f32, colour: Rgb) {
        self.items.push(Item::Line { points, width, colour });
    }

    /// The SCUBA mark in `area`, in the accent.
    pub fn logo(&mut self, area: Area) {
        self.items.push(Item::Logo { area, colour: super::theme::GREEN });
    }

    /// Scuba's mark, the puppy with the dive mask.
    pub fn puppy(&mut self, area: Area) {
        self.items.push(Item::Puppy { area });
    }

    /// The light on the edge of a pane of glass.
    pub fn rim(&mut self, area: Area, radius: f32, strength: f32) {
        self.items.push(Item::Rim { area, radius, strength });
    }

    /// A drop of lit glass: the accent, lighter at the top.
    pub fn drop(&mut self, area: Area, radius: f32) {
        use super::theme::{BRIGHT, GREEN};
        self.shape(rounded(area, radius), Fill { colours: [BRIGHT, GREEN], cover: [1.0; 2], down: true });
    }

    /// Its size in pixels, drawn at `s` pixels to a unit.
    pub(super) fn pixels(&self, s: f32) -> (u32, u32) {
        (((self.width * s).round() as u32).max(1), ((self.height * s).round() as u32).max(1))
    }

    /// Every text the scene shows, joined by newlines (tests read it).
    pub fn texts(&self) -> String {
        fn words(parts: &[Part]) -> impl Iterator<Item = String> + '_ {
            parts.iter().filter_map(|p| match p {
                Part::Text { text, .. } | Part::Cut { text, .. } | Part::Unit { text, .. } | Part::Key { text, .. } => Some(text.clone()),
                Part::Face { face: Face::Letter(letter), .. } => Some(letter.to_string()),
                Part::Face { .. } | Part::Stroke { .. } | Part::Mark(_) | Part::Gap(_) => None,
            })
        }
        let mut out = Vec::new();
        for item in &self.items {
            match item {
                Item::Text { text, .. } | Item::Paragraph { text, .. } => out.push(text.clone()),
                Item::Flow { parts, .. } => out.extend(words(parts)),
                Item::Stack { blocks, .. } => {
                    for block in blocks {
                        match block {
                            Block::Words { text, .. } => out.push(text.clone()),
                            Block::Runs { runs, .. } => out.extend(runs.iter().flat_map(|run| words(run))),
                            Block::Space(_) => {}
                        }
                    }
                }
                Item::Rect { .. }
                | Item::Border { .. }
                | Item::Slant { .. }
                | Item::Shape { .. }
                | Item::Glow { .. }
                | Item::Line { .. }
                | Item::Rim { .. }
                | Item::Puppy { .. }
                | Item::Logo { .. } => {}
            }
        }
        out.join("\n")
    }
}

/// Side of a [`Part::Mark`], logical units.
const MARK: f32 = 7.0;
/// Between the parts of a run ([`Block::Runs`]).
const RUN_GAP: f32 = 6.0;

/// The scale at which a scene at the side of a `width` x `height` output
/// goes from its top to its bottom, or as much smaller as its width asks.
pub fn side_scale(scene: &Scene, width: u32, height: u32) -> f32 {
    (height as f32 / scene.height).min(width as f32 * 0.98 / scene.width)
}

/// A scene drawn, rows top to bottom.
pub(super) struct Picture {
    pub(super) width: u32,
    pub(super) height: u32,
    pixels: Vec<Rgb>,
    /// How opaque each pixel is; `None`: all are.
    alpha: Option<Vec<u8>>,
}

impl Picture {
    /// Its pixels as the overlay blends them: each colour as it is, not times
    /// its alpha, and how much of it covers the frame.
    pub(super) fn straight(self) -> Vec<[u8; 4]> {
        match self.alpha {
            Some(alpha) => self.pixels.into_iter().zip(alpha).map(|([r, g, b], a)| [r, g, b, a]).collect(),
            None => self.pixels.into_iter().map(|[r, g, b]| [r, g, b, 255]).collect(),
        }
    }
}

struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<Rgb>,
    /// How opaque each pixel is; `None`: all are.
    alpha: Option<Vec<u8>>,
}

/// The signed distance of `(px, py)` from a rounded rectangle (negative inside).
fn distance(px: f32, py: f32, (x0, y0, x1, y1): (f32, f32, f32, f32), radius: f32) -> f32 {
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (hx, hy) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
    let r = radius.min(hx).min(hy);
    let (qx, qy) = ((px - cx).abs() - (hx - r), (py - cy).abs() - (hy - r));
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

/// The rectangle around `points`: left, top, right, bottom; `None` for a line without an inside.
fn bounds_of(points: &[[f32; 2]]) -> Option<(f32, f32, f32, f32)> {
    let first = points.first()?;
    let b = points.iter().fold((first[0], first[1], first[0], first[1]), |b, p| (b.0.min(p[0]), b.1.min(p[1]), b.2.max(p[0]), b.3.max(p[1])));
    (b.2 > b.0 && b.3 > b.1).then_some(b)
}

/// How much of each pixel of row `y`, from column `left` on, is inside the closed line through `points`: measured on
/// four lines of the row, exactly along each.
fn covered(points: &[[f32; 2]], y: u32, left: u32, row: &mut [f32]) {
    const LINES: usize = 4;
    row.fill(0.0);
    let mut at: Vec<f32> = Vec::with_capacity(8);
    for k in 0..LINES {
        let line = y as f32 + (k as f32 + 0.5) / LINES as f32;
        at.clear();
        for (i, &[x0, y0]) in points.iter().enumerate() {
            let [x1, y1] = points[(i + 1) % points.len()];
            if (y0 <= line) != (y1 <= line) {
                at.push(x0 + (line - y0) / (y1 - y0) * (x1 - x0) - left as f32);
            }
        }
        at.sort_unstable_by(f32::total_cmp);
        for pair in at.chunks_exact(2) {
            let (from, to) = (pair[0].clamp(0.0, row.len() as f32), pair[1].clamp(0.0, row.len() as f32));
            let mut x = from;
            while x < to {
                let pixel = x as usize;
                let end = to.min((pixel + 1) as f32);
                if let Some(cover) = row.get_mut(pixel) {
                    *cover += (end - x) / LINES as f32;
                }
                x = end;
            }
        }
    }
    for cover in row {
        *cover = cover.min(1.0);
    }
}

fn lerp(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round().clamp(0.0, 255.0) as u8)
}

impl Canvas {
    fn blend(&mut self, x: u32, y: u32, colour: Rgb, cover: f32) {
        if cover <= 0.001 {
            return;
        }
        let at = (y * self.width + x) as usize;
        self.pixels[at] = if cover >= 0.999 { colour } else { lerp(self.pixels[at], colour, cover) };
        if let Some(alpha) = &mut self.alpha
            && !super::theme::is_ground(colour)
        {
            let was = f32::from(alpha[at]);
            alpha[at] = (was + (255.0 - was) * cover).round() as u8;
        }
    }

    /// [`Self::blend`] for a slope: a colour between two steps of the screen's is one or the other by its place, which
    /// the eye takes for the one between them; without it a slow slope over the dark ground shows as bands.
    fn tint(&mut self, x: u32, y: u32, colour: Rgb, cover: f32) {
        if cover <= 0.001 || cover >= 0.999 {
            return self.blend(x, y, colour, cover);
        }
        let noise = (52.982_918 * (0.067_110_56 * x as f32 + 0.005_837_15 * y as f32).fract()).fract() - 0.5;
        let at = (y * self.width + x) as usize;
        let was = self.pixels[at];
        self.blend(x, y, colour, cover);
        self.pixels[at] = std::array::from_fn(|i| {
            let (from, to) = (f32::from(was[i]), f32::from(colour[i]));
            (from + (to - from) * cover + noise).round().clamp(0.0, 255.0) as u8
        });
    }

    /// Fills the inside of the closed line through `points` (pixels).
    fn polygon(&mut self, points: &[[f32; 2]], fill: &Fill) {
        let Some(b) = bounds_of(points) else { return };
        let (rows, cols) = (self.span(b.1, b.3, self.height), self.span(b.0, b.2, self.width));
        let mut row = vec![0.0f32; cols.len()];
        for y in rows {
            covered(points, y, cols.start, &mut row);
            for (i, &cover) in row.iter().enumerate().filter(|(_, c)| **c > 0.0) {
                let x = cols.start + i as u32;
                let t = if fill.down { (y as f32 + 0.5 - b.1) / (b.3 - b.1) } else { (x as f32 + 0.5 - b.0) / (b.2 - b.0) }.clamp(0.0, 1.0);
                let share = fill.cover[0] + (fill.cover[1] - fill.cover[0]) * t;
                let colour = lerp(fill.colours[0], fill.colours[1], t);
                if fill.cover[0] == fill.cover[1] { self.blend(x, y, colour, cover * share) } else { self.tint(x, y, colour, cover * share) }
            }
        }
    }

    fn glow(&mut self, [cx, cy]: [f32; 2], radius: f32, colour: Rgb, cover: f32) {
        for y in self.span(cy - radius, cy + radius, self.height) {
            for x in self.span(cx - radius, cx + radius, self.width) {
                let away = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt() / radius;
                let near = (1.0 - away).max(0.0);
                self.tint(x, y, colour, cover * near * near * (3.0 - 2.0 * near));
            }
        }
    }

    /// Lets the game be seen outside the closed lines through `first` and `second` (pixels).
    fn cut(&mut self, first: &[[f32; 2]], second: &[[f32; 2]]) {
        let (width, height) = (self.width, self.height);
        let Some(alpha) = &mut self.alpha else { return };
        let (mut row, mut beside) = (vec![0.0f32; width as usize], vec![0.0f32; width as usize]);
        for y in 0..height {
            covered(first, y, 0, &mut row);
            covered(second, y, 0, &mut beside);
            for ((a, cover), more) in alpha[(y * width) as usize..].iter_mut().zip(&row).zip(&beside) {
                *a = (f32::from(*a) * (cover + more).min(1.0)).round() as u8;
            }
        }
    }

    /// A line of `w` pixels through `points` (pixels): each pixel covered
    /// once, by the nearest stretch, so that the joints are not brighter.
    fn polyline(&mut self, points: &[[f32; 2]], w: f32, colour: Rgb) {
        let half = w / 2.0;
        let bound = |i: usize, f: fn(f32, f32) -> f32, from: f32| points.iter().map(|p| p[i]).fold(from, f);
        let cols = self.span(bound(0, f32::min, f32::MAX) - half - 1.0, bound(0, f32::max, 0.0) + half + 1.0, self.width);
        let rows = self.span(bound(1, f32::min, f32::MAX) - half - 1.0, bound(1, f32::max, 0.0) + half + 1.0, self.height);
        if cols.is_empty() || rows.is_empty() {
            return;
        }
        let wide = cols.len();
        let mut cover = vec![0.0f32; wide * rows.len()];
        for pair in points.windows(2) {
            let ([x0, y0], [x1, y1]) = (pair[0], pair[1]);
            let (dx, dy) = (x1 - x0, y1 - y0);
            let len = (dx * dx + dy * dy).max(1e-6);
            let near = |a: f32, b: f32, r: &std::ops::Range<u32>| {
                let lo = (a.min(b) - half - 1.0).floor().max(r.start as f32) as u32;
                let hi = ((a.max(b) + half + 1.0).ceil().max(0.0) as u32).min(r.end);
                lo..hi
            };
            for y in near(y0, y1, &rows) {
                for x in near(x0, x1, &cols) {
                    let (px, py) = (x as f32 + 0.5 - x0, y as f32 + 0.5 - y0);
                    let t = ((px * dx + py * dy) / len).clamp(0.0, 1.0);
                    let away = ((px - t * dx).powi(2) + (py - t * dy).powi(2)).sqrt();
                    let at = (y - rows.start) as usize * wide + (x - cols.start) as usize;
                    cover[at] = cover[at].max((half + 0.5 - away).clamp(0.0, 1.0));
                }
            }
        }
        for (i, c) in cover.into_iter().enumerate() {
            self.blend(cols.start + (i % wide) as u32, rows.start + (i / wide) as u32, colour, c);
        }
    }

    fn span(&self, lo: f32, hi: f32, extent: u32) -> std::ops::Range<u32> {
        (lo.floor().max(0.0) as u32)..(hi.ceil().max(0.0) as u32).min(extent)
    }

    /// Fills the rounded rectangle `b` with `cover(distance)` of `colour`.
    fn shade(&mut self, b: (f32, f32, f32, f32), radius: f32, colour: Rgb, cover: impl Fn(f32) -> f32) {
        let rows = self.span(b.1 - 1.0, b.3 + 1.0, self.height);
        let cols = self.span(b.0 - 1.0, b.2 + 1.0, self.width);
        for y in rows {
            for x in cols.clone() {
                self.blend(x, y, colour, cover(distance(x as f32 + 0.5, y as f32 + 0.5, b, radius)));
            }
        }
    }

    fn fill(&mut self, b: (f32, f32, f32, f32), radius: f32, colour: Rgb) {
        self.shade(b, radius, colour, |d| (0.5 - d).clamp(0.0, 1.0));
    }

    /// [`Item::Rim`], `s` pixels to a unit.
    fn rim(&mut self, b: (f32, f32, f32, f32), radius: f32, strength: f32, s: f32) {
        let (w, sheen) = ((1.25 * s).max(1.0), 15.0 * s);
        let (wide, high) = (b.2 - b.0, b.3 - b.1);
        let r = radius.min(wide / 2.0).min(high / 2.0).max(1.0);
        for y in self.span(b.1, b.3, self.height) {
            for x in self.span(b.0, b.2, self.width) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let down = py - b.1;
                let d = distance(px, py, b, radius);
                let line = (0.5 - d).clamp(0.0, 1.0) * (d + w + 0.5).clamp(0.0, 1.0);
                if line > 0.0 {
                    // The way the edge leans here, and how much of the light from the upper left it catches.
                    let (qx, qy) = ((b.0 + r - px).max(0.0) - (px - b.2 + r).max(0.0), (b.1 + r - py).max(0.0) - (py - b.3 + r).max(0.0));
                    let lit = (qx * 0.5 + qy * 0.87) / (qx * qx + qy * qy).sqrt().max(1e-3);
                    let along = ((px - b.0) / wide + down / high) / 2.0;
                    let light = if lit > 0.0 { 0.12 + 0.62 * lit * (1.0 - 0.75 * along) } else { 0.12 + 0.3 * -lit * along };
                    self.tint(x, y, super::theme::WHITE, line * light * strength);
                } else if d < 0.0 && down < sheen {
                    let near = 1.0 - down / sheen;
                    self.tint(x, y, super::theme::WHITE, 0.085 * near * near * strength);
                }
            }
        }
    }

    /// The puppy, `side` pixels wide and high.
    fn puppy(&mut self, left: f32, top: f32, side: f32) {
        let picture = if scuba_ingame_ui::logo::odin() { ODIN } else { PUPPY };
        let step = PUPPY_SIDE as f32 / side.max(1.0);
        let (left, top) = (left.round(), top.round());
        for y in self.span(top, top + side, self.height) {
            for x in self.span(left, left + side, self.width) {
                // The mean of what of the picture falls on the pixel, each point by its cover.
                let (u, v) = ((x as f32 - left) * step, (y as f32 - top) * step);
                let range = |from: f32| {
                    let first = (from.max(0.0) as usize).min(PUPPY_SIDE - 1);
                    first..((from + step).ceil() as usize).clamp(first + 1, PUPPY_SIDE)
                };
                let (mut sum, mut all, mut points) = ([0.0f32; 3], 0.0f32, 0.0f32);
                for row in range(v) {
                    for column in range(u) {
                        let at = (row * PUPPY_SIDE + column) * 4;
                        let Some(&[r, g, b, a]) = picture.get(at..at + 4) else { continue };
                        let a = f32::from(a);
                        for (sum, c) in sum.iter_mut().zip([r, g, b]) {
                            *sum += f32::from(c) * a;
                        }
                        (all, points) = (all + a, points + 1.0);
                    }
                }
                if all > 0.0 {
                    self.blend(x, y, sum.map(|c| (c / all).round() as u8), all / points / 255.0);
                }
            }
        }
    }

    /// A line `w` pixels wide just inside the rounded rectangle `b`.
    fn outline(&mut self, b: (f32, f32, f32, f32), radius: f32, w: f32, colour: Rgb) {
        self.shade(b, radius, colour, |d| (0.5 - d).clamp(0.0, 1.0) * (d + w + 0.5).clamp(0.0, 1.0));
    }

    fn mask(&mut self, left: i32, top: i32, mask: &font::Mask, colour: Rgb) {
        for my in 0..mask.height {
            let y = top + my as i32;
            if y < 0 || y >= self.height as i32 {
                continue;
            }
            for mx in 0..mask.width {
                let x = left + mx as i32;
                if x >= 0 && x < self.width as i32 {
                    let cover = f32::from(mask.alpha[(my * mask.width + mx) as usize]) / 255.0;
                    self.blend(x as u32, y as u32, colour, cover);
                }
            }
        }
    }
}

/// A line's mask at `size` logical units times `s`.
fn line(text: &str, size: f32, weight: Weight, spacing: f32, s: f32) -> Option<font::Mask> {
    if text.is_empty() {
        return None;
    }
    let px = (size * s).round().max(8.0) as u32;
    font::rasterize_line(text, px, weight, (spacing * s).round() as i32)
}

fn width_of(text: &str, size: f32, weight: Weight, spacing: f32, s: f32) -> f32 {
    line(text, size, weight, spacing, s).map_or_else(
        // Without a system font nothing is drawn; keep the layout sane.
        || text.chars().count() as f32 * size * s * 0.52,
        |m| m.width as f32,
    )
}

/// `text` cut to `max` pixels, with "..." where cut.
fn cut(text: &str, size: f32, weight: Weight, max: f32, s: f32) -> String {
    if max <= 0.0 || width_of(text, size, weight, 0.0, s) <= max {
        return text.to_owned();
    }
    let mut out: String = text.to_owned();
    while out.pop().is_some() {
        let candidate = format!("{}...", out.trim_end());
        if width_of(&candidate, size, weight, 0.0, s) <= max {
            return candidate;
        }
    }
    String::new()
}

/// `text` wrapped to `max` pixels, at most `lines` lines (the last cut).
fn wrap(text: &str, size: f32, weight: Weight, max: f32, lines: usize, s: f32) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut out: Vec<String> = Vec::new();
    if lines == 0 {
        return out;
    }
    let mut current = String::new();
    for (i, word) in words.iter().enumerate() {
        let candidate = if current.is_empty() { (*word).to_owned() } else { format!("{current} {word}") };
        if current.is_empty() || width_of(&candidate, size, weight, 0.0, s) <= max {
            current = candidate;
            continue;
        }
        if out.len() + 1 == lines {
            current = cut(&format!("{current} {}", words[i..].join(" ")), size, weight, max, s);
            break;
        }
        out.push(std::mem::replace(&mut current, (*word).to_owned()));
    }
    if !current.is_empty() && out.len() < lines {
        out.push(current);
    }
    out
}

fn anchor(x: f32, width: f32, align: Align) -> f32 {
    match align {
        Align::Left => x,
        Align::Center => x - width / 2.0,
        Align::Right => x - width,
    }
}

/// How much wider a keycap is than its words, on each side, in pixels.
fn key_pad(size: f32, s: f32) -> f32 {
    (size * 0.55 * s).round()
}

/// The width of each of `parts`, in pixels.
fn widths_of(parts: &[Part], s: f32) -> Vec<f32> {
    let width = |p: &Part| match p {
        Part::Text { text, size, weight, spacing, .. } => width_of(text, *size, *weight, *spacing, s),
        Part::Cut { text, size, weight, max, .. } => width_of(&cut(text, *size, *weight, max * s, s), *size, *weight, 0.0, s),
        Part::Unit { text, size, .. } => width_of(text, *size, Weight::Semibold, 0.0, s),
        Part::Stroke { height, .. } => (2.0 + LEAN * height) * s,
        Part::Key { text, size } => width_of(text, *size, Weight::Semibold, 0.0, s) + 2.0 * key_pad(*size, s),
        Part::Face { size, .. } => (size * 1.7 * s).round(),
        Part::Mark(_) => (MARK * s).round().max(3.0),
        Part::Gap(g) => g * s,
    };
    parts.iter().map(width).collect()
}

/// Draws `parts` from `at` on, their middle at `y` and `gap` between them, all in pixels.
fn draw_parts(canvas: &mut Canvas, parts: &[Part], widths: &[f32], mut at: f32, y: f32, gap: f32, s: f32) {
    let words = |canvas: &mut Canvas, x: f32, y: f32, text: &str, size: f32, weight: Weight, spacing: f32, colour: Rgb| {
        if let Some(m) = line(text, size, weight, spacing, s) {
            canvas.mask(x.round() as i32, (y - m.height as f32 / 2.0).round() as i32, &m, colour);
        }
    };
    for (part, w) in parts.iter().zip(widths) {
        match part {
            Part::Text { text, size, weight, colour, spacing } => words(canvas, at, y, text, *size, *weight, *spacing, *colour),
            Part::Cut { text, size, weight, colour, max } => words(canvas, at, y, &cut(text, *size, *weight, max * s, s), *size, *weight, 0.0, *colour),
            // The figures of both stand on one line: they are about 0.7 of their size high.
            Part::Unit { text, size, colour, beside } => words(canvas, at, y + (beside - size) * 0.35 * s, text, *size, Weight::Semibold, 0.0, *colour),
            Part::Stroke { height, colour } => {
                let (half, lean, wide) = (height * s / 2.0, LEAN * height * s, 2.0 * s);
                let points = [[at + lean, y - half], [at + lean + wide, y - half], [at + wide, y + half], [at, y + half]];
                canvas.polygon(&points, &Fill::veil(*colour, 0.85));
            }
            Part::Key { text, size } => {
                let half = (size * 0.85 * s).round();
                canvas.fill((at.round(), (y - half).round(), (at + w).round(), (y + half).round()), 7.0 * s, super::theme::TRACK);
                words(canvas, at + key_pad(*size, s), y, text, *size, Weight::Semibold, 0.0, super::theme::TEXT);
            }
            Part::Face { face, size } => {
                let (x, top) = (at.round(), (y - w / 2.0).round());
                let (mx, my, reach) = (x + w / 2.0, top + w / 2.0, w * 0.2);
                canvas.fill((x, top, x + w, top + w), w / 2.0, super::theme::TRACK);
                canvas.outline((x, top, x + w, top + w), w / 2.0, (1.25 * s).max(1.0), super::theme::RIM);
                let (stroke, ink) = ((1.7 * s).max(1.0), super::theme::WHITE);
                match face {
                    Face::Letter(letter) => {
                        let text = letter.to_string();
                        let wide = width_of(&text, *size, Weight::Bold, 0.0, s);
                        words(canvas, mx - wide / 2.0, my, &text, *size, Weight::Bold, 0.0, ink);
                    }
                    Face::Cross => {
                        canvas.polyline(&[[mx - reach, my - reach], [mx + reach, my + reach]], stroke, ink);
                        canvas.polyline(&[[mx + reach, my - reach], [mx - reach, my + reach]], stroke, ink);
                    }
                    Face::Circle => canvas.outline((mx - reach * 1.15, my - reach * 1.15, mx + reach * 1.15, my + reach * 1.15), reach * 1.15, stroke, ink),
                    Face::Square => canvas.polyline(&[[mx - reach, my - reach], [mx + reach, my - reach], [mx + reach, my + reach], [mx - reach, my + reach], [mx - reach, my - reach]], stroke, ink),
                    Face::Triangle => {
                        let (up, down) = (my - reach * 1.2, my + reach * 0.85);
                        canvas.polyline(&[[mx, up], [mx + reach * 1.2, down], [mx - reach * 1.2, down], [mx, up]], stroke, ink);
                    }
                }
            }
            Part::Mark(colour) => {
                let (x, top) = (at.round(), (y - w / 2.0).round() + 1.0);
                canvas.fill((x, top, x + w, top + w), 0.0, *colour);
            }
            Part::Gap(_) => {}
        }
        at += w + gap;
    }
}

/// The width of a row of parts with `gap` pixels between them.
fn row_width(widths: &[f32], gap: f32) -> f32 {
    widths.iter().sum::<f32>() + gap * widths.len().saturating_sub(1) as f32
}

fn draw_stack(canvas: &mut Canvas, a: Area, pitch: f32, blocks: &[Block], s: f32) {
    let mut at = 0.0f32;
    let room = |at: f32| ((a.h - at) / pitch + 0.01).max(0.0) as usize;
    let middle = |at: f32| (a.y + at + pitch / 2.0) * s;
    for block in blocks {
        match block {
            Block::Space(more) => at += more,
            Block::Words { text, size, weight, colour, lines } => {
                for l in wrap(text, *size, *weight, a.w * s, (*lines).min(room(at)), s) {
                    if let Some(m) = line(&l, *size, *weight, 0.0, s) {
                        canvas.mask((a.x * s).round() as i32, (middle(at) - m.height as f32 / 2.0).round() as i32, &m, *colour);
                    }
                    at += pitch;
                }
            }
            Block::Runs { runs, gap } => {
                let mut x = 0.0f32;
                for run in runs {
                    let widths = widths_of(run, s);
                    let wide = row_width(&widths, RUN_GAP * s);
                    if x > 0.0 && x + wide > a.w * s {
                        (x, at) = (0.0, at + pitch);
                    }
                    if room(at) == 0 {
                        return;
                    }
                    draw_parts(canvas, run, &widths, a.x * s + x, middle(at), RUN_GAP * s, s);
                    x += wide + gap * s;
                }
                if !runs.is_empty() {
                    at += pitch;
                }
            }
        }
    }
}

/// Draws `scene` at `s` pixels to a unit; with `opacity` (percent) its
/// grounds let that much less than all of the game through.
pub(super) fn raster(scene: &Scene, s: f32, opacity: Option<u32>) -> Picture {
    let (width, height) = scene.pixels(s);
    let all = (width * height) as usize;
    let alpha = match (scene.veil, opacity) {
        (Some(Veil { x: [start, end], opacity: [from, to] }), _) => {
            let share = |x: u32| from + (to - from) * (((x as f32 + 0.5) / s - start) / (end - start).max(1e-3)).clamp(0.0, 1.0);
            let row: Vec<u8> = (0..width).map(|x| (share(x).clamp(0.0, 1.0) * 255.0).round() as u8).collect();
            Some(row.repeat(height as usize))
        }
        (None, Some(pct)) => Some(vec![(pct.min(100) * 255 / 100) as u8; all]),
        (None, None) => (!scene.outline.is_empty()).then(|| vec![255; all]),
    };
    let mut canvas = Canvas { width, height, pixels: vec![super::theme::GROUND; all], alpha };
    let scaled = |points: &[[f32; 2]]| points.iter().map(|p| [p[0] * s, p[1] * s]).collect::<Vec<_>>();
    // Edges on whole pixels, so hairlines and bars stay sharp at any scale.
    let bounds = |a: Area| {
        let (x, y) = ((a.x * s).round(), (a.y * s).round());
        (x, y, ((a.x + a.w) * s).round().max(x + 1.0), ((a.y + a.h) * s).round().max(y + 1.0))
    };
    for item in &scene.items {
        match item {
            Item::Rect { area, radius, colour } => canvas.fill(bounds(*area), radius * s, *colour),
            Item::Border { area, radius, width, colour } => canvas.outline(bounds(*area), radius * s, (width * s).round().max(1.0), *colour),
            Item::Line { points, width, colour } => {
                let points: Vec<[f32; 2]> = points.iter().map(|p| [p[0] * s, p[1] * s]).collect();
                canvas.polyline(&points, (width * s).max(1.0), *colour);
            }
            Item::Slant { area, fill } => {
                // The upper and lower sides on whole pixels; the slanted ones where they fall.
                let (top, bottom) = ((area.y * s).round(), ((area.y + area.h) * s).round().max((area.y * s).round() + 1.0));
                let (left, right, lean) = (area.x * s, (area.x + area.w) * s, LEAN * (bottom - top) / 2.0);
                canvas.polygon(&[[left + lean, top], [right + lean, top], [right - lean, bottom], [left - lean, bottom]], fill);
            }
            Item::Shape { points, fill } => canvas.polygon(&scaled(points), fill),
            Item::Glow { x, y, radius, colour, cover } => canvas.glow([x * s, y * s], (radius * s).max(1.0), *colour, *cover),
            Item::Rim { area, radius, strength } => canvas.rim(bounds(*area), radius * s, *strength, s),
            Item::Puppy { area } => {
                let side = area.w.min(area.h);
                canvas.puppy((area.x + (area.w - side) / 2.0) * s, (area.y + (area.h - side) / 2.0) * s, side * s);
            }
            Item::Logo { area, colour } => {
                use scuba_ingame_ui::logo::HIGH;
                let (wide, outlines) = scuba_ingame_ui::logo::shown();
                let size = (area.w / wide).min(area.h / HIGH) * s;
                let (x, y) = ((area.x + area.w / 2.0) * s - wide * size / 2.0, (area.y + area.h / 2.0) * s - HIGH * size / 2.0);
                for outline in outlines {
                    let points: Vec<[f32; 2]> = outline.iter().map(|&(px, py)| [x + px * size, y + py * size]).collect();
                    canvas.polygon(&points, &Fill::solid(*colour));
                }
            }
            Item::Text { x, y, text, size, weight, colour, align, max } => {
                let text = cut(text, *size, *weight, max * s, s);
                if let Some(m) = line(&text, *size, *weight, 0.0, s) {
                    let left = anchor(x * s, m.width as f32, *align);
                    canvas.mask(left.round() as i32, (y * s - m.height as f32 / 2.0).round() as i32, &m, *colour);
                }
            }
            Item::Paragraph { x, y, width, pitch, lines, text, size, colour } => {
                for (i, l) in wrap(text, *size, Weight::Regular, width * s, *lines, s).iter().enumerate() {
                    if let Some(m) = line(l, *size, Weight::Regular, 0.0, s) {
                        let middle = (y + pitch * i as f32) * s;
                        canvas.mask((x * s).round() as i32, (middle - m.height as f32 / 2.0).round() as i32, &m, *colour);
                    }
                }
            }
            Item::Stack { area, pitch, blocks } => draw_stack(&mut canvas, *area, *pitch, blocks, s),
            Item::Flow { x, y, align, gap, parts } => {
                let widths = widths_of(parts, s);
                let at = anchor(x * s, row_width(&widths, gap * s), *align);
                draw_parts(&mut canvas, parts, &widths, at, y * s, gap * s, s);
            }
        }
    }
    if !scene.outline.is_empty() {
        canvas.cut(&scaled(&scene.outline), &scaled(&scene.aside));
    }
    Picture { width, height, pixels: canvas.pixels, alpha: canvas.alpha }
}

/// `scene` drawn at `s` pixels to a unit over an evening in place of the game, as a PNG: the tests' snapshots.
pub fn snapshot(scene: &Scene, s: f32) -> Vec<u8> {
    let mut picture = raster(scene, s, None);
    if let Some(alpha) = picture.alpha.take() {
        let (wide, high) = (picture.width as usize, picture.height as f32);
        for (i, (pixel, a)) in picture.pixels.iter_mut().zip(alpha).enumerate() {
            // An evening by the sea, softly: a sky from violet to orange, the sun, and dark water.
            let (x, y) = ((i % wide) as f32 / high, (i / wide) as f32 / high);
            let sun = (1.0 - ((x - 0.62).powi(2) + (y - 0.42).powi(2)).sqrt() * 2.4).clamp(0.0, 1.0);
            let sky = lerp(lerp([70, 60, 120], [235, 130, 80], (y / 0.55).min(1.0)), [255, 236, 190], sun);
            let game = lerp(sky, lerp([30, 90, 110], [8, 26, 40], ((y - 0.55) / 0.45).clamp(0.0, 1.0)), ((y - 0.55) * 14.0).clamp(0.0, 1.0));
            // Dimmed where the panel is glass, as over the game.
            let game = if scene.glass && a >= 150 { lerp([0, 0, 0], game, 0.62) } else { game };
            *pixel = lerp(game, *pixel, f32::from(a) / 255.0);
        }
    }
    png(&picture)
}

/// A PNG of `picture` (stored, not compressed).
fn png(picture: &Picture) -> Vec<u8> {
    fn crc(bytes: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in bytes {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }
    let chunk = |out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]| {
        out.extend((data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend(data);
        out.extend(&body);
        out.extend(crc(&body).to_be_bytes());
    };
    let mut raw = Vec::new();
    for row in picture.pixels.chunks(picture.width as usize) {
        raw.push(0);
        raw.extend(row.iter().flatten());
    }
    let mut z = vec![0x78, 0x01];
    let blocks = raw.chunks(65535).count();
    for (i, block) in raw.chunks(65535).enumerate() {
        z.push(u8::from(i + 1 == blocks));
        z.extend((block.len() as u16).to_le_bytes());
        z.extend((!(block.len() as u16)).to_le_bytes());
        z.extend(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut header = picture.width.to_be_bytes().to_vec();
    header.extend(picture.height.to_be_bytes());
    header.extend([8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_scale_with_the_output_and_always_fit() {
        let scene = Scene::new(950.0, 1080.0);
        assert_eq!(side_scale(&scene, 1920, 1080), 1.0);
        assert_eq!(side_scale(&scene, 3840, 2160), 2.0);
        assert_eq!(side_scale(&scene, 3440, 1440), 1440.0 / 1080.0, "from top to bottom on a wide output too");
        for (w, h) in [(1280, 720), (1280, 800), (640, 360), (3440, 1440), (800, 1280)] {
            let s = side_scale(&scene, w, h);
            assert!(scene.width * s <= w as f32 && scene.height * s <= h as f32, "{w}x{h}: {s}");
        }
    }

    #[test]
    fn a_logo_is_its_colour_inside_its_own_area_and_nothing_else_changes() {
        let blank = raster(&Scene::new(100.0, 100.0), 1.0, None);
        let mut scene = Scene::new(100.0, 100.0);
        scene.logo(area(20.0, 20.0, 40.0, 40.0));
        let drawn = raster(&scene, 1.0, None);
        let mut full = 0;
        for y in 0..100u32 {
            for x in 0..100u32 {
                let at = (y * 100 + x) as usize;
                if drawn.pixels[at] != blank.pixels[at] {
                    full += usize::from(drawn.pixels[at] == super::super::theme::GREEN);
                    assert!((20..60).contains(&x) && (20..60).contains(&y), "{x},{y}");
                }
            }
        }
        assert!(full > 300, "{full}");
        // Too small to read, or partly off the scene: no panic.
        let mut scene = Scene::new(100.0, 100.0);
        scene.logo(area(10.0, 10.0, 2.0, 2.0));
        scene.logo(area(90.0, 90.0, 40.0, 40.0));
        scene.logo(area(-30.0, -30.0, 40.0, 40.0));
        let _ = raster(&scene, 1.0, None);
    }

    /// The upper side of a slant stands to the right of the lower one, and all of it keeps its area.
    #[test]
    fn a_slant_leans_as_the_panels_do_and_keeps_its_size() {
        let mut scene = Scene::new(60.0, 40.0);
        scene.slant(area(20.0, 10.0, 20.0, 20.0), Fill::solid([255, 0, 0]));
        let p = raster(&scene, 1.0, None);
        let red = |x: u32, y: u32| f32::from(p.pixels[(y * p.width + x) as usize][0].saturating_sub(super::super::theme::GROUND[0])) / f32::from(255 - super::super::theme::GROUND[0]);
        let first = |y: u32| (0..60).find(|&x| red(x, y) > 0.5).unwrap();
        let lean = (LEAN * 9.5).round() as u32;
        assert_eq!((first(10), first(29)), (20 + lean, 20 - lean));
        let sum: f32 = (0..40).flat_map(|y| (0..60).map(move |x| (x, y))).map(|(x, y)| red(x, y)).sum();
        assert!((sum - 400.0).abs() < 4.0, "{sum}");
        assert_eq!((red(30, 9), red(30, 30)), (0.0, 0.0));
    }

    #[test]
    fn a_fill_fades_from_one_side_to_the_other() {
        let mut scene = Scene::new(100.0, 10.0);
        scene.shape(vec![[0.0, 0.0], [100.0, 0.0], [100.0, 10.0], [0.0, 10.0]], Fill::across([255, 255, 255], 1.0, 0.0));
        let p = raster(&scene, 1.0, None);
        let at = |x: usize| p.pixels[5 * 100 + x][0];
        assert!(at(1) > 245 && at(98) < 20 && at(25) > at(50) && at(50) > at(75), "{} {} {}", at(1), at(50), at(98));
    }

    /// A slow slope over the ground goes up without steps wider than the eye sees: neighbours differ by the noise, and
    /// the mean of a stretch by less than one step of the screen's.
    #[test]
    fn a_glow_has_no_bands() {
        let mut scene = Scene::new(400.0, 40.0);
        scene.items.push(Item::Glow { x: 0.0, y: 20.0, radius: 400.0, colour: [255, 255, 255], cover: 0.1 });
        let p = raster(&scene, 1.0, None);
        let mean = |x: usize| (0..40).flat_map(|y| (x..x + 8).map(move |x| (x, y))).map(|(x, y)| f32::from(p.pixels[y * 400 + x][0])).sum::<f32>() / 320.0;
        let means: Vec<f32> = (0..49).map(|i| mean(i * 8)).collect();
        assert!(means.windows(2).all(|m| m[1] <= m[0] + 0.1 && m[0] - m[1] < 1.0), "{means:?}");
        assert!(means[0] - means[48] > 20.0);
    }

    /// Outside a panel's outline the game is seen, inside it its grounds are as opaque as its veil says.
    #[test]
    fn an_outline_cuts_the_panel_and_its_veil_goes_from_side_to_side() {
        let mut scene = Scene::new(100.0, 20.0);
        scene.outline = vec![[0.0, 0.0], [80.0, 0.0], [60.0, 20.0], [0.0, 20.0]];
        scene.aside = vec![[90.0, 5.0], [98.0, 5.0], [98.0, 15.0], [90.0, 15.0]];
        scene.veil = Some(Veil { x: [0.0, 100.0], opacity: [0.9, 0.5] });
        scene.rect(area(5.0, 5.0, 10.0, 10.0), 0.0, super::super::theme::GREEN);
        let p = raster(&scene, 1.0, Some(80));
        let alpha = p.alpha.as_ref().unwrap();
        let at = |x: usize, y: usize| alpha[y * 100 + x];
        assert_eq!((at(85, 10), at(79, 19), at(10, 10)), (0, 0, 255));
        assert!((127..=135).contains(&at(94, 10)) && at(94, 2) == 0, "the part beside it");
        assert!((228..=230).contains(&at(0, 0)) && at(50, 10) < at(20, 10), "{} {} {}", at(0, 0), at(20, 10), at(50, 10));
        assert!(at(77, 0) > 0 && at(77, 18) == 0, "cut slanted");
        assert_eq!(p.straight()[85 + 100 * 10][3], 0);
    }

    /// What comes after a text goes under its last line however many it takes, and nothing passes the stack's end.
    #[test]
    #[cfg(windows)]
    fn a_stack_places_each_piece_under_the_real_end_of_the_one_before() {
        let words = |text: &str, colour| Block::Words { text: text.into(), size: 14.0, weight: Weight::Regular, colour, lines: 9 };
        let rows_of = |blocks: Vec<Block>, colour: Rgb| {
            let mut scene = Scene::new(200.0, 200.0);
            scene.stack(area(10.0, 10.0, 180.0, 100.0), 20.0, blocks);
            let p = raster(&scene, 1.0, None);
            let rows: Vec<u32> = (0..200).filter(|y| (0..200).any(|x| p.pixels[(y * 200 + x) as usize] == colour)).collect();
            (rows.first().copied().unwrap_or(0), rows.last().copied().unwrap_or(0))
        };
        let (red, blue) = ([255, 0, 0], [0, 0, 255]);
        let short = rows_of(vec![words("HHH", red), words("HHH", blue)], blue);
        let long = rows_of(vec![words(&"HHHHHHHH ".repeat(6), red), words("HHH", blue)], blue);
        assert!((30..50).contains(&short.0) && long.0 >= short.0 + 40, "{short:?} {long:?}");
        let full = rows_of(vec![words(&"HHHHHHHH ".repeat(60), red)], red);
        assert!(full.1 < 110, "{full:?}");
        let run = |colour| vec![Part::Text { text: "HHHHHH".into(), size: 14.0, weight: Weight::Regular, colour, spacing: 0.0 }];
        let wrapped = rows_of(vec![Block::Runs { runs: vec![run(red), run(red), run(red), run(blue)], gap: 10.0 }], blue);
        assert!((30..50).contains(&wrapped.0), "the fourth goes to the second line: {wrapped:?}");
        assert_eq!(rows_of(vec![Block::Space(95.0), words("HHH", blue)], blue), (0, 0), "no room");
    }

    #[test]
    fn rounded_rects_cut_their_corners_and_borders_stay_hollow() {
        let mut scene = Scene::new(40.0, 40.0);
        scene.rect(area(10.0, 10.0, 20.0, 20.0), 8.0, [255, 0, 0]);
        let p = raster(&scene, 1.0, None);
        let at = |p: &Picture, x: u32, y: u32| p.pixels[(y * p.width + x) as usize];
        assert_eq!(at(&p, 20, 20), [255, 0, 0]);
        assert_eq!(at(&p, 10, 10), super::super::theme::GROUND);
        let mut scene = Scene::new(40.0, 40.0);
        scene.border(area(10.0, 10.0, 20.0, 20.0), 0.0, 1.0, [255, 0, 0]);
        let p = raster(&scene, 1.0, None);
        assert_eq!(at(&p, 20, 10), [255, 0, 0]);
        assert_eq!(at(&p, 20, 20), super::super::theme::GROUND);
    }

    /// A hairline covers whole pixels at every scale: never a blurred one.
    #[test]
    fn hairlines_stay_sharp_at_any_scale() {
        for s in [0.5, 0.5625, 0.72, 0.75, 0.9375, 1.0, 1.333, 2.0] {
            let mut scene = Scene::new(40.0, 40.0);
            scene.rect(area(0.0, 13.0, 40.0, 1.0), 0.0, [255, 0, 0]);
            let p = raster(&scene, s, None);
            let reds: Vec<u8> = (0..p.height).map(|y| p.pixels[(y * p.width + 5) as usize][0]).filter(|&r| r > 20).collect();
            assert!(!reds.is_empty() && reds.iter().all(|&r| r == 255), "{s}: {reds:?}");
        }
    }

    /// The figures of every weight have one width, so a changing number does
    /// not push what is beside it.
    #[test]
    #[cfg(windows)]
    fn digits_have_one_width() {
        for weight in [Weight::Regular, Weight::Semibold, Weight::Bold, Weight::Display] {
            for px in [11.0, 14.0, 20.0, 50.0] {
                let widths: Vec<f32> = ('0'..='9').map(|d| width_of(&d.to_string().repeat(8), px, weight, 0.0, 1.0)).collect();
                assert!(widths.iter().all(|w| *w == widths[0]), "{weight:?} {px}: {widths:?}");
            }
        }
    }

    #[test]
    fn a_translucent_panel_keeps_its_text_opaque() {
        let mut scene = Scene::new(40.0, 40.0);
        scene.rect(area(0.0, 0.0, 40.0, 40.0), 0.0, super::super::theme::GROUND);
        scene.rect(area(10.0, 10.0, 10.0, 10.0), 0.0, super::super::theme::GREEN);
        let alpha = raster(&scene, 1.0, Some(80)).alpha.unwrap();
        assert_eq!((alpha[0], alpha[15 * 40 + 15]), (204, 255));
        assert!(raster(&scene, 1.0, None).alpha.is_none());
    }

    #[test]
    fn the_overlay_gets_the_colours_as_they_are_and_their_cover_beside_them() {
        let mut scene = Scene::new(40.0, 40.0);
        scene.rect(area(10.0, 10.0, 10.0, 10.0), 0.0, super::super::theme::GREEN);
        let [r, g, b] = super::super::theme::GREEN;
        let [x, y, z] = super::super::theme::GROUND;
        let pixels = raster(&scene, 1.0, Some(80)).straight();
        assert_eq!((pixels[0], pixels[15 * 40 + 15]), ([x, y, z, 204], [r, g, b, 255]), "not times their alpha");
        assert_eq!(raster(&scene, 1.0, None).straight()[0], [x, y, z, 255]);
    }

    #[test]
    fn a_line_goes_through_its_points_and_nowhere_else() {
        let mut scene = Scene::new(40.0, 40.0);
        scene.line(vec![[5.0, 20.5], [20.0, 20.5], [35.0, 20.5]], 1.0, [255, 0, 0]);
        scene.line(vec![[-50.0, 5.0], [90.0, 5.0]], 1.0, [0, 255, 0]);
        scene.line(Vec::new(), 1.0, [0, 0, 255]);
        let p = raster(&scene, 1.0, None);
        let at = |x: u32, y: u32| p.pixels[(y * p.width + x) as usize];
        assert_eq!((at(20, 20), at(10, 20)), ([255, 0, 0], [255, 0, 0]), "a joint is as bright as the rest");
        assert_eq!(at(20, 24), super::super::theme::GROUND);
        assert_eq!(at(2, 20), super::super::theme::GROUND);
    }
}
