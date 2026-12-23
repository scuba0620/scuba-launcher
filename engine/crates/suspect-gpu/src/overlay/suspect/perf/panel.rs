//! How the monitor looks: the drawing of a [`Readout`] in its three sizes.
//! Every figure has a place of its own that does not depend on the others or
//! on its length, so nothing moves as the figures change.
//!
//! The mark's slanted cuts go through all of it: the field the logo stands
//! on, the strokes between two figures and before a group's name, the marks a
//! bar is made of, the corner cut from a panel. Few lines, and no frame.

use super::super::font;
use super::super::scene::{Align, Block, Fill, Item, LEAN, Part, Rgb, Scene, Weight, area};
use super::super::theme;
use super::alerts::Kind;
use super::readout::{Driver, GRAPH, HISTORY, Inside, Presented, Readout};
use super::{Mode, SHOW_CPU, SHOW_GPU, SHOW_GRAPH, SHOW_MEMORY, SHOW_MODES, SHOW_SENSORS, tr};
use crate::branding::{LABEL, PRODUCT_NAME};
use crate::metrics::{BUDGET_60_MS, Limit, is_stutter};

/// From a panel's sides to what it holds.
const PAD: f32 = 26.0;
const ADVANCED: f32 = 468.0;
/// The developer's view has two columns, this wide and this far apart: in one
/// all it says is higher than a 1080p screen. The second has the longest words.
const COLUMNS: [f32; 2] = [436.0, 468.0];
const APART: f32 = 44.0;
/// The corner cut from a panel, lower right: how far across and how far up.
const CUT: [f32; 2] = [24.0, 35.0];

// The type: small print, what a figure is, a row, a bar's line, a figure under
// its name.
const PRINT: f32 = 14.0;
const SMALL: f32 = 15.0;
const ROW: f32 = 16.0;
const BODY: f32 = 18.0;
const FIGURE: f32 = 25.0;

/// The marks of a bar.
const MARKS: usize = 30;

fn gb(bytes: u64) -> f64 {
    bytes as f64 / f64::from(1u32 << 30)
}

/// A size: GB with a decimal from 1 GB on, else MB.
fn size(bytes: u64) -> String {
    if bytes >= 1 << 30 { format!("{:.1} GB", gb(bytes)) } else { format!("{} MB", bytes >> 20) }
}

fn no_data() -> &'static str {
    tr("perf.no_data", "no data")
}

fn said(key: &str, figures: &[&dyn std::fmt::Display]) -> String {
    suspect_core::i18n::own::format(key, figures)
}

/// How wide `text` comes out at the monitor's usual scale, in units.
fn wide(text: &str, size: f32, weight: Weight) -> f32 {
    const USUAL: f32 = 0.75;
    let px = (size * USUAL).round().max(8.0) as u32;
    // Without a system font nothing is drawn: about as wide, then.
    font::rasterize_line(text, px, weight, 0).map_or(text.chars().count() as f32 * size * 0.55, |line| line.width as f32 / USUAL)
}

/// The lines `text` takes over `width` units at that scale, at most `most`.
fn lines(text: &str, size: f32, weight: Weight, width: f32, most: usize) -> usize {
    let (mut count, mut line) = (1, String::new());
    for word in text.split_whitespace() {
        let longer = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
        line = if line.is_empty() || wide(&longer, size, weight) <= width {
            longer
        } else {
            count += 1;
            word.to_owned()
        };
    }
    count.min(most)
}

fn number(text: String, size: f32, colour: Rgb) -> Part {
    Part::Text { text, size, weight: Weight::Display, colour, spacing: 0.0 }
}

fn unit(text: impl Into<String>, size: f32, colour: Rgb) -> Part {
    Part::Text { text: text.into(), size, weight: Weight::Semibold, colour, spacing: 0.0 }
}

/// Small words beside a figure `beside` units high, on the line it stands on.
fn small(text: impl Into<String>, size: f32, colour: Rgb, beside: f32) -> Part {
    Part::Unit { text: text.into(), size, colour, beside }
}

/// The drawing's cursor: the scene, the column it is in (its left side and its
/// width) and how far down it is.
struct Pen {
    s: Scene,
    x: f32,
    w: f32,
    y: f32,
}

impl Pen {
    fn right(&self) -> f32 {
        self.x + self.w
    }

    fn rule(&mut self) {
        self.s.rect(area(self.x, self.y, self.w, 1.0), 0.0, theme::LINE);
    }

    /// A group's name in the logo's green after a slanted stroke, its letters
    /// set apart.
    fn heading(&mut self, name: &str) {
        let y = self.y + 28.0;
        self.s.slant(area(self.x, y - 7.5, 4.0, 15.0), Fill::solid(theme::GREEN));
        let word = |word: &str| Part::Text { text: word.to_owned(), size: SMALL, weight: Weight::Bold, colour: theme::GREEN, spacing: 2.0 };
        self.s.flow(self.x + 15.0, y, Align::Left, 4.0, name.split(' ').map(word).collect());
        self.y = y + 14.0;
    }

    /// A label and its value at the column's two sides. Where both do not fit
    /// the value is cut first, down to two fifths of the column.
    fn row(&mut self, label: &str, value: impl Into<String>, colour: Rgb) {
        let (text, y, room) = (value.into(), self.y + 12.0, self.w - 8.0);
        let max = (room - wide(label, ROW, Weight::Regular)).max(room * 0.4);
        // Most of the space kept between the two goes to the label: at some scales it is a little wider.
        let left = room + 6.0 - wide(&text, ROW, Weight::Semibold).min(max);
        self.s.text_max(self.x, y, label, ROW, Weight::Regular, theme::TEXT, left);
        self.s.items.push(Item::Text { x: self.right(), y, text, size: ROW, weight: Weight::Semibold, colour, align: Align::Right, max });
        self.y += 24.0;
    }

    /// Two rows side by side.
    fn pair(&mut self, cells: [Cell; 2]) {
        let (x, w, y) = (self.x, self.w, self.y);
        self.w = (w - 16.0) / 2.0;
        for (label, value, colour) in cells {
            self.y = y;
            self.row(label, value, colour);
            self.x = x + w - self.w;
        }
        (self.x, self.w) = (x, w);
    }

    /// Small print over the column's width, in the lines it takes.
    fn note(&mut self, text: &str, colour: Rgb, most: usize) {
        const PITCH: f32 = 19.0;
        let lines = lines(text, PRINT, Weight::Regular, self.w, most);
        self.s.paragraph(self.x, self.y + PITCH / 2.0, self.w, PITCH, lines, text, PRINT, colour);
        self.y += PITCH * lines as f32 + 2.0;
    }

    /// A share with its figure and its bar of slanted marks. In a warning's
    /// colour the marks from the warning's `line` on have it too. Without a
    /// share there is no bar, as an empty one would say zero; its place stays.
    fn meter(&mut self, label: &str, value: String, colour: Rgb, share: Option<f32>, line: f32) {
        let y = self.y + 29.0;
        self.s.text(self.x, y, label, BODY, Weight::Regular, theme::TEXT, Align::Left);
        self.s.text(self.right(), y, value, BODY, Weight::Semibold, colour, Align::Right);
        if let Some(share) = share {
            // The mark the line is in is the first to change, together with the figure.
            let first = (line * MARKS as f32).round() - 1.0;
            let limit = if colour == theme::WHITE { 1.0 } else { (first - 0.5) / MARKS as f32 };
            self.s.marks(area(self.x, self.y + 48.0, self.w, 12.0), MARKS, share, theme::GREEN, (limit, colour));
        }
        self.y += 59.0;
    }
}

/// White, amber from `from` on.
fn warn_from(value: f32, from: f32) -> Rgb {
    if value >= from { theme::AMBER } else { theme::WHITE }
}

/// From this share of the budget on the memory's figure is a warning's.
const BUDGET_LINE: f32 = 0.85;

/// The share of the budget in colour: what the memory manager's lines are.
fn budget_colour(share: f32) -> Rgb {
    match share {
        s if s >= 0.95 => theme::RED,
        s if s >= BUDGET_LINE => theme::AMBER,
        _ => theme::WHITE,
    }
}

/// The panel of `r`.
pub(super) fn draw(r: &Readout) -> Scene {
    if r.mode < Mode::Advanced {
        return strip(r);
    }
    let all = r.mode == Mode::Developer;
    let [first, second] = COLUMNS;
    let (w, width) = if all { (first, 2.0 * PAD + first + APART + second) } else { (ADVANCED - 2.0 * PAD, ADVANCED) };
    let mut p = Pen { s: Scene::new(width, 0.0), x: PAD, w, y: 0.0 };
    head(&mut p, r);
    load(&mut p, r);
    generated(&mut p, r);
    if all {
        minute(&mut p, r);
        card(&mut p, r);
    }
    for &alert in &r.alerts {
        warning(&mut p, alert);
    }
    let low = p.y;
    if all {
        (p.x, p.w, p.y) = (PAD + first + APART, second, 0.0);
    }
    brand(&mut p, all);
    if all {
        picture(&mut p, r);
        memory(&mut p, r);
        engine(&mut p, r);
    }
    p.y = p.y.max(low);
    sheet(p)
}

/// What is drawn on its sheet, as high as it came out: a green line at the
/// top, and the corner cut away.
fn sheet(p: Pen) -> Scene {
    // Whole pixels at the usual scale, so that the lower side is sharp.
    let h = ((p.y + PAD) / 4.0).ceil() * 4.0;
    let w = p.s.width;
    let mut s = Scene::new(w, h);
    s.outline = vec![[0.0, 0.0], [w, 0.0], [w, h - CUT[1]], [w - CUT[0], h], [0.0, h]];
    s.shape(vec![[0.0, 0.0], [196.0, 0.0], [192.0, 4.0], [0.0, 4.0]], Fill::solid(theme::GREEN));
    s.items.extend(p.s.items);
    s
}

/// The logo at the right of the column; the developer's view has the name and
/// the version beside it.
fn brand(p: &mut Pen, named: bool) {
    p.s.logo(area(p.right() - 61.0, 28.0, 61.0, 37.4));
    if named {
        p.s.flow(p.x, 46.7, Align::Left, 8.0, vec![number(PRODUCT_NAME.into(), 20.0, theme::WHITE), small(LABEL, SMALL, theme::GREEN, 20.0)]);
        p.y = 88.0;
    }
}

// ---- Compact ----------------------------------------------------------------

/// The strip's height, that of a warning's line under it, and how far those
/// lines reach.
const STRIP: f32 = 52.0;
const LINE: f32 = 28.0;
const LINES_WIDE: f32 = 504.0;

