//! How the menu looks: a drawer down the left side of the picture, its right side cut on a slant as the logo is. The
//! categories are at its left and the rows beside them; under the rows is what the selected one does, then the
//! actions and the keys. Tables of figures (this PC, a result, two of them compared) go on a card beside the drawer.
//!
//! Everything is in the scene's logical units, the ones the mouse is tested against too.

use suspect_gpu::branding::{EDITION, LABEL};
use suspect_gpu::overlay::suspect::scene::{Align, Area, Block, Fill, Item, Part, Rgb, Scene, Veil, Weight, area};
use suspect_gpu::overlay::suspect::theme;

use super::words::t;

/// The drawer goes from the picture's top to its bottom and is this wide at each of them.
const HEIGHT: f32 = 1080.0;
const WIDTH: [f32; 2] = [950.0, 790.0];

/// The logo, the names beside it and the live figures end above this.
#[cfg(test)]
const HEADER: f32 = 104.0;
/// Where the wordmark starts: right of the logo.
const WORDMARK_X: f32 = 130.0;

/// The side bar's width.
const SIDE: f32 = 236.0;
const CATEGORY_AT: f32 = 122.0;
const CATEGORY_PITCH: f32 = 48.0;

/// Where the rows' words start and their values end.
const LEFT: f32 = 272.0;
const RIGHT: f32 = 784.0;
/// The field a row takes the mouse on, across.
const ROW: [f32; 2] = [250.0, 800.0];
/// The room for the rows and the headings between them, down.
const ROWS: [f32; 2] = [198.0, 776.0];
const PITCH: f32 = 44.0;
const HEAD: f32 = 34.0;
/// A heading at the top of the list needs no room over it.
const FIRST_HEAD: f32 = 24.0;

/// The field of the value that is selected, and how much of each end is its arrow.
const FIELD: [f32; 2] = [556.0, 788.0];
const ARROW: f32 = 40.0;
/// Where the field starts instead for a value too long for it.
const LONG_FIELD: f32 = 486.0;
/// What each arrow's glyph takes of the field: less than what is clicked for it.
const GLYPH: f32 = 32.0;
/// A level's track and its button back to the default.
pub(super) const TRACK: [f32; 2] = [546.0, 676.0];
pub(super) const RESET: [f32; 2] = [506.0, 534.0];
/// Where a switch and something to press start.
const SWITCH: f32 = 742.0;
const BUTTON: f32 = 616.0;

/// What the selected row does, down.
const HELP: [f32; 2] = [788.0, 934.0];
/// The actions, what just happened and the keys.
const ACTIONS: f32 = 942.0;
const NOTE: f32 = 994.0;
const KEYS: f32 = 1021.0;

/// The card beside the drawer: how far from it, how wide and where it starts; and the scene's width with one.
const CARD_GAP: f32 = 28.0;
const CARD: f32 = 362.0;
const CARD_AT: f32 = 122.0;
const WITH_CARD: f32 = 1322.0;

/// The drawer's right side at `y`.
fn edge(y: f32) -> f32 {
    WIDTH[0] + (WIDTH[1] - WIDTH[0]) * y / HEIGHT
}

/// A tag's words and their colour: only for what stands out of the usual.
pub(super) type Tag = (&'static str, Rgb);

/// How a row's value is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) enum Control {
    #[default]
    Words,
    /// A switch.
    Switch(bool),
    /// Where the value is among its choices, 0 to 1 (marks beside the words).
    Share(f32),
    /// A level the mouse drags.
    Level(f32),
    /// Something to press.
    Button,
}

#[derive(Default)]
pub(super) struct RowView {
    pub label: String,
    /// The group's name, over the row that starts it and over the first one shown.
    pub group: Option<&'static str>,
    pub value: String,
    pub control: Control,
    pub tag: Option<Tag>,
    /// The value can be stepped with the arrows.
    pub arrows: bool,
    /// The value is being chosen.
    pub editing: bool,
    /// Chosen but not applied.
    pub staged: bool,
    /// The value is fixed, not used now, or nobody chose it.
    pub quiet: bool,
}

/// A name, its value and the value's colour.
pub(super) type Fact = (String, String, Rgb);

/// A line of a comparison: a name, the two values, the change and its colour.
pub(super) type Pair = (String, String, String, String, Rgb);

/// What is said of the selected row.
#[derive(Default)]
pub(super) struct Help {
    pub name: String,
    pub about: String,
    /// The facts, or the pairs, are a table on the card beside the drawer, with the status under them.
    pub card: bool,
    /// Two results side by side, below a line with their names.
    pub pairs: Vec<Pair>,
    pub facts: Vec<Fact>,
    /// When a change applies; what it needs or why it is fixed.
    pub effect: Option<(String, Rgb)>,
    pub status: Option<(String, Rgb)>,
    /// Why the row does nothing as it stands, or cannot on this PC.
    pub reason: Option<(String, Rgb)>,
}

pub(super) struct Action {
    pub text: &'static str,
    pub usable: bool,
    pub main: bool,
}

/// A question over the menu.
pub(super) struct DialogView {
    pub title: String,
    pub about: String,
    pub buttons: Vec<&'static str>,
    pub at: usize,
}