/// One strip: the logo on its green field and the figures, a slanted stroke
/// between each two. A warning has a short line under it.
fn strip(r: &Readout) -> Scene {
    let mut s = Scene::new(0.0, STRIP + LINE * r.alerts.len() as f32);
    s.shape(vec![[0.0, 0.0], [85.0, 0.0], [85.0 - LEAN * STRIP, STRIP], [0.0, STRIP]], Fill::solid(theme::GREEN));
    s.items.push(Item::Logo { area: area(16.0, 12.0, 45.0, 28.0), colour: theme::INK });
    // Where the stroke before the next group stands.
    let mut x = 84.0;
    for (i, (lead, room, parts)) in figures(r).into_iter().enumerate() {
        if i > 0 {
            s.stroke(x, STRIP / 2.0, 23.0, theme::GREEN);
        }
        // The rate's figures are the tall ones.
        let tall = matches!(parts.first(), Some(Part::Text { weight: Weight::Display, .. }));
        s.flow(x + lead, if tall { 23.4 } else { 25.4 }, Align::Left, 4.0, parts);
        x += lead + room;
    }
    let lean = LEAN * STRIP;
    let end = (x + 4.0 + lean).ceil();
    s.width = end;
    s.outline = vec![[0.0, 0.0], [end, 0.0], [end - lean, STRIP]];
    if r.alerts.is_empty() {
        s.outline.push([0.0, STRIP]);
        return s;
    }
    s.width = s.width.max(LINES_WIDE);
    let low = s.height;
    s.outline.extend([[LINES_WIDE, STRIP], [LINES_WIDE - LEAN * (low - STRIP), low], [0.0, low]]);
    for (i, alert) in r.alerts.iter().enumerate() {
        let (top, colour) = (STRIP + LINE * i as f32, alert_colour(*alert));
        s.shape(vec![[0.0, top], [36.0, top], [36.0 - LEAN * LINE, top + LINE], [0.0, top + LINE]], Fill::solid(colour));
        s.text(15.0, top + LINE / 2.0, "!", ROW, Weight::Bold, theme::INK, Align::Center);
        // Up to where the last line's end is cut.
        let max = LINES_WIDE - LEAN * LINE * (i + 1) as f32 - 58.0;
        s.text_max(48.0, top + LINE / 2.0, alert.text().0, SMALL, Weight::Semibold, colour, max);
    }
    s
}

/// The strip's groups of figures: how far each begins after the stroke before
/// it, and its room from there to the stroke after it, that of the longest it
/// gets at any scale, so that a digit more moves nothing beside it. The title's
/// own rate is the large one; generated frames come last, after the name of
/// what makes them.
fn figures(r: &Readout) -> Vec<(f32, f32, Vec<Part>)> {
    const LARGE: f32 = 32.0;
    const VALUE: f32 = 19.0;
    let words = |text: &str| small(text, SMALL, theme::DIM, VALUE);
    let value = |text: String, colour: Rgb| unit(text, VALUE, colour);
    // A dash for what is not known: the words for it are as wide as two figures.
    let none = || value("\u{2014}".to_owned(), theme::DIM);
    let mut groups = match r.rate {
        // From 100 ms on a decimal says nothing.
        Some((fps, ms)) => vec![
            (20.0, 104.0, vec![number(format!("{fps:.0}"), LARGE, theme::WHITE), small("FPS", SMALL, theme::DIM, LARGE)]),
            (20.0, 92.0, vec![value(if ms < 99.95 { format!("{ms:.1}") } else { format!("{ms:.0}") }, theme::WHITE), words("ms")]),
        ],
        None => vec![(20.0, 104.0, vec![value(no_data().to_owned(), theme::DIM)]), (20.0, 92.0, vec![none(), words("ms")])],
    };
    if r.show & SHOW_GPU != 0 {
        let busy = r.second.and_then(|s| s.busy_pct).map_or_else(none, |pct| value(format!("{pct:.0} %"), theme::WHITE));
        groups.push((21.0, 112.0, vec![words("GPU"), busy]));
    }
    if r.show & SHOW_CPU != 0 {
        let busy = r.cpu.map_or_else(none, |(_, pc, _)| value(format!("{pc:.0} %"), warn_from(pc, 90.0)));
        groups.push((21.0, 112.0, vec![words("CPU"), busy]));
    }
    if r.show & SHOW_MEMORY != 0 {
        let mut vram = vec![words("VRAM")];
        match r.vram {
            Some((used, budget)) => {
                let colour = budget_colour(used as f32 / budget.max(1) as f32);
                vram.extend([value(format!("{:.1}", gb(used)), colour), words(&format!("/ {:.1} GB", gb(budget)))]);
            }
            None => vram.push(none()),
        }
        groups.push((28.0, 198.0, vram));
        let ram = if r.ram == 0 { vec![none()] } else { vec![value(format!("{:.1}", gb(r.ram)), theme::WHITE), words("GB")] };
        groups.push((20.0, 128.0, [vec![words("RAM")], ram].concat()));
    }
    if r.presented != Presented::Off {
        let [_, _, (shown, frames, colour), (_, times, bright)] = generation(r.presented);
        // The words' length is the language's.
        groups.push((20.0, 226.0 + wide(shown, SMALL, Weight::Semibold), vec![
            small(generator(r), SMALL, theme::BRIGHT, VALUE),
            Part::Gap(2.0),
            words(shown),
            value(frames, colour),
            value(times, bright),
        ]));
    }
    groups
}

fn alert_colour(alert: Kind) -> Rgb {
    if alert.serious() { theme::RED } else { theme::AMBER }
}

/// A warning on a sheet: its mark, what it is and what to do.
fn warning(p: &mut Pen, alert: Kind) {
    const PITCH: f32 = 20.0;
    let (colour, y) = (alert_colour(alert), p.y + 26.0);
    let (what, to_do) = alert.text();
    p.s.slant(area(p.x + 3.0, y - 9.0, 20.0, 18.0), Fill::solid(colour));
    p.s.text(p.x + 13.0, y, "!", ROW, Weight::Bold, theme::INK, Align::Center);
    let room = p.w - 34.0;
    let lines = lines(&what, ROW, Weight::Semibold, room, 2);
    let words = area(p.x + 34.0, y - PITCH / 2.0, room, PITCH * lines as f32);
    p.s.stack(words, PITCH, vec![Block::Words { text: what, size: ROW, weight: Weight::Semibold, colour, lines }]);
    p.y = words.y + words.h + 1.0;
    p.note(to_do, theme::TEXT, 2);
}

// ---- What the figures are ----------------------------------------------------

/// A count a minute, as short as it can be said: "0", "1.3", "12", "999+".
fn per_minute(v: f64) -> String {
    if v == 0.0 {
        "0".to_owned()
    } else if v < 9.95 {
        format!("{v:.1}")
    } else if v < 999.5 {
        format!("{v:.0}")
    } else {
        "999+".to_owned()
    }
}

/// The hitches of 50 and of 100 ms or more a minute of play, and their
/// colours: a dash while there are too few seconds to say.
fn hitches(r: &Readout) -> [(String, Rgb); 2] {
    let stats = r.stats.as_ref();
    [stats.map(|s| s.hitches_50), stats.map(|s| s.hitches_100)].map(|count| {
        match count.and_then(|n| stats?.per_minute(n)) {
            Some(v) => (per_minute(v), if v > 0.0 { theme::AMBER } else { theme::WHITE }),
            None => ("-".to_owned(), theme::DIM),
        }
    })
}

/// The time 99% of the frames of play do not pass, and its colour: amber
/// past the time of a frame at 30 FPS.
fn p99(r: &Readout) -> (String, Rgb) {
    match r.stats.as_ref() {
        Some(s) => (format!("{:.1} ms", s.p99_ms), warn_from(s.p99_ms as f32, 1000.0 / 30.0 + 0.05)),
        None => ("-".to_owned(), theme::DIM),
    }
}

/// The freezes in play (frames of 500 ms or more between frames of the
/// world) in the last minute's play, and their colour: amber from the first.
fn freezes(r: &Readout) -> (String, Rgb) {
    match r.stats.as_ref() {
        Some(s) => (s.freezes.to_string(), if s.freezes > 0 { theme::AMBER } else { theme::WHITE }),
        None => ("-".to_owned(), theme::DIM),
    }
}

/// A figure's label, its value and the value's colour.
type Cell = (&'static str, String, Rgb);

/// Frame generation's figures: the title's own frames, the generated ones,
/// all those shown (a second each) and shown over the title's. The
/// generated ones are a dash where the generator does not say how many it
/// shows: never a guess.
fn generation(p: Presented) -> [Cell; 4] {
    let labels = [
        tr("perf.fg_real", "Real"),
        tr("perf.fg_generated", "Generated"),
        tr("perf.fg_shown", "On screen"),
        tr("perf.fg_times", "Multiplier"),
    ];
    let colours = [theme::WHITE, theme::BRIGHT, theme::WHITE, theme::BRIGHT];
    let rate = |v: f64| format!("{v:.0}");
    // `None`: not counted yet; `Some(None)`: not counted by the generator.
    let values: [Option<Option<String>>; 4] = match p {
        Presented::On(g) => [
            Some(Some(rate(g.real_fps))),
            Some(g.generated_fps.map(rate)),
            Some(g.shown_fps.map(rate)),
            Some(g.multiplier.map(|m| format!("\u{00D7}{m:.1}"))),
        ],
        Presented::Off | Presented::Waiting => Default::default(),
    };
    std::array::from_fn(|i| match values[i].clone() {
        Some(Some(v)) => (labels[i], v, colours[i]),
        Some(None) => (labels[i], "\u{2014}".to_owned(), theme::DIM),
        None => (labels[i], "-".to_owned(), theme::DIM),
    })
}

/// What generates the frames, in short.
fn generator(r: &Readout) -> &str {
    r.generator.as_deref().unwrap_or_else(|| tr("perf.fg_generic", "Frame generation"))
}

// ---- Advanced ----------------------------------------------------------------

/// The title's rate, large; the last frames' times; how smooth the last minute
/// of play was.
fn head(p: &mut Pen, r: &Readout) {
    match r.rate {
        Some((fps, ms)) => {
            // The rate's type stands lower for its size than the others: as if larger.
            p.s.flow(p.x, 57.4, Align::Left, 9.0, vec![number(format!("{fps:.0}"), 75.0, theme::WHITE), small("FPS", 17.0, theme::DIM, 82.0)]);
            p.s.text(p.right(), 116.0, format!("{ms:.1} ms"), PRINT, Weight::Regular, theme::DIM, Align::Right);
        }
        None => p.s.text(p.x, 74.0, no_data(), 30.0, Weight::Semibold, theme::DIM, Align::Left),
    }
    p.y = 126.0;
    if r.show & SHOW_GRAPH != 0 {
        graph(p, &r.graph, r.mode == Mode::Developer);
    }
    p.y += 8.0;
    p.rule();
    p.y += 13.0;
    let stats = r.stats.as_ref();
    let rate = |v: Option<f64>| v.map_or_else(|| "-".to_owned(), |v| format!("{v:.0}"));
    let (p99, p99_colour) = p99(r);
    cells(p, [
        (tr("perf.average", "Average"), rate(stats.map(|s| s.avg_fps)), theme::WHITE),
        (tr("perf.low1", "1% low"), rate(stats.and_then(|s| s.low1_fps)), theme::WHITE),
        ("P99", p99, p99_colour),
        (
            tr("perf.stutters", "Stutters"),
            stats.map_or_else(|| "-".to_owned(), |s| s.stutters.to_string()),
            if stats.is_some_and(|s| s.stutters > 0) { theme::AMBER } else { theme::WHITE },
        ),
    ]);
    p.y += 16.0;
    p.rule();
}

/// Four figures side by side, each under its label; a unit is smaller.
fn cells(p: &mut Pen, cells: [Cell; 4]) {
    let cell = p.w / 4.0;
    for (i, (label, value, colour)) in cells.into_iter().enumerate() {
        let x = p.x + cell * i as f32;
        p.s.text_max(x, p.y + 14.0, label, SMALL, Weight::Regular, theme::DIM, cell - 6.0);
        let (figure, of) = value.split_once(' ').unwrap_or((&value, ""));
        let mut parts = vec![number(figure.to_owned(), FIGURE, colour)];
        if !of.is_empty() {
            parts.push(small(of, PRINT, theme::DIM, FIGURE));
        }
        p.s.flow(x, p.y + 38.0, Align::Left, 1.0, parts);
    }
    p.y += 54.0;
}

/// The tops the graph goes by, in milliseconds: a few fixed ones, so that it
/// does not breathe with every frame.
const TOPS: [f32; 5] = [40.0, 66.7, 100.0, 200.0, 400.0];

/// The last frames' times as a green line over its own light, with the time of
/// 30 FPS dashed; a stutter has its point. `all`: also 60 FPS and the longest.
/// The names stand under the graph, off the curve.
fn graph(p: &mut Pen, times: &[f32], all: bool) {
    const HIGH: f32 = 70.0;
    let (left, right) = (p.x, p.right());
    let longest = times.iter().copied().fold(0.0f32, f32::max);
    let top = TOPS.into_iter().find(|&t| longest <= t).unwrap_or(longest);
    let base = p.y + HIGH;
    let height = |ms: f32| base - (ms / top).min(1.0) * HIGH;
    let step = p.w / (GRAPH - 1) as f32;
    let x = |i: usize| right - step * (times.len() - 1 - i) as f32;
    let curve: Vec<[f32; 2]> = times.iter().enumerate().map(|(i, &ms)| [x(i), height(ms)]).collect();
    if curve.len() > 1 {
        // Up to the graph's top and back first: the light fades by the graph's
        // height, not by the longest frame's.
        let mut under = vec![[curve[0][0], base], [curve[0][0], p.y]];
        under.extend(&curve);
        under.push([right, base]);
        p.s.shape(under, Fill::falling(theme::GREEN, 0.55, 0.0));
    }
    let marks = [(1000.0 / 30.0, "30 FPS", 4.0), (BUDGET_60_MS, "60 FPS", 1.5)];
    for (i, (ms, name, dash)) in marks.into_iter().take(if all { 2 } else { 1 }).enumerate() {
        dashes(&mut p.s, left, right, height(ms), dash);
        let x = left + 82.0 * i as f32;
        dashes(&mut p.s, x, x + 14.0, base + 11.0, dash);
        p.s.text(x + 18.0, base + 11.0, name, PRINT, Weight::Regular, theme::DIM, Align::Left);
    }
    if curve.len() > 1 {
        p.s.line(curve, 2.0, theme::GREEN);
    }
    let mut sorted = times.to_vec();
    sorted.sort_unstable_by(f32::total_cmp);
    let usual = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
    for (i, &ms) in times.iter().enumerate().filter(|&(_, &ms)| is_stutter(ms, usual)) {
        p.s.rect(area(x(i) - 3.0, height(ms) - 3.0, 6.0, 6.0), 3.0, theme::AMBER);
    }
    if all && longest > 0.0 {
        let text = format!("{} {longest:.1} ms", tr("perf.longest", "Longest"));
        p.s.text(right, base + 11.0, text, PRINT, Weight::Regular, theme::TEXT, Align::Right);
    }
    p.y = base + 16.0;
}

/// A quiet line of dashes at `y`.
fn dashes(s: &mut Scene, from: f32, to: f32, y: f32, dash: f32) {
    let mut x = from;
    while x < to {
        s.slant(area(x, y, dash.min(to - x), 1.0), Fill::veil(theme::WHITE, 0.3));
        x += dash + 5.0;
    }
}

/// The bars: the card, the processors and the card's memory against its
/// budget. The developer's view says more on each line and has the RAM.
fn load(p: &mut Pen, r: &Readout) {
    let all = r.mode == Mode::Developer;
    let nothing = |p: &mut Pen, label: &str| p.meter(label, no_data().to_owned(), theme::DIM, None, 1.0);
    if r.show & SHOW_GPU != 0 {
        match (r.driver, r.second.and_then(|s| Some((s.busy_pct?, s.card_ms()?)))) {
            // The driver's own times of the last second's frames: how much of
            // the time the card was really rendering and a frame's render time
            // (middle and 95th percentile).
            (Driver::Times(t), _) => {
                let load = t.card_load as f32;
                let mut value = format!("{:.0} %", load * 100.0);
                if all {
                    value += &format!("    {:.1} ms   p95 {:.1}", t.card.p50_ms(), t.card.p95_ms());
                }
                p.meter(if all { tr("perf.gpu_driver", "GPU (driver)") } else { "GPU" }, value, theme::WHITE, Some(load), 1.0);
            }
            // The share of the second it was busy (an estimate,
            // [`crate::metrics::last_second`]).
            (_, Some((pct, ms))) => {
                let value = if all { format!("{pct:.0} %    {ms:.1} ms") } else { format!("{pct:.0} %") };
                p.meter("GPU", value, theme::WHITE, Some(pct as f32 / 100.0), 1.0);
            }
            (_, None) => nothing(p, "GPU"),
        }
    }
    if r.show & SHOW_CPU != 0 {
        match r.cpu {
            Some((own, pc, _)) => {
                let value = if all { said("perf.cpu_detail", &[&format_args!("{own:.0}"), &format_args!("{pc:.0}")]) } else { format!("{pc:.0} %") };
                p.meter("CPU", value, warn_from(pc, 90.0), Some(pc / 100.0), 0.9);
            }
            None => nothing(p, "CPU"),
        }
    }
    if r.show & SHOW_MEMORY == 0 {
        return;
    }
    match r.vram {
        Some((used, budget)) => {
            let share = used as f32 / budget.max(1) as f32;
            let value = said("perf.vram_detail", &[&format_args!("{:.1}", gb(used)), &format_args!("{:.1}", gb(budget)), &format_args!("{:.0}", share * 100.0)]);
            p.meter("VRAM", value, budget_colour(share), Some(share), BUDGET_LINE);
        }
        None => nothing(p, "VRAM"),
    }
    if all {
        match r.ram {
            0 => nothing(p, "RAM"),
            ram => {
                let share = Some(pc_ram()).filter(|&pc| pc != 0).map(|pc| ram as f32 / pc as f32);
                p.meter("RAM", format!("{:.1} GB", gb(ram)), theme::WHITE, share, 1.0);
            }
        }
    }
}

/// The PC's memory, which the RAM's bar is a share of; 0: not known.
fn pc_ram() -> u64 {
    static RAM: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *RAM.get_or_init(|| crate::hardware::now().ram)
}

/// Frame generation's figures under the name of what generates.
fn generated(p: &mut Pen, r: &Readout) {
    if r.presented != Presented::Off {
        p.heading(generator(r));
        cells(p, generation(r.presented));
    }
}

// ---- Developer ----------------------------------------------------------------

/// What the four figures above leave out of the last minute, what they were
/// counted over and what is not in them.
fn minute(p: &mut Pen, r: &Readout) {
    p.heading(&tr("menu.group.rate", "Frame rate").to_uppercase());
    let stats = r.stats.as_ref();
    let low = stats.and_then(|s| s.low01_fps).map_or_else(|| "-".to_owned(), |v| format!("{v:.0}"));
    let (frozen, frozen_colour) = freezes(r);
    p.pair([(tr("perf.low01", "0.1% low"), low, theme::WHITE), (tr("perf.freezes", "Freezes \u{2265}500 ms"), frozen, frozen_colour)]);
    let [h50, h100] = hitches(r).map(|(text, colour)| (if text == "-" { text } else { format!("{text}/min") }, colour));
    p.pair([(tr("perf.hitches_50", "Hitches \u{2265}50 ms"), h50.0, h50.1), (tr("perf.hitches_100", "Hitches \u{2265}100 ms"), h100.0, h100.1)]);
    let window = match stats {
        Some(s) => {
            let counted = match r.minute_s < 55.0 {
                true => said("perf.window_short", &[&format_args!("{:.0}", r.minute_s), &s.frames]),
                false => said("perf.window", &[&s.frames]),
            };
            let left_out = said("perf.left_out_s", &[&format_args!("{:.0}", r.left_out_s)]);
            format!("{counted}  \u{00B7}  {left_out}")
        }
        None if r.minute_s > 0.0 => tr("perf.window_no_play", "Nothing counted yet: loading or in a menu.").to_owned(),
        None => tr("perf.window_none", "Waiting for the game's first frames.").to_owned(),
    };
    p.y += 3.0;
    p.s.text_max(p.x, p.y + 9.0, window, PRINT, Weight::Regular, theme::DIM, p.w);
    p.y += 19.0;
    // What the figures leave out, always said: they are of play alone.
    p.note(tr("perf.play_rule", "Not counted: menus (<20 draws), their 500 ms+ loads, 2 s after."), theme::DIM, 2);
}

/// The card: its sensors beside its name, the stages of a frame as its driver
/// times them or why it does not, and the busiest thread that feeds it.
fn card(p: &mut Pen, r: &Readout) {
    let sensors = r.show & SHOW_SENSORS != 0 && r.nvidia;
    let (gpu, cpu) = (r.show & SHOW_GPU != 0, r.show & SHOW_CPU != 0);
    if !(sensors || gpu || cpu) {
        return;
    }
    let y = p.y + 28.0;
    p.heading(&tr("perf.sensors", "Card").to_uppercase());
    if sensors {
        readings(p, r, y);
    }
    if gpu {
        stages(p, r);
    }
    if cpu {
        match r.cpu.and_then(|c| c.2) {
            Some(b) => p.row(tr("perf.busiest", "Busiest thread"), format!("{b:.0} %"), warn_from(b, 90.0)),
            None => p.row(tr("perf.busiest", "Busiest thread"), no_data(), theme::DIM),
        }
    }
    // It comes and goes: last, so that nothing moves with it.
    if let Some(held) = r.sensors.filter(|_| sensors).map(|s| s.held).filter(|held| held.heat || held.power) {
        let why = if held.heat { tr("perf.held.heat", "its temperature") } else { tr("perf.held.power", "its power limit") };
        p.row(tr("perf.held", "Clocks held back by"), why, if held.heat { theme::AMBER } else { theme::WHITE });
    }
}

/// The card's own sensors, only what its driver gives, each in its place at
/// the right of the line `y`.
fn readings(p: &mut Pen, r: &Readout, y: f32) {
    let read = r.sensors.map(|s| {
        let power = match (s.power_w, s.power_limit_w) {
            (Some(w), Some(most)) => Some(format!("{w:.0} / {most:.0} W")),
            (Some(w), None) => Some(format!("{w:.0} W")),
            _ => None,
        };
        [s.temperature_c.map(|c| format!("{c} \u{00B0}C")), power, s.core_mhz.map(|mhz| format!("{mhz} MHz"))]
    });
    let hot = r.sensors.is_some_and(|s| s.held.heat);
    match read.filter(|read| read.iter().any(Option::is_some)) {
        Some(read) => {
            for (text, from_right) in read.into_iter().zip([206.0, 96.0, 0.0]) {
                if let Some(text) = text {
                    let colour = if hot { theme::AMBER } else { theme::WHITE };
                    p.s.text(p.right() - from_right, y, text, ROW, Weight::Semibold, colour, Align::Right);
                }
            }
        }
        None => p.s.text(p.right(), y, no_data(), ROW, Weight::Semibold, theme::DIM, Align::Right),
    }
}

/// The title's simulation, the submission and the present in the driver's
/// times of the last second's frames (Reflex's reports), a dash for what the
/// reports do not have; without them why there are none.
fn stages(p: &mut Pen, r: &Readout) {
    match r.driver {
        Driver::Times(t) => {
            let stages = [
                (0.0, tr("perf.simulation", "Simulation"), t.simulation),
                (166.0, tr("perf.submit", "Submit"), t.submit),
                (304.0, tr("perf.present", "Present"), t.present),
            ];
            for (x, name, spread) in stages {
                let (value, colour) = spread.map_or_else(|| ("\u{2014}".to_owned(), theme::DIM), |s| (format!("{:.1} ms", s.p50_ms()), theme::WHITE));
                let name = Part::Text { text: name.to_owned(), size: SMALL, weight: Weight::Regular, colour: theme::TEXT, spacing: 0.0 };
                p.s.flow(p.x + x, p.y + 12.0, Align::Left, 4.0, vec![name, unit(value, SMALL, colour)]);
            }
            p.y += 24.0;
        }
        Driver::Missing(key) => {
            let why = suspect_core::i18n::own::lookup(key).unwrap_or(key);
            p.note(&format!("{} \u{2014}  {why}", tr("perf.driver_times", "Driver times:")), theme::DIM, 3);
        }
        // Not read (a test), not of this card, or gone stale between the two
        // reads: nothing to say.
        Driver::Unasked => {}
    }
}

/// The picture: its sizes, what runs and what was asked for and does not, the
/// title's own options, and what nobody asked for in one note.
fn picture(p: &mut Pen, r: &Readout) {
    let modes = r.show & SHOW_MODES != 0 && !(r.techs.is_empty() && r.modes.is_empty());
    if r.sizes.is_none() && !modes {
        return;
    }
    p.heading(&tr("menu.cat.image", "Image").to_uppercase());
    if let Some([rw, rh, ow, oh]) = r.sizes {
        p.row(tr("perf.render", "Render"), format!("{rw}x{rh}  \u{2192}  {ow}x{oh}"), theme::WHITE);
    }
    if !modes {
        return;
    }
    let off = techs(p, &r.techs);
    for mode in &r.modes {
        let (name, value) = mode.split_once(": ").unwrap_or((mode, ""));
        p.row(name, value, theme::WHITE);
    }
    if !off.is_empty() {
        p.y += 3.0;
        p.note(&said("running.off", &[&off.join(", ")]), theme::DIM, 3);
    }
}

/// What runs: a line for each technology that runs (green) or was asked for
/// and does not (amber, with why under it). Returns those nobody asked for.
fn techs(p: &mut Pen, techs: &[(crate::running::Which, crate::running::State)]) -> Vec<&'static str> {
    use crate::running::State;
    let mut off = Vec::new();
    for (which, state) in techs {
        match state {
            State::On(words) => p.row(which.name(), words.as_str(), theme::GREEN),
            State::Held(why) => {
                p.row(which.name(), tr("perf.not_running", "Not running"), theme::AMBER);
                p.note(why, theme::AMBER, 3);
            }
            State::Off => off.push(which.name()),
        }
    }
    off
}