#[derive(Default)]
pub(super) struct View {
    /// The last second as measured: what it is, its value, its colour.
    pub live: Vec<(&'static str, String, Rgb)>,
    /// The frame's way this run: upscaler, output size.
    pub chain: Vec<(String, Rgb)>,
    /// "Restart needed", while a saved choice waits for one.
    pub pending: Option<String>,
    /// The categories: glyph, name, and whether it is the shown one.
    pub categories: Vec<(char, &'static str, bool)>,
    pub title: &'static str,
    pub about_title: &'static str,
    pub rows: Vec<RowView>,
    /// The first row shown, the selected one (`None`: an action is) and how
    /// many there are.
    pub first: usize,
    pub selected: Option<usize>,
    pub total: usize,
    pub help: Help,
    pub actions: Vec<Action>,
    pub action: Option<usize>,
    /// What just happened, under the actions.
    pub note: Option<String>,
    /// Key or button, and what it does.
    pub hints: Vec<(&'static str, &'static str)>,
    pub dialog: Option<DialogView>,
}

/// What of a row was clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Spot {
    Previous,
    Next,
    /// A level's button back to its default.
    Reset,
    Body,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hit {
    Close,
    /// The nth category shown.
    Category(usize),
    /// The nth row shown.
    Row(usize, Spot),
    /// The nth action under the rows.
    Action(usize),
    /// The nth button of the question.
    Button(usize),
}

/// What the panel shows, as far as it says where things are: the drawing and the mouse go by the same.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Shown {
    pub categories: usize,
    pub rows: usize,
    /// The question's buttons; with any, nothing else is there to click.
    pub buttons: usize,
    /// The rows with a heading over them, a bit each from the first shown.
    pub heads: u32,
    /// The rows that are a level, a bit each: they have a track in place of arrows.
    pub levels: u32,
    /// The rows whose value is stepped with the arrows, a bit each, and those of them whose value is a long one.
    pub arrows: u32,
    pub long: u32,
    /// How many letters each action has: they share their room by it.
    pub actions: [u8; 4],
}

impl Shown {
    pub(super) fn letters(actions: &[Action]) -> [u8; 4] {
        std::array::from_fn(|i| actions.get(i).map_or(0, |action| u8::try_from(action.text.chars().count()).unwrap_or(u8::MAX).max(1)))
    }
}

fn inside(a: Area, [x, y]: [f32; 2]) -> bool {
    x >= a.x && x < a.x + a.w && y >= a.y && y < a.y + a.h
}

const fn close() -> Area {
    area(888.0, 34.0, 32.0, 32.0)
}

fn category(i: usize) -> Area {
    area(0.0, CATEGORY_AT + CATEGORY_PITCH * i as f32, SIDE, CATEGORY_PITCH)
}

/// Row `slot` of those shown, below its own heading if it has one.
fn row_area(slot: usize, heads: u32) -> Area {
    let head = |i: usize| if heads >> i & 1 == 0 { 0.0 } else if i == 0 { FIRST_HEAD } else { HEAD };
    let y = ROWS[0] + PITCH * slot as f32 + (0..=slot).map(head).sum::<f32>();
    area(ROW[0], y, ROW[1] - ROW[0], PITCH)
}

/// The rows there is room for, so that the one `at` is among them: the first, from `top` on or as near to it as can
/// be, and how many. `starts` says which rows start a group.
pub(super) fn window(starts: &[bool], top: usize, at: usize) -> (usize, usize) {
    let fitting = |first: usize| {
        let mut room = ROWS[1] - ROWS[0] - if starts[..=first].contains(&true) { FIRST_HEAD } else { 0.0 };
        let taken = |i: usize| PITCH + if i > first && starts[i] { HEAD } else { 0.0 };
        (first..starts.len())
            .take_while(|&i| {
                room -= taken(i);
                room >= 0.0
            })
            .count()
    };
    if starts.is_empty() {
        return (0, 0);
    }
    let at = at.min(starts.len() - 1);
    let mut first = top.min(at);
    while first + fitting(first) <= at {
        first += 1;
    }
    // The end of a list that became shorter goes down to the end of the room.
    while first > 0 && first - 1 + fitting(first - 1) == starts.len() {
        first -= 1;
    }
    (first, fitting(first))
}

/// Action `i`, as wide as its words ask among the others.
fn action_area(i: usize, letters: [u8; 4]) -> Area {
    const START: f32 = LEFT + 6.0;
    const ROOM: f32 = RIGHT - LEFT - 6.0;
    const GAP: f32 = 7.0;
    /// Around the words, and the width of a letter.
    const PAD: f32 = 40.0;
    const LETTER: f32 = 7.4;
    let n = letters.iter().filter(|n| **n > 0).count().max(1);
    let all: f32 = letters.iter().map(|n| f32::from(*n)).sum::<f32>().max(1.0);
    let letter = ((ROOM - GAP * (n - 1) as f32 - PAD * n as f32) / all).min(LETTER);
    let wide = |i: usize| PAD + letter * f32::from(letters[i]);
    area(START + (0..i).map(|i| wide(i) + GAP).sum::<f32>(), ACTIONS, wide(i), 36.0)
}

/// The question: slanted as the drawer is, `y` and height, and where its words start and end.
const DIALOG: [f32; 2] = [404.0, 250.0];
const DIALOG_WORDS: [f32; 2] = [172.0, 762.0];

fn button_area(i: usize, of: usize) -> Area {
    const GAP: f32 = 12.0;
    // The buttons lean: their ends stay between the words' ones.
    let (from, to) = (DIALOG_WORDS[0] - 4.0, DIALOG_WORDS[1] - 12.0);
    let w = (to - from - GAP * (of.max(1) - 1) as f32) / of.max(1) as f32;
    area(from + (w + GAP) * i as f32, DIALOG[0] + DIALOG[1] - 66.0, w, 40.0)
}

/// What is under `point`.
pub(super) fn hit(point: [f32; 2], shown: Shown) -> Option<Hit> {
    if shown.buttons > 0 {
        return (0..shown.buttons).find(|&i| inside(button_area(i, shown.buttons), point)).map(Hit::Button);
    }
    if inside(close(), point) {
        return Some(Hit::Close);
    }
    if let Some(i) = (0..shown.categories).find(|&i| inside(category(i), point)) {
        return Some(Hit::Category(i));
    }
    if let Some(i) = (0..4).filter(|&i| shown.actions[i] > 0).find(|&i| inside(action_area(i, shown.actions), point)) {
        return Some(Hit::Action(i));
    }
    let slot = (0..shown.rows).find(|&slot| inside(row_area(slot, shown.heads), point))?;
    let x = point[0];
    let is = |bits: u32| bits >> slot & 1 != 0;
    // A longer field keeps the arrow where the short one has it too: a value that becomes long under the pointer
    // does not turn the next click into another thing.
    let start = if is(shown.long) { LONG_FIELD } else { FIELD[0] };
    let spot = if is(shown.levels) {
        if (RESET[0]..RESET[1]).contains(&x) { Spot::Reset } else { Spot::Body }
    } else if !is(shown.arrows) {
        // A key, a result or something to press: all of it is one thing to click.
        Spot::Body
    } else if (start..FIELD[0] + ARROW).contains(&x) {
        Spot::Previous
    } else if (FIELD[1] - ARROW..FIELD[1]).contains(&x) {
        Spot::Next
    } else {
        Spot::Body
    };
    Some(Hit::Row(slot, spot))
}

/// The middle of row `slot`, down.
#[cfg(test)]
pub(super) fn row_middle(shown: Shown, slot: usize) -> f32 {
    row_area(slot, shown.heads).y + PITCH / 2.0
}

/// A point on the "next" arrow of row `slot`.
#[cfg(test)]
pub(super) fn next_arrow(shown: Shown, slot: usize) -> [f32; 2] {
    [FIELD[1] - ARROW / 2.0, row_middle(shown, slot)]
}

/// A point on action `i`.
#[cfg(test)]
pub(super) fn action_middle(shown: Shown, i: usize) -> [f32; 2] {
    let a = action_area(i, shown.actions);
    [a.x + a.w / 2.0, a.y + a.h / 2.0]
}

// ---- The drawing ---------------------------------------------------------------------

fn words(text: impl Into<String>, size: f32, weight: Weight, colour: Rgb) -> Part {
    Part::Text { text: text.into(), size, weight, colour, spacing: 0.0 }
}

/// `text` ending at `x`, cut past `max`.
fn ending(s: &mut Scene, x: f32, y: f32, text: &str, size: f32, colour: Rgb, max: f32) {
    s.items.push(Item::Text { x, y, text: text.into(), size, weight: Weight::Semibold, colour, align: Align::Right, max });
}

fn centred(s: &mut Scene, a: Area, text: &str, size: f32, weight: Weight, colour: Rgb, max: f32) {
    s.items.push(Item::Text { x: a.x + a.w / 2.0, y: a.y + a.h / 2.0, text: text.into(), size, weight, colour, align: Align::Center, max });
}

fn hairline(s: &mut Scene, x: f32, y: f32, w: f32) {
    s.slant(area(x, y, w, 1.0), Fill::veil(theme::WHITE, 0.10));
}

/// About how wide `text` is: the drawing measures it, this only shares out the room beside it.
fn about_wide(text: &str, size: f32) -> f32 {
    text.chars().count() as f32 * size * 0.53
}

/// The name of a group: small capitals after a stroke.
fn heading(s: &mut Scene, x: f32, y: f32, text: &str) {
    s.flow(x, y, Align::Left, 8.0, vec![
        Part::Stroke { height: 12.0, colour: theme::GREEN },
        Part::Text { text: text.to_uppercase(), size: 11.5, weight: Weight::Bold, colour: theme::GREEN, spacing: 1.4 },
    ]);
}

/// The drawer itself: its outline, the light at its top and the line along its cut side with a fainter one inside.
fn drawer(card: bool) -> Scene {
    let mut s = Scene::new(if card { WITH_CARD } else { WIDTH[0] }, HEIGHT);
    s.outline = vec![[0.0, 0.0], [WIDTH[0], 0.0], [WIDTH[1], HEIGHT], [0.0, HEIGHT]];
    s.veil = Some(Veil { x: [0.0, WIDTH[0]], opacity: [0.94, 0.76] });
    s.glass = true;
    s.items.push(Item::Glow { x: 220.0, y: 80.0, radius: 420.0, colour: theme::GREEN, cover: 0.17 });
    let along = |s: &mut Scene, from: f32, to: f32, end: f32, cover: [f32; 2]| {
        let side = |y: f32, by: f32| [edge(y) - by, y];
        s.shape(vec![side(0.0, from), side(0.0, to), side(end, to), side(end, from)], Fill::falling(theme::GREEN, cover[0], cover[1]));
    };
    along(&mut s, 3.0, 0.0, HEIGHT, [1.0, 0.10]);
    along(&mut s, 18.0, 16.5, HEIGHT / 2.0, [0.40, 0.0]);
    s
}

fn wordmark(s: &mut Scene) {
    s.logo(area(34.0, 34.0, 78.0, 48.0));
    s.flow(WORDMARK_X, 47.0, Align::Left, 0.0, vec![Part::Text {
        text: "VICTORY SUSPECT".into(),
        size: 23.0,
        weight: Weight::Display,
        colour: theme::WHITE,
        spacing: 1.4,
    }]);
    s.text(WORDMARK_X + 1.0, 71.0, format!("{EDITION} {LABEL}"), 12.5, Weight::Semibold, theme::GREEN, Align::Left);
}

fn header(s: &mut Scene, v: &View) {
    /// Where the figures end, before the button that closes the menu.
    const END: f32 = 860.0;
    wordmark(s);
    // The last second as measured, the frame rate first; under it how the picture is made, or what waits for a restart.
    let mut parts = Vec::new();
    for (i, (name, value, colour)) in v.live.iter().enumerate() {
        if i > 0 {
            parts.extend([Part::Gap(3.0), Part::Stroke { height: 20.0, colour: theme::GREEN }, Part::Gap(3.0)]);
        }
        let large = i == 0 && value.chars().all(|c| c.is_ascii_digit());
        let size = if large { 30.0 } else { 15.0 };
        parts.push(words(value.as_str(), size, if large { Weight::Display } else { Weight::Semibold }, *colour));
        parts.push(Part::Unit { text: (*name).into(), size: 12.0, colour: theme::DIM, beside: size });
    }
    s.flow(END, 50.0, Align::Right, 5.0, parts);
    let parts = match &v.pending {
        Some(pending) => vec![Part::Mark(theme::AMBER), words(pending.as_str(), 12.5, Weight::Semibold, theme::AMBER)],
        None => {
            let mut parts = Vec::new();
            for (i, (text, colour)) in v.chain.iter().enumerate() {
                if i > 0 {
                    parts.push(words("\u{203A}", 13.0, Weight::Semibold, theme::DIM));
                }
                parts.push(words(text.as_str(), 12.5, Weight::Semibold, *colour));
            }
            parts
        }
    };
    s.flow(END - 4.0, 80.0, Align::Right, 7.0, parts);
    centred(s, close(), "\u{E711}", 13.0, Weight::Icon, theme::TEXT, 0.0);
}

fn sidebar(s: &mut Scene, v: &View) {
    for (i, &(glyph, name, active)) in v.categories.iter().enumerate() {
        let a = category(i);
        let middle = a.y + a.h / 2.0;
        let (icon, colour, weight) =
            if active { (theme::INK, theme::INK, Weight::Bold) } else { (theme::DIM, theme::TEXT, Weight::Regular) };
        if active {
            s.slant(area(-20.0, a.y + 3.0, a.w + 12.0, a.h - 6.0), Fill::solid(theme::GREEN));
        }
        s.text(45.0, middle, glyph.to_string(), 18.0, Weight::Icon, icon, Align::Center);
        s.text_max(69.0, middle, name, 14.5, weight, colour, a.w - 69.0 - 16.0);
    }
}

/// Room for a value's words where they are longer than the field.
const LONGEST: f32 = 300.0;

/// Whether the value asks for the longer field.
pub(super) fn is_long(r: &RowView) -> bool {
    r.arrows && about_wide(&r.value, 15.0) > FIELD[1] - FIELD[0] - 2.0 * GLYPH
}

/// Where the field of the row's value starts.
fn field_start(r: &RowView) -> f32 {
    if is_long(r) { LONG_FIELD } else { FIELD[0] }
}

/// Where the row's value starts: the row's own words end before it.
fn value_start(r: &RowView, selected: bool) -> f32 {
    match r.control {
        Control::Level(_) => if selected { RESET[0] } else { TRACK[0] },
        Control::Switch(_) if selected => SWITCH - 14.0 - about_wide(&r.value, 14.0),
        Control::Switch(_) => SWITCH,
        Control::Button => BUTTON,
        _ if r.editing || (selected && r.arrows) => field_start(r),
        Control::Share(_) => share_marks(r).x,
        Control::Words => RIGHT - about_wide(&r.value, 15.0).min(LONGEST),
    }
}

/// The marks of a share, before its words.
fn share_marks(r: &RowView) -> Area {
    const WIDE: f32 = 96.0;
    area(RIGHT - about_wide(&r.value, 15.0).max(48.0) - 12.0 - WIDE, -4.5, WIDE, 9.0)
}

fn switch(s: &mut Scene, middle: f32, on: bool, quiet: bool) {
    let a = area(SWITCH, middle - 9.5, 42.0, 19.0);
    let knob = |x: f32| area(a.x + x, middle - 5.5, 15.0, 11.0);
    if on {
        s.slant(a, Fill::solid(if quiet { theme::DIM } else { theme::GREEN }));
        s.slant(knob(23.0), Fill::solid(theme::INK));
    } else {
        s.slant(a, Fill::veil(theme::WHITE, 0.06));
        s.slant_border(a, 1.5, theme::RIM);
        s.slant(knob(4.0), Fill::solid(theme::DIM));
    }
}

fn value(s: &mut Scene, middle: f32, r: &RowView, selected: bool) {
    let colour = if r.editing || r.staged {
        theme::BRIGHT
    } else if r.quiet {
        theme::DIM
    } else {
        theme::WHITE
    };
    let live = if r.editing {
        theme::BRIGHT
    } else if r.quiet {
        theme::DIM
    } else {
        theme::GREEN
    };
    let field = r.editing || (selected && r.arrows);
    match r.control {
        Control::Level(mark) => {
            s.marks(area(TRACK[0], middle - 7.0, TRACK[1] - TRACK[0], 14.0), 20, mark, live, (2.0, live));
            let max = RIGHT - TRACK[1] - 10.0;
            let size = if about_wide(&r.value, 15.0) > max - 6.0 { 13.5 } else { 15.0 };
            ending(s, RIGHT, middle, &r.value, size, colour, max);
            if selected {
                let a = area(RESET[0], middle - 11.0, RESET[1] - RESET[0], 22.0);
                s.slant(a, Fill::veil(theme::WHITE, 0.10));
                centred(s, a, "\u{E7A7}", 12.0, Weight::Icon, theme::TEXT, 0.0);
            }
        }
        Control::Switch(on) => {
            switch(s, middle, on, r.quiet);
            if selected {
                ending(s, SWITCH - 14.0, middle, &r.value, 14.0, colour, 180.0);
            }
        }
        Control::Button => {
            let a = area(BUTTON, middle - 15.0, FIELD[1] - BUTTON, 30.0);
            if selected {
                s.slant(a, Fill::solid(theme::GREEN));
            } else {
                s.slant(a, Fill::veil(theme::WHITE, 0.06));
                s.slant_border(a, 1.5, theme::RIM);
            }
            centred(s, a, &r.value, 14.0, Weight::Semibold, if selected { theme::INK } else { colour }, a.w - 26.0);
        }
        Control::Words | Control::Share(_) if field => {
            let a = area(field_start(r), middle - 15.5, FIELD[1] - field_start(r), 31.0);
            s.slant(a, Fill::solid(live));
            if let Control::Share(part) = r.control {
                let track = area(a.x + ARROW, a.y + a.h - 5.0, a.w - 2.0 * ARROW, 2.0);
                s.slant(track, Fill::veil(theme::INK, 0.25));
                s.slant(Area { w: track.w * part.clamp(0.0, 1.0), ..track }, Fill::solid(theme::INK));
            }
            if r.arrows {
                for (x, glyph) in [(a.x + ARROW / 2.0, "\u{E76B}"), (a.x + a.w - ARROW / 2.0, "\u{E76C}")] {
                    s.text(x, middle, glyph, 11.0, Weight::Icon, theme::INK, Align::Center);
                }
            }
            let max = a.w - 2.0 * if r.arrows { GLYPH } else { 16.0 };
            let size = if about_wide(&r.value, 15.0) > max { 13.5 } else { 15.0 };
            centred(s, a, &r.value, size, Weight::Bold, theme::INK, max);
        }
        Control::Share(part) => {
            let marks = share_marks(r);
            s.marks(Area { y: middle + marks.y, ..marks }, 12, part, live, (2.0, live));
            ending(s, RIGHT, middle, &r.value, 15.0, colour, LONGEST);
        }
        Control::Words => ending(s, RIGHT, middle, &r.value, 15.0, colour, LONGEST),
    }
}

fn row(s: &mut Scene, a: Area, r: &RowView, selected: bool) {
    let middle = a.y + a.h / 2.0;
    if let Some(group) = r.group {
        heading(s, LEFT, a.y - 11.0, group);
    }
    if selected {
        let field = area(a.x, a.y + 1.0, a.w, a.h - 2.0);
        s.slant(field, Fill::across(theme::GREEN, 0.24, 0.05));
        s.slant(Area { w: 4.0, ..field }, Fill::solid(theme::GREEN));
    } else {
        hairline(s, LEFT, a.y + a.h - 1.0, RIGHT - LEFT);
    }
    let (weight, colour) = if selected { (Weight::Semibold, theme::WHITE) } else { (Weight::Regular, theme::TEXT) };
    const BETWEEN: f32 = 11.0;
    let mut max = value_start(r, selected) - LEFT - 14.0;
    let tag = r.tag.map(|(text, colour)| {
        let text = text.to_uppercase();
        max -= text.chars().count() as f32 * 7.0 + BETWEEN;
        Part::Text { text, size: 10.0, weight: Weight::Bold, colour, spacing: 0.9 }
    });
    let label = Part::Cut { text: r.label.clone(), size: 15.5, weight, colour, max: max.max(60.0) };
    s.flow(LEFT, middle, Align::Left, BETWEEN, [label].into_iter().chain(tag).collect());
    value(s, middle, r, selected);
}

/// What the selected row does: under the rows, each piece where the one before it ends.
fn help(s: &mut Scene, h: &Help) {
    const X: f32 = LEFT + 18.0;
    const WIDE: f32 = 492.0;
    s.shape(
        vec![[LEFT + 3.0, HELP[0]], [LEFT + 6.0, HELP[0]], [LEFT + 1.0, HELP[1]], [LEFT - 2.0, HELP[1]]],
        Fill::falling(theme::GREEN, 1.0, 0.12),
    );
    s.text_max(X, HELP[0] + 11.0, h.name.as_str(), 17.5, Weight::Display, theme::WHITE, WIDE);
    let mut blocks = Vec::new();
    let mut say = |text: &str, size: f32, weight: Weight, colour: Rgb, lines: usize| {
        blocks.push(Block::Words { text: text.into(), size, weight, colour, lines });
    };
    if !h.about.is_empty() {
        say(&h.about, 14.0, Weight::Regular, theme::TEXT, if h.reason.is_some() { 4 } else { 5 });
    }
    if let Some((text, colour)) = &h.reason {
        say(text, 13.0, Weight::Semibold, *colour, 2);
    }
    if !blocks.is_empty() {
        blocks.push(Block::Space(4.0));
    }
    let mut runs = Vec::new();
    if !h.card {
        for (name, value, colour) in &h.facts {
            runs.push(vec![
                words(name.as_str(), 13.0, Weight::Regular, theme::DIM),
                Part::Cut { text: value.clone(), size: 13.0, weight: Weight::Semibold, colour: *colour, max: 250.0 },
            ]);
        }
    }
    // A short one goes on beside the facts, a long one over them. There may be no room for all: what is left out is
    // a fact then.
    let (short, long): (Vec<_>, Vec<_>) = h.effect.iter().partition(|(text, _)| text.chars().count() < 60);
    let at = if h.reason.is_some() { 0 } else { runs.len() };
    for (text, colour) in short {
        runs.insert(at, vec![words(text.as_str(), 13.0, Weight::Semibold, *colour)]);
    }
    for (text, colour) in long {
        blocks.push(Block::Words { text: text.clone(), size: 13.0, weight: Weight::Semibold, colour: *colour, lines: 3 });
    }
    if !runs.is_empty() {
        blocks.push(Block::Runs { runs, gap: 20.0 });
    }
    if let Some((text, colour)) = h.status.as_ref().filter(|_| !h.card) {
        blocks.push(Block::Words { text: text.clone(), size: 13.0, weight: Weight::Regular, colour: *colour, lines: 3 });
    }
    s.stack(area(X, HELP[0] + 25.0, WIDE, HELP[1] - HELP[0] - 25.0), 19.0, blocks);
}

/// The text's lines in `width` at `size`, about, and rather one more: how much of the card they are given.
fn lines(text: &str, width: f32, size: f32) -> usize {
    (about_wide(text, size) * 0.92 / width + 0.2).ceil() as usize
}

/// The table beside the drawer: a card cut on the same slant, whose lines follow it.
fn card(s: &mut Scene, h: &Help) {
    const PAD: f32 = 26.0;
    const LINE: f32 = 25.0;
    const NOTE: f32 = 18.0;
    let at = |y: f32| edge(y) + CARD_GAP;
    let wide = CARD - 2.0 * PAD;
    let table = CARD_AT + 46.0;
    let pairs = h.pairs.get(1..).unwrap_or_default();
    let rows = if pairs.is_empty() { h.facts.len() } else { pairs.len() };
    let under = table + LINE * rows as f32;
    let note = h.status.as_ref().map_or(0, |(text, _)| lines(text, wide - 24.0, 13.0).min(8)) as f32 * NOTE;
    let end = under + if note > 0.0 { 12.0 + note } else { 0.0 } + 16.0;
    let side = |y: f32, by: f32| [at(y) + by, y];
    s.aside = vec![side(CARD_AT, 0.0), side(CARD_AT, CARD), side(end, CARD), side(end, 0.0)];
    s.shape(vec![side(CARD_AT, 0.0), side(CARD_AT, 3.0), side(end, 3.0), side(end, 0.0)], Fill::falling(theme::GREEN, 1.0, 0.15));
    let title = CARD_AT + 25.0;
    heading(s, at(title) + PAD, title, t("menu.card.details"));
    /// Where each column of a comparison ends.
    const COLUMNS: [f32; 3] = [0.58, 0.77, 1.0];
    let column = |s: &mut Scene, y: f32, i: usize, text: &str, colour: Rgb| {
        ending(s, at(y) + PAD + wide * COLUMNS[i], y, text, 13.0, colour, 0.0);
    };
    if let Some((_, first, second, ..)) = h.pairs.first() {
        column(s, title, 0, first, theme::GREEN);
        column(s, title, 1, second, theme::BRIGHT);
    }
    for (i, (name, first, second, change, colour)) in pairs.iter().enumerate() {
        let y = table + LINE * (i as f32 + 0.5);
        hairline(s, at(y) + PAD, y - LINE / 2.0, wide);
        s.text_max(at(y) + PAD, y, name.as_str(), 13.0, Weight::Regular, theme::DIM, wide * 0.43);
        column(s, y, 0, first, theme::TEXT);
        column(s, y, 1, second, theme::WHITE);
        column(s, y, 2, change, *colour);
    }
    for (i, (name, value, colour)) in h.facts.iter().enumerate().filter(|_| pairs.is_empty()) {
        let y = table + LINE * (i as f32 + 0.5);
        hairline(s, at(y) + PAD, y - LINE / 2.0, wide);
        s.text_max(at(y) + PAD, y, name.as_str(), 13.0, Weight::Regular, theme::DIM, wide * 0.54);
        ending(s, at(y) + PAD + wide, y, value, 13.0, *colour, wide * 0.44);
    }
    if let Some((text, colour)) = &h.status {
        let y = under + 12.0;
        let block = Block::Words { text: text.clone(), size: 13.0, weight: Weight::Regular, colour: *colour, lines: 8 };
        s.stack(area(at(y) + PAD, y, wide - 24.0, note), NOTE, vec![block]);
    }
}

fn button(s: &mut Scene, a: Area, text: &str, focused: bool, usable: bool, main: bool) {
    let (fill, colour, weight) = if usable && focused {
        (Fill::solid(theme::BRIGHT), theme::INK, Weight::Bold)
    } else if usable && main {
        (Fill::solid(theme::GREEN), theme::INK, Weight::Bold)
    } else {
        (Fill::veil(theme::WHITE, 0.08), if usable { theme::WHITE } else { theme::DIM }, Weight::Semibold)
    };
    s.slant(a, fill);
    if focused {
        s.slant_border(area(a.x - 3.0, a.y - 3.0, a.w + 6.0, a.h + 6.0), 1.5, theme::GREEN);
    }
    centred(s, a, text, 13.5, weight, colour, a.w - 18.0);
}

fn actions(s: &mut Scene, v: &View, shown: Shown) {
    for (i, action) in v.actions.iter().take(4).enumerate() {
        button(s, action_area(i, shown.actions), action.text, v.action == Some(i), action.usable, action.main);
    }
    if let Some(note) = &v.note {
        s.paragraph(LEFT + 3.0, NOTE, 508.0, 16.0, 2, note.as_str(), 13.0, theme::AMBER);
    }
}

fn footer(s: &mut Scene, v: &View) {
    let run = |&(key, what): &(&'static str, &'static str)| vec![Part::Key { text: key.into(), size: 12.0 }, words(what, 12.5, Weight::Regular, theme::TEXT)];
    s.stack(area(36.0, KEYS, 738.0, 52.0), 26.0, vec![Block::Runs { runs: v.hints.iter().map(run).collect(), gap: 16.0 }]);
}

fn dialog(s: &mut Scene, d: &DialogView) {
    let [top, high] = DIALOG;
    let [from, to] = DIALOG_WORDS;
    // What is under it waits for the answer.
    let all = [[0.0, 0.0], [s.width, 0.0], [s.width, HEIGHT], [0.0, HEIGHT]];
    s.shape(all.into(), Fill::veil(theme::EDGE, 0.66));
    let lean = |y: f32| edge(y) - edge(top + high);
    let side = |x: f32, y: f32| [x + lean(y), y];
    let (left, right, bottom) = (from - 66.0, to + 24.0, top + high);
    let corners = vec![side(left, top), side(right, top), side(right, bottom), side(left, bottom)];
    s.shape(corners.clone(), Fill::solid(theme::SOLID));
    s.line(corners.iter().copied().chain([corners[0]]).collect(), 1.0, theme::RIM);
    s.shape(vec![side(left, top), side(left + 4.0, top), side(left + 4.0, bottom), side(left, bottom)], Fill::falling(theme::GREEN, 1.0, 0.35));
    s.text_max(from, top + 40.0, d.title.as_str(), 22.0, Weight::Display, theme::WHITE, to - from);
    s.stack(area(from, top + 62.0, to - from, 111.0), 22.0, vec![Block::Words {
        text: d.about.clone(),
        size: 15.0,
        weight: Weight::Regular,
        colour: theme::TEXT,
        lines: 5,
    }]);
    for (i, text) in d.buttons.iter().enumerate() {
        button(s, button_area(i, d.buttons.len()), text, d.at == i, true, false);
    }
}

/// The menu as `v` has it, everything where `shown` says it is.
pub(super) fn draw(v: &View, shown: Shown) -> Scene {
    let mut s = drawer(v.help.card);
    header(&mut s, v);
    sidebar(&mut s, v);
    s.text_max(LEFT, 146.0, v.title, 31.0, Weight::Display, theme::WHITE, RIGHT - LEFT - 70.0);
    if about_wide(v.about_title, 13.5) * 0.92 < RIGHT - LEFT {
        s.text(LEFT, 180.0, v.about_title, 13.5, Weight::Regular, theme::DIM, Align::Left);
    } else {
        s.paragraph(LEFT, 174.0, RIGHT - LEFT, 15.0, 2, v.about_title, 12.5, theme::DIM);
    }
    if let Some(selected) = v.selected.filter(|_| v.total > 0) {
        s.text(RIGHT, 150.0, format!("{} / {}", selected + 1, v.total), 13.0, Weight::Semibold, theme::DIM, Align::Right);
    }
    for (slot, r) in v.rows.iter().enumerate() {
        row(&mut s, row_area(slot, shown.heads), r, v.selected == Some(v.first + slot));
    }
    if v.total > v.rows.len() {
        let track = area(807.0, ROWS[0] + FIRST_HEAD, 3.0, ROWS[1] - ROWS[0] - FIRST_HEAD);
        let of = |rows: usize| track.h * rows as f32 / v.total as f32;
        s.shape(vec![[track.x, track.y], [track.x + track.w, track.y], [track.x + track.w, track.y + track.h], [track.x, track.y + track.h]], Fill::veil(theme::WHITE, 0.10));
        s.rect(Area { y: track.y + of(v.first), h: of(v.rows.len()), ..track }, 0.0, theme::GREEN);
    }
    help(&mut s, &v.help);
    actions(&mut s, v, shown);
    footer(&mut s, v);
    if v.help.card {
        card(&mut s, &v.help);
    }
    if let Some(d) = &v.dialog {
        dialog(&mut s, d);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_logo_sits_left_of_the_wordmark_and_inside_the_header() {
        let mut s = Scene::new(WIDTH[0], HEIGHT);
        wordmark(&mut s);
        let logo = s.items.iter().find_map(|i| match i {
            Item::Logo { area, .. } => Some(*area),
            _ => None,
        });
        let logo = logo.expect("the header draws the logo");
        assert!(logo.x >= 0.0 && logo.y >= 0.0 && logo.y + logo.h <= HEADER);
        assert!(logo.x + logo.w < WORDMARK_X, "the logo does not cover the wordmark");
        assert_eq!(s.texts(), format!("VICTORY SUSPECT\nNVIDIA Edition {LABEL}"));
    }

    /// Nothing overlaps, and nothing goes past the slanted side.
    #[test]
    fn the_zones_do_not_overlap() {
        let ends = |a: Area| a.x + a.w < edge(a.y + a.h);
        assert!(ends(close()) && close().y + close().h < HEADER);
        let last = category(super::super::rows::PAGES.len() - 1);
        assert!(HEADER <= CATEGORY_AT && last.y + last.h <= KEYS, "{}", last.y + last.h);
        assert!(SIDE < ROW[0] && ROW[0] < LEFT && RIGHT < ROW[1]);
        assert!(ROW[1] < edge(ROWS[1]) && ROWS[1] <= HELP[0] && HELP[1] <= ACTIONS);
        assert!(LEFT < RESET[0] && RESET[1] < TRACK[0] && TRACK[1] < RIGHT && LEFT < FIELD[0] && FIELD[0] + 2.0 * ARROW < FIELD[1] && FIELD[1] <= ROW[1]);
        // The button leans past its right end at its top, and a drag starts a little before the track.
        assert!(RESET[1] + 4.0 <= TRACK[0] - super::super::mouse::NEAR && LEFT < LONG_FIELD && LONG_FIELD < FIELD[0]);
        for letters in [[7, 9, 11, 14], [7, 18, 11, 14], [5, 7, 5, 11], [20, 30, 25, 40], [7, 9, 0, 0]] {
            let all: Vec<Area> = (0..4).filter(|&i| letters[i] > 0).map(|i| action_area(i, letters)).collect();
            assert!(all.windows(2).all(|a| a[0].x + a[0].w < a[1].x), "{all:?}");
            assert!(all.iter().all(|&a| a.x >= LEFT && a.x + a.w <= RIGHT + 0.01 && ends(a) && a.y + a.h < NOTE), "{all:?}");
        }
        for of in 1..=3 {
            let all: Vec<Area> = (0..of).map(|i| button_area(i, of)).collect();
            assert!(all.windows(2).all(|a| a[0].x + a[0].w < a[1].x) && all.iter().all(|&a| ends(a)), "{all:?}");
        }
        assert!(edge(CARD_AT) + CARD_GAP + CARD <= WITH_CARD, "{}", edge(CARD_AT) + CARD_GAP + CARD);
    }

    /// Every row of a list can be gone to, is shown whole with the heading of its group, and nothing jumps as long as
    /// the cursor stays among those shown.
    #[test]
    fn the_list_scrolls_by_its_real_heights() {
        let lists: [Vec<bool>; 5] = [
            (0..80).map(|i| i % 3 == 0).collect(),
            (0..80).map(|i| i == 5 || i == 40).collect(),
            (0..12).map(|_| true).collect(),
            vec![false; 13],
            vec![true],
        ];
        for starts in &lists {
            for way in [0, 1] {
                let mut top = 0;
                for i in 0..starts.len() {
                    let at = if way == 0 { i } else { starts.len() - 1 - i };
                    let (first, count) = window(starts, top, at);
                    assert!((first..first + count).contains(&at), "{at}: {first} {count}");
                    assert_eq!(window(starts, first, at), (first, count), "it stays");
                    let mut heads = u32::from(starts[..=first].contains(&true));
                    heads |= (1..count).filter(|slot| starts[first + slot]).fold(0, |bits, slot| bits | 1 << slot);
                    let last = row_area(count - 1, heads);
                    assert!(last.y + last.h <= ROWS[1] + 0.01, "{first} {count}: {}", last.y + last.h);
                    top = first;
                }
            }
        }
        // Scrolled down, and then only four rows are left.
        assert_eq!(window(&[false; 4], 60, 60), (0, 4));
        assert_eq!(window(&[], 3, 5), (0, 0));
        assert_eq!(window(&[false; 80], 60, 79), (67, 13), "the last one at the end of the room");
    }

    #[test]
    fn a_question_takes_every_click() {
        let shown = Shown { categories: 14, rows: 11, buttons: 2, heads: 1, arrows: 1 << 3, actions: [7, 9, 11, 14], ..Shown::default() };
        assert_eq!(hit(action_middle(shown, 0), shown), None);
        let b = button_area(1, 2);
        assert_eq!(hit([b.x + 5.0, b.y + 5.0], shown), Some(Hit::Button(1)));
        let shown = Shown { buttons: 0, ..shown };
        assert_eq!(hit(action_middle(shown, 2), shown), Some(Hit::Action(2)));
        assert_eq!(hit(next_arrow(shown, 3), shown), Some(Hit::Row(3, Spot::Next)));
        assert_eq!(hit([FIELD[0] + 5.0, row_middle(shown, 3)], shown), Some(Hit::Row(3, Spot::Previous)));
        assert_eq!(hit([LONG_FIELD + 5.0, row_middle(shown, 3)], shown), Some(Hit::Row(3, Spot::Body)));
        let long = Shown { long: 1 << 3, ..shown };
        for x in [LONG_FIELD + 5.0, FIELD[0] + 5.0] {
            assert_eq!(hit([x, row_middle(long, 3)], long), Some(Hit::Row(3, Spot::Previous)));
        }
        for x in [FIELD[0] + 5.0, FIELD[1] - 5.0] {
            assert_eq!(hit([x, row_middle(shown, 4)], shown), Some(Hit::Row(4, Spot::Body)), "no arrows are drawn there");
        }
        assert_eq!(hit([LEFT, row_middle(shown, 0) - PITCH], shown), None, "the heading is no row");
        let shown = Shown { levels: 1 << 3, ..shown };
        assert_eq!(hit([TRACK[0] + 5.0, row_middle(shown, 3)], shown), Some(Hit::Row(3, Spot::Body)));
        assert_eq!(hit([RESET[0] + 5.0, row_middle(shown, 3)], shown), Some(Hit::Row(3, Spot::Reset)));
    }

    /// A row is found where it is drawn, whatever headings are over it.
    #[test]
    fn the_mouse_finds_each_row_where_it_is_drawn() {
        let shown = Shown { rows: 10, heads: 0b1_0010_1001, ..Shown::default() };
        let mut before = ROWS[0];
        for slot in 0..shown.rows {
            let a = row_area(slot, shown.heads);
            assert!(a.y >= before, "{slot}");
            before = a.y + a.h;
            assert_eq!(hit([LEFT, a.y + 1.0], shown), Some(Hit::Row(slot, Spot::Body)));
            assert_eq!(hit([LEFT, a.y + a.h - 1.0], shown), Some(Hit::Row(slot, Spot::Body)));
        }
    }
}