/// The card's memory: what holds it, its last two minutes, and what the layer
/// does to stay within the budget.
fn memory(p: &mut Pen, r: &Readout) {
    let Some(i) = r.inside.as_ref().filter(|_| r.show & SHOW_MEMORY != 0) else { return };
    p.heading(&tr("menu.group.memory", "Memory").to_uppercase());
    if let Some((used, budget)) = r.vram {
        if !i.pools.is_empty() {
            pools_bar(p, i, used, budget);
            legend(p, i);
        }
        history(p, &r.history);
    }
    if let Some(target) = i.target {
        p.row(tr("perf.target", "The layer's VRAM target"), size(target), theme::WHITE);
    }
    let zone = if i.zone.1 { i.zone.0.to_owned() } else { said("perf.zone_told", &[&i.zone.0]) };
    p.row(tr("perf.zone", "Memory zone"), zone, theme::WHITE);
    if let Some((used, budget)) = i.streaming {
        p.row(tr("perf.streaming", "Texture streaming"), format!("{} / {}", size(used), size(budget)), theme::WHITE);
    }
    p.row(
        tr("perf.thinned", "Far textures thinned"),
        if i.thinned == 0 { tr("perf.thinned_no", "no").to_owned() } else { said("perf.thinned_level", &[&i.thinned]) },
        if i.thinned == 0 { theme::WHITE } else { theme::AMBER },
    );
    if let Some((used, budget)) = r.shared {
        let colour = if used > budget { theme::RED } else { theme::WHITE };
        p.row(tr("perf.shared", "PC memory lent to the card"), format!("{} / {}", size(used), size(budget)), colour);
    }
}

/// The bar by pools: a pixel apart, so that neighbours never run together.
/// The white stroke is the budget.
fn pools_bar(p: &mut Pen, inside: &Inside, used: u64, budget: u64) {
    const HIGH: f32 = 12.0;
    let (y, scale) = (p.y + 6.0, budget.max(used).max(1) as f32);
    p.s.slant(area(p.x, y, p.w, HIGH), Fill::veil(theme::WHITE, 0.12));
    let mut x = p.x;
    for &(_, bytes, c) in &inside.pools {
        let w = (bytes as f32 / scale * p.w).min(p.right() - x);
        if w >= 2.0 {
            p.s.slant(area(x, y, w - 1.5, HIGH), Fill::solid(c));
            x += w;
        }
    }
    let mark = p.x + (budget as f32 / scale).min(1.0) * p.w - 2.0;
    p.s.slant(area(mark, y - 3.0, 2.0, HIGH + 6.0), Fill::solid(theme::WHITE));
    p.y = y + HIGH + 6.0;
}

fn legend(p: &mut Pen, inside: &Inside) {
    const PITCH: f32 = 20.0;
    /// A pool's size at its longest, at any scale.
    const SIZE: f32 = 70.0;
    let half = (p.w - 14.0) / 2.0;
    for (i, &(name, bytes, c)) in inside.pools.iter().enumerate() {
        let x = p.x + (i % 2) as f32 * (half + 14.0);
        let row = p.y + 11.0 + PITCH * (i / 2) as f32;
        p.s.slant(area(x + 1.0, row - 4.0, 7.0, 9.0), Fill::solid(c));
        p.s.text_max(x + 15.0, row, name, 13.0, Weight::Regular, theme::TEXT, half - 15.0 - SIZE);
        p.s.text(x + half, row, size(bytes), 13.0, Weight::Semibold, theme::TEXT, Align::Right);
    }
    p.y += PITCH * inside.pools.len().div_ceil(2) as f32 + 6.0;
}

/// The memory of the last two minutes, 50 to 100% of the budget; a second
/// with no figure is a gap.
fn history(p: &mut Pen, shares: &[Option<f32>]) {
    const HIGH: f32 = 26.0;
    let (inner, right) = (p.w, p.right());
    let base = p.y + HIGH;
    let height = |share: f32| base - ((share - 0.5) / 0.5).clamp(0.0, 1.0) * HIGH;
    dashes(&mut p.s, p.x, right, height(0.9), 4.0);
    p.s.text(p.x, base + 10.0, tr("perf.history", "2 min, line at 90%"), 13.0, Weight::Regular, theme::DIM, Align::Left);
    let step = inner / (HISTORY - 1) as f32;
    let mut piece: Vec<[f32; 2]> = Vec::new();
    for (i, share) in shares.iter().enumerate() {
        match share {
            Some(v) => piece.push([right - step * (shares.len() - 1 - i) as f32, height(*v)]),
            None => {
                if piece.len() > 1 {
                    p.s.line(std::mem::take(&mut piece), 1.5, theme::BRIGHT);
                }
                piece.clear();
            }
        }
    }
    if piece.len() > 1 {
        p.s.line(piece, 1.5, theme::BRIGHT);
    }
    p.y = base + 20.0;
}

/// What holds the rate back and what the layer does inside.
fn engine(p: &mut Pen, r: &Readout) {
    let Some(i) = &r.inside else { return };
    p.heading(&tr("bench.value.engine", "Engine").to_uppercase());
    if let Some((limit, sure)) = r.limit.filter(|_| r.show & (SHOW_GPU | SHOW_CPU) != 0) {
        let what = match limit {
            Limit::Card => tr("perf.limit.card", "the graphics card"),
            Limit::Thread => tr("perf.limit.thread", "one processor thread"),
            Limit::Capped => tr("perf.limit.capped", "the frame rate limit"),
            Limit::Unclear => tr("perf.limit.unclear", "not clear"),
        };
        let text = match (limit, sure) {
            (Limit::Unclear, _) => what.to_owned(),
            (_, true) => said("perf.limit.probably", &[&what]),
            (_, false) => said("perf.limit.maybe", &[&what]),
        };
        p.row(tr("perf.limit", "Held back by (estimate)"), text, theme::WHITE);
    }
    let of_second = |said: fn(&crate::metrics::Second) -> String| match &r.second {
        Some(s) => (said(s), theme::WHITE),
        None => (no_data().to_owned(), theme::DIM),
    };
    let (prepare, colour) = of_second(|s| format!("{:.1} / {:.1} ms", s.prepare_ms, s.wait_ms));
    p.row(tr("perf.prepare", "Preparing a frame, waiting for the card"), prepare, colour);
    let (copied, colour) = of_second(|s| format!("{:.1} MB / {:.0}", s.copied_mb, s.draws));
    p.row(tr("perf.copied", "Copied, draws a frame"), copied, colour);
    let [ready, making, queued] = i.pipelines;
    p.row(tr("perf.pipelines", "Pipelines ready"), ready.to_string(), theme::WHITE);
    p.row(
        tr("perf.compiling", "Compiling now, queued"),
        format!("{making} / {queued}"),
        if making + queued > 0 { theme::AMBER } else { theme::WHITE },
    );
    if let Some((all, waited)) = i.in_play {
        p.row(tr("perf.in_play", "Made in play, waited for"), format!("{all} / {waited}"), if waited > 0 { theme::AMBER } else { theme::WHITE });
    }
    for (label, value, colour) in &i.warp {
        p.row(label, value.as_str(), *colour);
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::scene::{Area, raster, snapshot};
    use super::super::SHOW_ALL;
    use super::super::readout::tests::simulated;
    use super::*;

    const MODES: [Mode; 3] = [Mode::Compact, Mode::Advanced, Mode::Developer];
    /// What stands for the game behind a panel, as [`snapshot`] has it.
    const GAME: Rgb = [58, 66, 74];

    fn written(name: &str, scene: &Scene, scale: f32) {
        if let Ok(dir) = std::env::var("SUSPECT_UI_SNAPSHOT") {
            let path = std::path::Path::new(&dir).join(format!("f9-{name}-{}.png", suspect_core::i18n::language()));
            std::fs::write(path, snapshot(scene, scale)).unwrap();
        }
    }

    /// `item` moved `dx`, `dy` logical units.
    fn moved(item: &Item, dx: f32, dy: f32) -> Item {
        let shift = |a: Area| area(a.x + dx, a.y + dy, a.w, a.h);
        let mut item = item.clone();
        match &mut item {
            Item::Rect { area, .. } | Item::Border { area, .. } | Item::Slant { area, .. } | Item::Logo { area, .. } | Item::Stack { area, .. } => *area = shift(*area),
            Item::Text { x, y, .. } | Item::Paragraph { x, y, .. } | Item::Flow { x, y, .. } | Item::Glow { x, y, .. } => (*x, *y) = (*x + dx, *y + dy),
            Item::Line { points, .. } | Item::Shape { points, .. } => points.iter_mut().for_each(|p| *p = [p[0] + dx, p[1] + dy]),
        }
        item
    }

    /// The whole output of `width` x `height` pixels with `panel` in its
    /// corner, at the scale the engine draws it at there (96 DPI, F9 at
    /// 100 %, shrunk where it would not fit), over a plain ground for the
    /// game; `None` where it fits at no scale.
    fn on_screen(panel: &Scene, width: u32, height: u32) -> Option<(Scene, f32)> {
        use crate::overlay::suspect::{MONITOR_INSET, monitor_scale};
        let s = monitor_scale(panel, (width, height), 100, 96, height)?;
        let inset = MONITOR_INSET as f32;
        let mut out = Scene::new(width as f32 / s, height as f32 / s);
        out.rect(area(0.0, 0.0, out.width, out.height), 0.0, GAME);
        let ground = Item::Shape { points: panel.outline.clone(), fill: Fill::solid(theme::GROUND) };
        out.items.extend(std::iter::once(&ground).chain(&panel.items).map(|item| moved(item, inset, inset)));
        Some((out, s))
    }

    /// [`simulated`] with every figure as long as it gets and all that can be
    /// wrong at once, on a large card.
    fn widest(mode: Mode) -> Readout {
        use crate::running::State;
        let gb = |v: f64| (v * f64::from(1u32 << 30)) as u64;
        let long = |p50: u64| crate::drivertimes::Spread { p50_us: p50, p95_us: p50 + 9000 };
        let mut r = simulated(mode);
        r.rate = Some((240.0, 1400.0));
        r.presented = Presented::On(crate::metrics::Generation {
            seconds: 1.0,
            real_fps: 240.0,
            shown_fps: Some(960.0),
            generated_fps: Some(720.0),
            multiplier: Some(4.0),
        });
        r.generator = Some("XeSS FG 4x".to_owned());
        r.second = Some(crate::metrics::Second {
            fps: 240.0,
            ms: 120.8,
            prepare_ms: 120.8,
            wait_ms: 118.4,
            busy_pct: Some(100.0),
            copied_mb: 1288.0,
            draws: 12_000.0,
        });
        r.cpu = Some((100.0, 100.0, Some(100.0)));
        if let Driver::Times(t) = &mut r.driver {
            (t.card, t.card_load) = (long(120_800), 1.0);
            (t.simulation, t.submit, t.present) = (Some(long(108_800)), Some(long(108_800)), Some(long(108_800)));
        }
        r.limit = Some((Limit::Thread, true));
        // Every frame a hitch of 50 ms, 1100 a minute, with freezes among them.
        let times: Vec<f32> = std::iter::repeat_n(50.0, 1100).chain(std::iter::repeat_n(600.0, 9)).collect();
        r.stats = crate::metrics::Stats::of(&times);
        (r.minute_s, r.left_out_s) = (48.0, 48.0);
        (r.ram, r.vram, r.shared) = (gb(48.8), Some((gb(23.8), gb(22.8))), Some((gb(28.8), gb(63.8))));
        if let Some(s) = &mut r.sensors {
            (s.temperature_c, s.power_w, s.power_limit_w, s.core_mhz) = (Some(100), Some(588.0), Some(600.0), Some(2880));
            s.held.heat = true;
        }
        r.sizes = Some([2560, 1440, 3840, 2160]);
        for (i, why) in [(0, "running.why.fg_needs_rtx40"), (1, "running.why.rr_missing"), (3, "running.why.reflex_missing")] {
            if let Some(tech) = r.techs.get_mut(i) {
                tech.1 = State::Held(suspect_core::i18n::own::text(why).to_owned());
            }
        }
        if let Some(i) = &mut r.inside {
            (i.target, i.streaming, i.thinned) = (Some(gb(18.8)), Some((gb(18.8), gb(18.8))), 3);
            i.zone = (tr("vram.critical", "stability first"), false);
            (i.pipelines, i.in_play) = ([188_821, 88, 8841], Some((8862, 884)));
        }
        r.alerts = vec![Kind::Budget(100), Kind::Heat, Kind::NoUpscaler("DLSS"), Kind::Shaders(8841)];
        r
    }

    /// The panels with made-up figures; with `SUSPECT_UI_SNAPSHOT` (a folder)
    /// also written there, alone and on a whole 720p and 1080p output. They
    /// fit a 1080p screen at the usual size, and are never wider than a 720p
    /// one.
    #[test]
    fn snapshots_of_the_monitor_fit_the_screen() {
        // The language is the whole process's: only for a run of this test alone.
        if let Ok(language) = std::env::var("SUSPECT_UI_SNAPSHOT_LANGUAGE") {
            suspect_core::i18n::set_language(Some(&language));
        }
        let outputs = |name: &str, scene: &Scene| {
            written(name, scene, 1.0);
            for (width, height, label) in [(1280, 720, "720p"), (1920, 1080, "1080p")] {
                let (whole, s) = on_screen(scene, width, height).unwrap_or_else(|| panic!("{name}: no room at {label}"));
                written(&format!("{name}-{label}"), &whole, s);
            }
        };
        let fits = |name: &str, scene: &Scene| {
            assert!(scene.height * 0.75 + 24.0 <= 1080.0 && scene.width * 0.75 + 24.0 <= 1280.0, "{name}: {} x {}", scene.width, scene.height);
        };
        for mode in MODES {
            for (name, r) in [(format!("{mode:?}"), simulated(mode)), (format!("{mode:?}-widest"), widest(mode))] {
                let (name, scene) = (name.to_lowercase(), draw(&r));
                fits(&name, &scene);
                outputs(&name, &scene);
            }
            let mut plain = simulated(mode);
            (plain.presented, plain.generator, plain.alerts) = (Presented::Off, None, Vec::new());
            outputs(&format!("{mode:?}-no-generation").to_lowercase(), &draw(&plain));
        }
        // The widest the minute's figures get: every frame of 100 ms or more
        // with freezes among them; every frame a freeze, and the slowest P99.
        let mut slow = simulated(Mode::Developer);
        for (name, parts) in [
            ("developer-hitches-all-100", &[(100.0, 560), (600.0, 10)][..]),
            ("developer-freezes-widest", &[(510.0, 118), (499.9, 2)][..]),
        ] {
            let times: Vec<f32> = parts.iter().flat_map(|&(ms, n)| std::iter::repeat_n(ms, n)).collect();
            slow.stats = crate::metrics::Stats::of(&times);
            let scene = draw(&slow);
            fits(name, &scene);
            outputs(name, &scene);
        }
        for mode in MODES {
            let name = |what: &str| format!("{mode:?}-{what}").to_lowercase();
            let empty = Readout { mode, show: SHOW_ALL, nvidia: true, ..Readout::default() };
            written(&name("no-data"), &draw(&empty), 1.0);
            written(&name("other-card"), &draw(&other_card(mode)), 1.0);
        }
        let mut no_times = simulated(Mode::Developer);
        no_times.driver = Driver::Missing("monitor.driver_times_need_reflex");
        outputs("developer-no-driver-times", &draw(&no_times));
        // The player chose DLSS and its files are not there.
        let mut missing = simulated(Mode::Developer);
        missing.sizes = None;
        let words = |key| suspect_core::i18n::own::text(key).replace("{0}", "DLSS");
        missing.techs[0].1 = crate::running::State::Held(words("perf.mode_missing"));
        missing.alerts = vec![Kind::NoUpscaler("DLSS")];
        written("developer-no-upscaler", &draw(&missing), 1.0);
    }

    /// [`simulated`] on a card of another maker, whose driver gives neither
    /// sensors nor frame reports.
    fn other_card(mode: Mode) -> Readout {
        use crate::running::Which::*;
        let mut r = simulated(mode);
        (r.nvidia, r.sensors, r.driver) = (false, None, Driver::Unasked);
        r.techs.retain(|(which, _)| !matches!(which, RayReconstruction | Reflex | NeuralRendering));
        r
    }

    /// On another maker's card the lines only NVIDIA's have are left out, not
    /// filled with "no data".
    #[test]
    fn another_makers_card_has_no_nvidia_lines() {
        for mode in MODES {
            let text = draw(&other_card(mode)).texts();
            for w in ["GPU", "CPU", "VRAM", "93 %"] {
                assert!(text.contains(w), "{mode:?}: {w}: {text}");
            }
            for w in ["\u{00B0}C", "MHz", " W\n", "Clocks held", "Driver times", "GPU (driver)", "Reflex\n", "Ray Reconstruction", "no data"] {
                assert!(!text.contains(w), "{mode:?}: {w}: {text}");
            }
        }
    }

    /// The card's load is not known where neither the fences nor the driver
    /// give it: said so, never as zero, and without an empty bar.
    #[test]
    fn an_unknown_card_load_is_no_data() {
        for mode in MODES {
            let mut r = other_card(mode);
            let known = marks(&draw(&r));
            r.second = r.second.map(|s| crate::metrics::Second { busy_pct: None, ..s });
            let scene = draw(&r);
            let text = scene.texts();
            // The compact size has no room for the words.
            let none = if matches!(mode, Mode::Compact) { "GPU\n\u{2014}" } else { "GPU\nno data" };
            assert!(text.contains(none) && !text.contains("GPU\n0 %"), "{mode:?}: {text}");
            assert_eq!(known - marks(&scene), if mode == Mode::Compact { 0 } else { MARKS }, "{mode:?}");
        }
    }

    /// The marks of all the bars of `scene`, reached or not.
    fn marks(scene: &Scene) -> usize {
        scene.items.iter().filter(|i| matches!(i, Item::Slant { area, .. } if area.h == 12.0 && area.w < 14.0)).count()
    }

    /// One strip whatever it shows. Generated frames are one more group at its
    /// end that moves nothing, and a warning a short line under it.
    #[test]
    fn compact_is_one_strip_and_generated_frames_only_make_it_longer() {
        let mut r = simulated(Mode::Compact);
        let alerts = std::mem::take(&mut r.alerts);
        let longer = draw(&r);
        r.presented = Presented::Off;
        let plain = draw(&r);
        assert_eq!((longer.height, plain.height), (STRIP, STRIP));
        assert!(longer.width > plain.width && longer.items.starts_with(&plain.items), "{} {}", longer.width, plain.width);
        r.alerts = alerts;
        let warned = draw(&r);
        assert!(warned.height == STRIP + 2.0 * LINE && warned.width == plain.width && warned.items.starts_with(&plain.items));
        for alert in &r.alerts {
            let (what, to_do) = alert.text();
            let text = warned.texts();
            assert!(text.contains(&what) && !text.contains(to_do), "what it is, without the help: {text}");
        }
        // With nothing but the rate the lines are longer than the strip.
        r.show = 0;
        let short = draw(&r);
        assert!(short.width == LINES_WIDE && short.outline[1][0] < LINES_WIDE, "{:?}", short.outline);
    }

    /// A slanted stroke stands between each two groups of the strip whatever
    /// the player leaves out.
    #[test]
    fn a_stroke_parts_each_two_figures_of_the_strip() {
        for show in 0..=SHOW_ALL {
            let mut r = simulated(Mode::Compact);
            (r.show, r.alerts) = (show, Vec::new());
            let groups = figures(&r).len();
            let strokes = draw(&r).items.iter().filter(|i| matches!(i, Item::Slant { .. })).count();
            let left = 3 + [SHOW_GPU, SHOW_CPU, SHOW_MEMORY, SHOW_MEMORY].iter().filter(|&g| show & g != 0).count();
            assert_eq!((strokes + 1, groups), (left, left), "{show:06b}");
        }
    }

    /// What makes the panels ours: the logo dark on its green field where the
    /// strip begins and green on the others, one corner cut or the end slanted
    /// (the game is seen there), and no frame.
    #[test]
    fn every_panel_has_the_logo_and_its_cuts_and_no_frame() {
        for mode in MODES {
            let mut r = simulated(mode);
            r.alerts.clear();
            let scene = draw(&r);
            assert!(!scene.items.iter().any(|i| matches!(i, Item::Border { .. })) && scene.veil.is_none(), "{mode:?}");
            let logos: Vec<Rgb> = scene.items.iter().filter_map(|i| if let Item::Logo { colour, .. } = i { Some(*colour) } else { None }).collect();
            assert_eq!(logos, [if mode == Mode::Compact { theme::INK } else { theme::GREEN }], "{mode:?}");
            let picture = raster(&scene, 1.0, Some(80));
            let (w, h) = (picture.width as usize, picture.height as usize);
            let pixels = picture.straight();
            let at = |x: usize, y: usize| pixels[y * w + x];
            assert_eq!((at(w - 1, h - 1)[3], at(w - 3, h - 3)[3]), (0, 0), "{mode:?}: cut");
            let green = [theme::GREEN[0], theme::GREEN[1], theme::GREEN[2], 255];
            assert_eq!(at(2, 2), green, "{mode:?}");
            if mode == Mode::Compact {
                assert_eq!((at(2, h - 2), at(80, 1), at(80, h - 2)[3]), (green, green, 204), "the field ends slanted");
            } else {
                assert_eq!((at(2, h - 2)[3], at(w - 2, 2)[3]), (204, 204), "{mode:?}: the other corners stay");
            }
        }
    }

    /// The compact view names the generator beside the frames on the screen;
    /// the large figure stays the title's own rate.
    #[test]
    fn compact_names_the_generator_and_keeps_the_titles_rate_the_large_one() {
        let r = simulated(Mode::Compact);
        let scene = draw(&r);
        let text = scene.texts();
        assert!(text.contains("41\nFPS\n24.2\nms") && text.contains("DLSS-G 2x\nOn screen\n81\n\u{00D7}2.0"), "{text}");
        let large: Vec<&str> = scene
            .items
            .iter()
            .filter_map(|i| if let Item::Flow { parts, .. } = i { Some(parts) } else { None })
            .flatten()
            .filter_map(|p| if let Part::Text { text, weight: Weight::Display, .. } = p { Some(text.as_str()) } else { None })
            .collect();
        assert_eq!(large, ["41"], "no other figure is as large");
        // A frame of 100 ms or more has no decimal: it keeps to its place.
        let mut slow = r.clone();
        slow.rate = Some((0.7, 1400.0));
        assert!(draw(&slow).texts().contains("1\nFPS\n1400\nms"));
        slow.rate = Some((10.0, 99.96));
        assert!(draw(&slow).texts().contains("10\nFPS\n100\nms"));
        // Neither the minute's statistics nor the driver's times: they are in the larger sizes.
        for w in ["P99", "Hitches", "Freezes", "driver", "preset K"] {
            assert!(!text.contains(w), "{w}: {text}");
        }
    }

    /// How smooth the minute of play was: P99 with the four figures of every
    /// larger size, the hitches a minute and the freezes in the developer's.
    #[test]
    fn hitches_and_freezes_are_counted_and_never_guessed() {
        let r = simulated(Mode::Developer);
        let stats = r.stats.clone().unwrap();
        let text = draw(&r).texts();
        let p99 = format!("P99\n{:.1}\nms", stats.p99_ms);
        let h50 = format!("Hitches \u{2265}50 ms\n{}/min", per_minute(stats.per_minute(stats.hitches_50).unwrap()));
        assert!(text.contains(&p99) && draw(&simulated(Mode::Advanced)).texts().contains(&p99), "{p99}: {text}");
        assert!(text.contains(&h50), "{h50}: {text}");
        // The freeze of the simulated minute, in amber.
        assert_eq!(stats.freezes, 1);
        assert!(text.contains("Freezes \u{2265}500 ms\n1"), "{text}");
        assert_eq!(freezes(&r), ("1".to_owned(), theme::AMBER));
        // With too few seconds to say, a dash: never a guess. A count of
        // freezes needs no minute: none is none.
        let mut short = simulated(Mode::Developer);
        short.stats = crate::metrics::Stats::of(&[16.0; 300]);
        let text = draw(&short).texts();
        assert!(text.contains("\u{2265}50 ms\n-\n") && text.contains("\u{2265}100 ms\n-\n") && text.contains("P99\n16.0"), "{text}");
        assert_eq!(freezes(&short), ("0".to_owned(), theme::WHITE));
        short.stats = None;
        assert_eq!(freezes(&short), ("-".to_owned(), theme::DIM));
        assert!(draw(&short).texts().contains("P99\n-\n"));
    }

    /// A catalog's text, read from its file (the process's language is one
    /// for every test).
    fn catalog_text(language: &str, key: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../locales/suspect/{language}.json"));
        let all = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let start = format!("\n    \"{key}\": \"");
        let from = all.find(&start).unwrap_or_else(|| panic!("{key} is not in {language}.json"));
        let rest = &all[from + start.len()..];
        rest[..rest.find('"').unwrap()].to_owned()
    }

    /// The freezes and the hitches are said in both languages, and so are the
    /// names of the developer's groups, some of them the menu's own.
    #[test]
    fn freezes_hitches_and_groups_have_their_words_in_english_and_spanish() {
        let cases = [
            ("perf.freezes", "Freezes \u{2265}500 ms", "Congelones \u{2265}500 ms"),
            ("perf.hitches_50", "Hitches \u{2265}50 ms", "Parones \u{2265}50 ms"),
            ("perf.hitches_100", "Hitches \u{2265}100 ms", "Parones \u{2265}100 ms"),
            ("menu.group.rate", "Frame rate", "Fotogramas"),
            ("perf.sensors", "Card", "Tarjeta"),
            ("menu.cat.image", "Image", "Imagen"),
            ("menu.group.memory", "Memory", "Memoria"),
            ("bench.value.engine", "Engine", "Motor"),
        ];
        for (key, english, spanish) in cases {
            assert_eq!((catalog_text("en", key), catalog_text("es", key)), (english.to_owned(), spanish.to_owned()), "{key}");
        }
        for language in ["en", "es"] {
            let rule = catalog_text(language, "perf.play_rule");
            assert!(rule.contains("500 ms") && rule.contains("20 draws") && rule.contains("2 s"), "{language}: {rule}");
        }
    }

    #[test]
    fn should_count_a_minute_shortly() {
        assert_eq!([0.0, 0.4, 1.33, 9.96, 12.4, 999.4, 1200.0].map(per_minute), ["0", "0.4", "1.3", "10", "12", "999", "999+"]);
    }

    /// The driver's times where there are, and a dash with why where not
    /// (with the fences' estimate of the card's load in their place).
    #[test]
    fn should_give_the_drivers_times_or_say_why_not() {
        let text = draw(&simulated(Mode::Developer)).texts();
        for w in ["GPU (driver)\n93 %    21.8 ms   p95 24.9", "Simulation\n6.2 ms", "Submit\n9.4 ms", "Present\n0.4 ms"] {
            assert!(text.contains(w), "{w}: {text}");
        }
        for mode in [Mode::Compact, Mode::Advanced] {
            let text = draw(&simulated(mode)).texts();
            assert!(text.contains("GPU\n93 %\n") && !text.contains("driver") && !text.contains("Simulation"), "{mode:?}: the load alone: {text}");
        }
        for key in ["monitor.driver_times_off", "monitor.driver_times_refused", "monitor.driver_times_need_reflex", "monitor.driver_times_waiting"] {
            let mut r = simulated(Mode::Developer);
            r.driver = Driver::Missing(key);
            let text = draw(&r).texts();
            let why = suspect_core::i18n::own::lookup(key).unwrap_or_else(|| panic!("{key} is not in the catalog"));
            assert!(text.contains(&format!("Driver times: \u{2014}  {why}")), "{key}: {text}");
            assert!(text.contains("93 %    22.5 ms") && !text.contains("Simulation"), "the estimate stands in: {text}");
        }
        let mut r = simulated(Mode::Developer);
        r.driver = Driver::Times(crate::drivertimes::DriverTimes { simulation: None, ..Default::default() });
        let text = draw(&r).texts();
        assert!(text.contains("Simulation\n\u{2014}"), "a stage the reports lack is a dash: {text}");
    }

    /// The statistics say they are of play, and what they leave out.
    #[test]
    fn should_say_what_the_statistics_leave_out() {
        let text = draw(&simulated(Mode::Developer)).texts();
        let words = ["P99", "Hitches \u{2265}50 ms", "Hitches \u{2265}100 ms", "/min", "frames  \u{00B7}  6 s left out", "Freezes \u{2265}500 ms\n1"];
        for w in words.into_iter().chain(["500 ms", "20 draws", "2 s after"]) {
            assert!(text.contains(w), "{w}: {text}");
        }
        let mut r = simulated(Mode::Developer);
        (r.stats, r.left_out_s) = (None, r.minute_s);
        assert!(draw(&r).texts().contains("loading or in a menu"));
    }

    /// A figure's length moves nothing: every text but the changed ones stays,
    /// and so do the strokes, the rules and the panel's own size.
    #[test]
    fn should_not_move_as_the_figures_change() {
        use super::super::super::scene::Item;
        let places = |r: &Readout| -> Vec<(i32, i32)> {
            let scene = draw(r);
            let mut all: Vec<_> = scene
                .items
                .iter()
                .filter_map(|i| match i {
                    Item::Text { x, y, .. } | Item::Flow { x, y, .. } | Item::Paragraph { x, y, .. } => Some((x.round() as i32, y.round() as i32)),
                    // The marks and the rules; the pools' pieces are figures themselves.
                    Item::Slant { area, .. } if area.w < 14.0 && area.h != 18.0 => Some((area.x.round() as i32, area.y.round() as i32)),
                    Item::Rect { area, radius: 0.0, .. } => Some((area.x.round() as i32, area.y.round() as i32)),
                    _ => None,
                })
                .collect();
            all.push((scene.width.round() as i32, scene.height.round() as i32));
            all.sort_unstable();
            all
        };
        for mode in MODES {
            let mut a = simulated(mode);
            // The bar by pools has a piece for each pool, as long as it is.
            if let Some(i) = &mut a.inside {
                i.pools.clear();
            }
            let mut b = a.clone();
            b.rate = Some((240.0, 4.2));
            b.cpu = Some((100.0, 100.0, Some(100.0)));
            b.vram = Some((1 << 30, 12 << 30));
            assert_eq!(places(&a), places(&b), "{mode:?}");
            let mut w = widest(mode);
            (w.graph, w.techs, w.alerts, w.sensors, w.inside) = (a.graph.clone(), a.techs.clone(), a.alerts.clone(), a.sensors, a.inside.clone());
            assert_eq!(places(&a), places(&w), "{mode:?}: with the longest figures");
        }
    }

    #[test]
    fn should_say_no_data_and_never_zero() {
        for mode in MODES {
            let scene = draw(&Readout { mode, show: SHOW_ALL, ..Readout::default() });
            let text = scene.texts();
            assert!(text.contains("no data"), "{text}");
            // The graph's own marks are no rates.
            let text = text.replace("30 FPS", "").replace("60 FPS", "");
            assert!(!text.contains("0 FPS") && !text.contains("0 \u{00B0}C") && !text.contains("0 %") && !format!("\n{text}\n").contains("\n0\n"), "{text}");
            assert_eq!(marks(&scene), 0, "{mode:?}: an empty bar would say zero");
        }
    }

    /// The title's frames and the generated ones apart, with what they make
    /// together, counted over one second; a dash, never a guess, where the
    /// generator does not say how many it shows.
    #[test]
    fn should_part_the_real_frames_from_the_generated() {
        for mode in [Mode::Advanced, Mode::Developer] {
            let text = draw(&simulated(mode)).texts();
            assert!(["DLSS-G\n2x\nReal\n41", "Generated\n40", "On screen\n81", "\u{00D7}2.0"].iter().all(|w| text.contains(w)), "{mode:?}: {text}");
        }
        // The compact view: the title's (its large figure) and those on the
        // screen (the generated are the difference).
        let text = draw(&simulated(Mode::Compact)).texts();
        assert!(["41\nFPS", "On screen\n81", "\u{00D7}2.0"].iter().all(|w| text.contains(w)), "{text}");
        let uncounted = Presented::On(crate::metrics::Generation {
            seconds: 1.0,
            real_fps: 60.0,
            shown_fps: None,
            generated_fps: None,
            multiplier: None,
        });
        for (mode, dashes) in [(Mode::Advanced, 3), (Mode::Compact, 2)] {
            let mut r = simulated(mode);
            (r.presented, r.rate) = (uncounted, Some((60.0, 16.7)));
            let text = draw(&r).texts();
            assert!(text.contains("60") && text.matches('\u{2014}').count() == dashes && !text.contains('\u{00D7}'), "{mode:?}: {text}");
        }
        assert!(generation(Presented::Waiting).iter().all(|cell| cell.1 == "-"), "nothing counted yet is no zero");
    }

    /// What runs is said apart from what was asked for and does not run (with
    /// why), and what nobody asked for goes in one line.
    #[test]
    fn should_say_what_runs_and_why_the_rest_does_not() {
        let text = draw(&simulated(Mode::Developer)).texts();
        for w in [
            "DLSS Balanced  \u{00B7}  preset K",
            "Ray Reconstruction\nNot running\nWaiting for the scene",
            "Off: Reflex 2 Frame Warp, Neural Rendering (DLSS 5), HDR10",
            "Ray tracing preset\nFull",
            "Textures\nGame's own",
        ] {
            assert!(text.contains(w), "{w}: {text}");
        }
        for mode in [Mode::Compact, Mode::Advanced] {
            assert!(!draw(&simulated(mode)).texts().contains("preset K"), "{mode:?} has no room for them");
        }
    }

    /// The advanced view is short; all it does not say is in the developer's.
    #[test]
    fn the_developers_view_says_all_the_advanced_one_leaves_out() {
        let (advanced, developer) = (draw(&simulated(Mode::Advanced)).texts(), draw(&simulated(Mode::Developer)).texts());
        for w in ["Average", "1% low", "P99", "Stutters", "GPU", "CPU", "VRAM", "30 FPS", "24.2 ms"] {
            assert!(advanced.contains(w) && developer.contains(w), "{w}: {advanced}\n\n{developer}");
        }
        for w in [
            // The graph's, the bars'.
            PRODUCT_NAME, LABEL, "60 FPS", "Longest 61.0 ms", "game 41 %   PC 55 %", "RAM\n9.2 GB",
            // The minute.
            "FRAME\nRATE", "0.1% low", "Hitches", "Freezes", "Last 60 s, ", "Not counted",
            // The card.
            "CARD", "71 \u{00B0}C", "204 / 220 W", "1890 MHz", "Simulation", "Busiest thread\n88 %",
            "Clocks held back by\nits power limit",
            // The picture.
            "IMAGE", "Render\n1114x626  \u{2192}  1920x1080", "Not running", "Off: ", "Textures",
            // The memory.
            "MEMORY", "streamed textures", "2 min, line at 90%", "The layer's VRAM target\n6.2 GB", "Memory zone\ngiving memory back",
            "Texture streaming\n1.9 GB / 2.4 GB", "Far textures thinned\nlevel 1", "PC memory lent to the card\n409 MB / 7.9 GB",
            // The engine.
            "ENGINE", "Held back by (estimate)\nperhaps the graphics card", "Preparing a frame, waiting for the card\n9.8 / 6.1 ms", "Copied, draws a frame\n12.0 MB / 6120", "Pipelines ready\n4821",
            "Compiling now, queued\n3 / 41", "Made in play, waited for\n62 / 4", "Reflex 2 Frame Warp\non", "Input age\n21.6 ms", "Picture turned by\n1.4\u{00B0}",
        ] {
            assert!(developer.contains(w) && !advanced.contains(w), "{w}: {advanced}\n\n{developer}");
        }
    }

    #[test]
    fn should_leave_out_the_groups_the_player_turned_off() {
        let cases: [(Mode, &[&str]); 3] = [
            (Mode::Compact, &["GPU", "CPU", "VRAM", "RAM\n"]),
            (Mode::Advanced, &["GPU", "CPU", "VRAM", "30 FPS"]),
            (Mode::Developer, &["GPU", "CPU", "VRAM", "RAM\n", "Held back", "CARD", "\u{00B0}C", "MEMORY", "DLSS Balanced", "Textures", "30 FPS", "60 FPS"]),
        ];
        for (mode, words) in cases {
            let mut r = simulated(mode);
            let text = draw(&r).texts();
            assert!(words.iter().all(|w| text.contains(w)), "{mode:?}: {text}");
            r.show = 0;
            r.alerts.clear();
            let text = draw(&r).texts();
            assert!(words.iter().all(|w| !text.contains(w)), "{mode:?}: {text}");
            assert!(text.contains("41\nFPS") && text.contains("24.2"), "the rate always stays: {text}");
        }
        // Each by itself.
        let without = |group: u32| {
            let mut r = simulated(Mode::Developer);
            (r.show, r.alerts) = (SHOW_ALL & !group, Vec::new());
            draw(&r).texts()
        };
        for (group, gone, stays) in [
            (SHOW_GPU, "GPU (driver)", "CPU"),
            (SHOW_CPU, "Busiest thread", "GPU (driver)"),
            (SHOW_MEMORY, "Texture streaming", "71 \u{00B0}C"),
            (SHOW_SENSORS, "71 \u{00B0}C", "Busiest thread"),
            (SHOW_GRAPH, "Longest", "24.2 ms"),
            (SHOW_MODES, "Not running", "Render"),
        ] {
            let text = without(group);
            assert!(!text.contains(gone) && text.contains(stays), "{group}: {text}");
        }
    }

    /// The colour of the text `words` in `scene`.
    fn colour_of(scene: &Scene, words: &str) -> Option<Rgb> {
        scene.items.iter().find_map(|i| match i {
            Item::Text { text, colour, .. } if text == words => Some(*colour),
            Item::Flow { parts, .. } => parts.iter().find_map(|p| match p {
                Part::Text { text, colour, .. } | Part::Unit { text, colour, .. } if text == words => Some(*colour),
                _ => None,
            }),
            _ => None,
        })
    }

    /// The marks past a warning's line take its colour together with the
    /// figure: never before it, never after.
    #[test]
    fn the_marks_and_the_figure_warn_together() {
        let mut r = other_card(Mode::Advanced);
        (r.alerts, r.presented, r.graph) = (Vec::new(), Presented::Off, Vec::new());
        r.show = SHOW_CPU | SHOW_MEMORY;
        let marked = |scene: &Scene, colour: Rgb| {
            scene.items.iter().filter(|i| matches!(i, Item::Slant { fill, .. } if *fill == Fill::solid(colour))).count()
        };
        for tenths in 800..=1000u64 {
            let pct = tenths as f32 / 10.0;
            (r.cpu, r.vram) = (Some((10.0, pct, None)), Some((1 << 30, 4 << 30)));
            let scene = draw(&r);
            let warned = colour_of(&scene, &format!("{pct:.0} %")) == Some(theme::AMBER);
            assert_eq!((pct >= 90.0, pct >= 90.0), (warned, marked(&scene, theme::AMBER) > 0), "CPU at {pct} %");
            let used = tenths << 23;
            (r.cpu, r.vram) = (Some((10.0, 50.0, None)), Some((used, 1000 << 23)));
            let scene = draw(&r);
            let value = said("perf.vram_detail", &[&format_args!("{:.1}", gb(used)), &"7.8", &format_args!("{pct:.0}")]);
            let colour = colour_of(&scene, &value).unwrap_or_else(|| panic!("{value}: {}", scene.texts()));
            let expected = if pct >= 95.0 { theme::RED } else if pct >= 85.0 { theme::AMBER } else { theme::WHITE };
            assert_eq!(colour, expected, "VRAM at {pct} %");
            for warning in [theme::AMBER, theme::RED] {
                assert_eq!(marked(&scene, warning) > 0, colour == warning, "VRAM at {pct} %");
            }
        }
    }

    /// A text as the raster lays it out at `s` pixels to a unit: its ink's
    /// left, top, right and bottom, and whether it is cut.
    struct Inked {
        words: String,
        ink: [f32; 4],
        cut: bool,
    }

    fn inked(scene: &Scene, s: f32) -> Vec<Inked> {
        let mask = |text: &str, size: f32, weight: Weight, spacing: f32| {
            font::rasterize_line(text, (size * s).round().max(8.0) as u32, weight, (spacing * s).round() as i32).expect("a system font")
        };
        // The ink of `m`, its left side at `left`, its middle at `y`, no wider than `most` (0: as it is).
        let ink = |m: &font::Mask, left: f32, y: f32, most: f32| {
            let top = (y * s - m.height as f32 / 2.0).round();
            let mut b = [f32::MAX, f32::MAX, 0.0f32, 0.0f32];
            for (i, _) in m.alpha.iter().enumerate().filter(|(_, a)| **a > 40) {
                let (x, y) = ((i as u32 % m.width) as f32, (i as u32 / m.width) as f32);
                b = [b[0].min(x), b[1].min(y), b[2].max(x + 1.0), b[3].max(y + 1.0)];
            }
            let right = if most > 0.0 { b[2].min(most) } else { b[2] };
            [left.round() + b[0], top + b[1], left.round() + right, top + b[3]]
        };
        let anchor = |x: f32, width: f32, align: Align| match align {
            Align::Left => x * s,
            Align::Center => x * s - width / 2.0,
            Align::Right => x * s - width,
        };
        // Words wrapped from `(x, y)` on, the first line's middle, over `width`.
        let wrapped = |all: &mut Vec<Inked>, [x, y, width, pitch]: [f32; 4], text: &str, size: f32, weight: Weight, lines: usize| {
            let mut wrapped = vec![String::new()];
            for word in text.split_whitespace() {
                let line = wrapped.last_mut().unwrap();
                if line.is_empty() {
                    *line = word.to_owned();
                } else if mask(&format!("{line} {word}"), size, weight, 0.0).width as f32 <= width * s {
                    *line = format!("{line} {word}");
                } else {
                    wrapped.push(word.to_owned());
                }
            }
            let cut = wrapped.len() > lines;
            for (i, line) in wrapped.into_iter().take(lines).enumerate() {
                let m = mask(&line, size, weight, 0.0);
                all.push(Inked { ink: ink(&m, x * s, y + pitch * i as f32, 0.0), words: line, cut });
            }
        };
        let mut all = Vec::new();
        for item in &scene.items {
            match item {
                Item::Text { x, y, text, size, weight, align, max, .. } => {
                    let (m, most) = (mask(text, *size, *weight, 0.0), max * s);
                    let cut = most > 0.0 && m.width as f32 > most;
                    let left = anchor(*x, if cut { most } else { m.width as f32 }, *align);
                    all.push(Inked { words: text.clone(), ink: ink(&m, left, *y, most), cut });
                }
                Item::Paragraph { x, y, width, pitch, lines, text, size, .. } => {
                    wrapped(&mut all, [*x, *y, *width, *pitch], text, *size, Weight::Regular, *lines);
                }
                Item::Stack { area, pitch, blocks } => {
                    let [Block::Words { text, size, weight, lines, .. }] = blocks.as_slice() else { panic!("not on the monitor: {blocks:?}") };
                    wrapped(&mut all, [area.x, area.y + pitch / 2.0, area.w, *pitch], text, *size, *weight, *lines);
                }
                Item::Flow { x, y, align, gap, parts } => {
                    assert_eq!(*align, Align::Left, "the only flows of the monitor");
                    let mut at = x * s;
                    for part in parts {
                        let (text, y, m) = match part {
                            Part::Text { text, size, weight, spacing, .. } => (text, *y, mask(text, *size, *weight, *spacing)),
                            Part::Unit { text, size, beside, .. } => (text, y + (beside - size) * 0.35, mask(text, *size, Weight::Semibold, 0.0)),
                            Part::Gap(g) => {
                                at += (g + gap) * s;
                                continue;
                            }
                            other => panic!("not on the monitor: {other:?}"),
                        };
                        all.push(Inked { words: text.clone(), ink: ink(&m, at, y, 0.0), cut: false });
                        at += m.width as f32 + gap * s;
                    }
                }
                _ => {}
            }
        }
        all
    }

    /// Whether `(x, y)` is inside the closed line through `points`.
    fn inside(points: &[[f32; 2]], x: f32, y: f32) -> bool {
        let mut inside = false;
        for (i, &[x0, y0]) in points.iter().enumerate() {
            let [x1, y1] = points[(i + 1) % points.len()];
            if (y0 <= y) != (y1 <= y) && x < x0 + (y - y0) / (y1 - y0) * (x1 - x0) {
                inside = !inside;
            }
        }
        inside
    }

    /// In both languages, at every scale and with the longest figures: no text
    /// runs into another or over a stroke of the strip, and none leaves the
    /// panel. At the usual scale none is cut either.
    #[test]
    #[cfg(windows)]
    fn no_text_runs_into_another_in_either_language() {
        // The language is the whole process's.
        if crate::overlay::ingame::tests::run_in_child_of("overlay::suspect::perf::panel::tests", "no_text_runs_into_another_in_either_language") {
            return;
        }
        let mut wrong = Vec::new();
        for language in ["en", "es"] {
            suspect_core::i18n::set_language(Some(language));
            for mode in MODES {
                let mut no_times = widest(mode);
                no_times.driver = Driver::Missing("monitor.driver_times_need_reflex");
                let empty = Readout { mode, show: SHOW_ALL, nvidia: true, ..Readout::default() };
                let waiting = Readout { presented: Presented::Waiting, ..simulated(mode) };
                for (name, r) in [("usual", simulated(mode)), ("widest", widest(mode)), ("no driver times", no_times), ("empty", empty), ("waiting", waiting)] {
                    let scene = draw(&r);
                    for s in [0.5, 0.5625, 0.625, 0.75, 0.875, 1.0, 1.125, 1.25, 1.5, 2.0] {
                        let place = format!("{language} {mode:?} {name} at {s}");
                        let texts = inked(&scene, s);
                        for (i, a) in texts.iter().enumerate() {
                            if a.cut && s == 0.75 {
                                wrong.push(format!("{place}: cut: {:?}", a.words));
                            }
                            let [l, t, r, b] = a.ink;
                            let outline: Vec<_> = scene.outline.iter().map(|p| [p[0] * s, p[1] * s]).collect();
                            if ![(l, t), (r, t), (l, b), (r, b)].iter().all(|&(x, y)| inside(&outline, x, y)) {
                                wrong.push(format!("{place}: outside: {:?} {:?}", a.words, a.ink));
                            }
                            for o in &texts[i + 1..] {
                                if l < o.ink[2] && o.ink[0] < r && t < o.ink[3] && o.ink[1] < b {
                                    wrong.push(format!("{place}: {:?} {:?} over {:?} {:?}", a.words, a.ink, o.words, o.ink));
                                }
                            }
                            for item in scene.items.iter().filter(|_| mode == Mode::Compact) {
                                let Item::Slant { area: stroke, .. } = item else { continue };
                                // How far the stroke's middle leans where the text stands.
                                let leaning = |y: f32| (stroke.x + stroke.w / 2.0 + LEAN * (stroke.y + stroke.h / 2.0 - y / s)) * s;
                                if l < leaning(t) + s && leaning(b) - s < r && t < (stroke.y + stroke.h) * s && stroke.y * s < b {
                                    wrong.push(format!("{place}: {:?} {:?} over a stroke at {}", a.words, a.ink, stroke.x * s));
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} places:\n{}", wrong.len(), wrong.join("\n"));
    }
}
