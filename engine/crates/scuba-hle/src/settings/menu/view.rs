//! How the menu looks: two panes of black glass afloat at the left side of the picture, so that what a change does is seen
//! beside them. The categories are on the first in three sections, the rows of the one chosen on the second; under the rows is what
//! the selected one does, then the actions and the keys. Tables of figures (this PC, a result, two of them compared) go
//! on a card beside the panel.
//!
//! One thing at a time has the focus, and only that one is filled: a category while the player goes through them, a row
//! once he is in one. It is to be read from a sofa.
//!
//! Everything is in the scene's logical units, the ones the mouse is tested against too.

use scuba_gpu::overlay::scuba::scene::{Align, Area, Block, Face, Fill, Item, Part, Rgb, Scene, Veil, Weight, area, both, rounded};
use scuba_gpu::overlay::scuba::theme;

use super::rows::SECTIONS;
use super::words::{say, t};

/// The panel goes from the picture's top to its bottom.
pub(super) const HEIGHT: f32 = 1080.0;
const WIDTH: f32 = 980.0;

/// The two panes, as far from the picture's edge as from each other, and their corners.
const PANES: [Area; 2] = [area(12.0, 14.0, 248.0, 1052.0), area(272.0, 14.0, 700.0, 1052.0)];
pub(super) const PANE_ROUND: f32 = 30.0;

/// The side bar's width, where its categories start, and the room of a section's name over its first one.
const SIDE: f32 = 264.0;
const CATEGORY_AT: f32 = 104.0;
const CATEGORY_PITCH: f32 = 44.0;
const SECTION: f32 = 36.0;
/// The figures of the last second are under them.
const FIGURES: f32 = 936.0;

/// Where the rows' words start and their values end.
const LEFT: f32 = 312.0;
const RIGHT: f32 = 932.0;
/// The field a row takes the mouse on, across.
const ROW: [f32; 2] = [292.0, 952.0];
/// The room for the rows and the headings between them, down.
const ROWS: [f32; 2] = [118.0, 794.0];
const PITCH: f32 = 52.0;
const HEAD: f32 = 42.0;
/// What the selected row has more of, for its choices side by side, and how high one of them is.
const RAIL: f32 = 46.0;
const PILL: f32 = 34.0;
/// Between two of them, and the room on each side for the sign that there are more.
const PILL_GAP: f32 = 6.0;
const MORE: f32 = 20.0;
/// The most of them shown at once.
const PILLS: usize = 12;
/// A heading at the top of the list needs less room over it.
const FIRST_HEAD: f32 = 32.0;

/// The field of the value that is selected, and how much of each end is its arrow.
const FIELD: [f32; 2] = [664.0, 944.0];
const ARROW: f32 = 40.0;
/// Where the field starts instead for a value too long for it.
const LONG_FIELD: f32 = 584.0;
/// What each arrow's glyph takes of the field: less than what is clicked for it.
const GLYPH: f32 = 34.0;
/// A level's track and its button back to the default.
pub(super) const TRACK: [f32; 2] = [648.0, 838.0];
pub(super) const RESET: [f32; 2] = [596.0, 626.0];
/// Where a switch and something to press start; the two sides of the selected switch.
const SWITCH: f32 = 882.0;
const SIDES: Area = area(782.0, 0.0, 154.0, 36.0);
const BUTTON: f32 = 752.0;

/// What the selected row does, down.
const HELP: [f32; 2] = [808.0, 934.0];
/// The actions, what just happened and the keys.
const ACTIONS: f32 = 948.0;
const NOTE: f32 = 1008.0;
const KEYS: f32 = 1026.0;

/// The card beside the panel: how far from it, how wide and where it starts; and the scene's width with one.
const CARD_GAP: f32 = 24.0;
const CARD: f32 = 380.0;
const CARD_AT: f32 = 104.0;
const WITH_CARD: f32 = WIDTH + CARD_GAP + CARD + 8.0;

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
    /// The value in force, where another one is chosen.
    pub was: Option<String>,
    /// The choices side by side, for the selected row.
    pub rail: Option<Rail>,
    /// The value is fixed, not used now, or nobody chose it.
    pub quiet: bool,
}

/// The choices of a row, in the order the arrows go through them.
#[derive(Default)]
pub(super) struct Rail {
    pub items: Vec<String>,
    /// The one chosen, and the one in force.
    pub at: Option<usize>,
    pub now: Option<usize>,
}

/// Where the choices of the selected row are, across: the first shown and each one's start and width.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Pills {
    pub first: u16,
    /// They stand closer, in smaller type.
    pub close: bool,
    pub at: [[u16; 2]; PILLS],
}

impl Pills {
    pub(super) fn iter(&self) -> impl Iterator<Item = (usize, f32, f32)> + '_ {
        self.at.iter().take_while(|[_, w]| *w > 0).enumerate().map(|(i, [x, w])| (usize::from(self.first) + i, f32::from(*x), f32::from(*w)))
    }
}

/// The choices there is room for around the chosen one: all of them where they fit.
pub(super) fn pills(rail: &Rail) -> Pills {
    // Closer together where that makes room for all of them.
    let of = |i: usize, size: f32, around: f32| (about_wide(&rail.items[i], size) + around).clamp(44.0, 300.0).round();
    let all = |size: f32, around: f32| (0..rail.items.len()).map(|i| of(i, size, around) + PILL_GAP).sum::<f32>() - PILL_GAP;
    let (size, around) = if all(15.0, 30.0) <= RIGHT - LEFT { (15.0, 30.0) } else { (14.0, 18.0) };
    let wide = |i: usize| of(i, size, around);
    let n = rail.items.len();
    let at = rail.at.or(rail.now).unwrap_or(0).min(n.saturating_sub(1));
    if n == 0 {
        return Pills::default();
    }
    let room = RIGHT - LEFT;
    let total = |a: usize, b: usize| (a..b).map(|i| wide(i) + PILL_GAP).sum::<f32>() - PILL_GAP;
    let (mut from, mut to) = (0, n);
    let mut start = LEFT;
    if n > PILLS || total(0, n) > room {
        let room = room - 2.0 * MORE;
        (from, to) = (at, at + 1);
        loop {
            let more = |a: usize, b: usize| b - a <= PILLS && total(a, b) <= room;
            let right = to < n && more(from, to + 1);
            if right {
                to += 1;
            }
            let left = from > 0 && more(from - 1, to);
            if left {
                from -= 1;
            }
            if !right && !left {
                break;
            }
        }
        start += MORE;
    }
    let mut out = Pills { first: from as u16, close: size < 15.0, ..Pills::default() };
    let mut x = start;
    for (slot, i) in (from..to).enumerate() {
        out.at[slot] = [x.round() as u16, wide(i) as u16];
        x += wide(i) + PILL_GAP;
    }
    out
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
    /// The facts, or the pairs, are a table on the card beside the panel, with the status under them.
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
    pub text: String,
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
    /// The categories: glyph, name, whether it is the shown one and whether something in it waits for "Apply".
    pub categories: Vec<(char, &'static str, bool, bool)>,
    /// The key that applies.
    pub apply_key: &'static str,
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
    /// The categories have the focus, not the rows.
    pub in_side: bool,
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
    /// The nth choice of the row.
    Choice(u16),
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
    /// The row with its choices under it, of those shown, and where they are.
    pub rail_slot: Option<u8>,
    pub pills: Pills,
    /// The actions there are: each has its place, whether there is something to do with it now or not.
    pub actions: usize,
}

fn inside(a: Area, [x, y]: [f32; 2]) -> bool {
    x >= a.x && x < a.x + a.w && y >= a.y && y < a.y + a.h
}

const fn close() -> Area {
    area(912.0, 26.0, 36.0, 36.0)
}

/// Category `i`, below the names of the sections before it.
fn category(i: usize) -> Area {
    let names = SECTIONS.iter().filter(|(first, _)| *first <= i).count();
    area(20.0, CATEGORY_AT + CATEGORY_PITCH * i as f32 + SECTION * names as f32, 232.0, CATEGORY_PITCH)
}

/// Row `slot` of those shown, below its own heading if it has one.
fn row_area(slot: usize, shown: Shown) -> Area {
    let heads = shown.heads;
    let head = |i: usize| if heads >> i & 1 == 0 { 0.0 } else if i == 0 { FIRST_HEAD } else { HEAD };
    let tall = shown.rail_slot.map(usize::from);
    let y = ROWS[0] + PITCH * slot as f32 + (0..=slot).map(head).sum::<f32>() + if tall.is_some_and(|tall| tall < slot) { RAIL } else { 0.0 };
    area(ROW[0], y, ROW[1] - ROW[0], PITCH + if tall == Some(slot) { RAIL } else { 0.0 })
}

/// The rows there is room for, so that the one `at` is among them: the first, from `top` on or as near to it as can
/// be, and how many. `starts` says which rows start a group.
pub(super) fn window(starts: &[bool], top: usize, at: usize) -> (usize, usize) {
    let fitting = |first: usize| {
        // The room is kept in every case, so that the list does not move with the kind of the row.
        let mut room = ROWS[1] - ROWS[0] - RAIL - if starts[..=first].contains(&true) { FIRST_HEAD } else { 0.0 };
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

/// Action `i`: the one that applies is the widest, and none moves as others come and go.
fn action_area(i: usize) -> Area {
    const GAP: f32 = 10.0;
    const MAIN: f32 = 252.0;
    const ROOM: f32 = ROW[1] - ROW[0];
    let other = (ROOM - MAIN - 3.0 * GAP) / 3.0;
    let x = if i == 0 { ROW[0] } else { ROW[0] + MAIN + GAP + (other + GAP) * (i - 1) as f32 };
    area(x, ACTIONS, if i == 0 { MAIN } else { other }, 42.0)
}

/// The question, in the middle of the second pane (between the two the game is seen); and where its words start and end.
const DIALOG: Area = area(296.0, 390.0, 652.0, 290.0);
const DIALOG_WORDS: [f32; 2] = [326.0, 918.0];

fn button_area(i: usize, of: usize) -> Area {
    const GAP: f32 = 12.0;
    let w = (DIALOG_WORDS[1] - DIALOG_WORDS[0] - GAP * (of.max(1) - 1) as f32) / of.max(1) as f32;
    area(DIALOG_WORDS[0] + (w + GAP) * i as f32, DIALOG.y + DIALOG.h - 78.0, w, 48.0)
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
    if let Some(i) = (0..shown.actions).find(|&i| inside(action_area(i), point)) {
        return Some(Hit::Action(i));
    }
    let slot = (0..shown.rows).find(|&slot| inside(row_area(slot, shown), point))?;
    let x = point[0];
    let is = |bits: u32| bits >> slot & 1 != 0;
    // A longer field keeps the arrow where the short one has it too: a value that becomes long under the pointer
    // does not turn the next click into another thing.
    let start = if is(shown.long) { LONG_FIELD } else { FIELD[0] };
    let spot = if shown.rail_slot.map(usize::from) == Some(slot) {
        let under = point[1] >= row_area(slot, shown).y + PITCH - 10.0;
        let of = shown.pills.iter().find(|&(_, from, w)| under && (from - PILL_GAP / 2.0..from + w + PILL_GAP / 2.0).contains(&x));
        match of {
            Some((i, ..)) => Spot::Choice(i as u16),
            None if under && x < LEFT + MORE => Spot::Previous,
            None if under && x > RIGHT - MORE => Spot::Next,
            None => Spot::Body,
        }
    } else if is(shown.levels) {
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
    row_area(slot, shown).y + PITCH / 2.0
}

/// A point on the "next" arrow of row `slot`.
#[cfg(test)]
pub(super) fn next_arrow(shown: Shown, slot: usize) -> [f32; 2] {
    [FIELD[1] - ARROW / 2.0, row_middle(shown, slot)]
}

/// A point on action `i`.
#[cfg(test)]
pub(super) fn action_middle(shown: Shown, i: usize) -> [f32; 2] {
    let _ = shown;
    let a = action_area(i);
    [a.x + a.w / 2.0, a.y + a.h / 2.0]
}

// ---- The drawing ---------------------------------------------------------------------

/// A size of the corners for each size of thing.
const ROUND: f32 = 20.0;

pub(super) fn words(text: impl Into<String>, size: f32, weight: Weight, colour: Rgb) -> Part {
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
    s.rect(area(x, y, w, 1.0), 0.0, theme::LINE);
}

/// About how wide `text` is: the drawing measures it, this only shares out the room beside it.
fn about_wide(text: &str, size: f32) -> f32 {
    text.chars().count() as f32 * size * 0.53
}

/// The name of a group or a section.
pub(super) fn heading(s: &mut Scene, x: f32, y: f32, text: &str) {
    s.text(x, y, text, 14.0, Weight::Semibold, theme::DEEP, Align::Left);
}

/// The light in a pane of black glass, as a picture.
pub(super) fn painted_glass(s: &mut Scene, pane: Area) {
    const WATER: Rgb = [0x2A, 0x8F, 0x9B];
    let (top, foot) = (Area { h: pane.h * 0.42, ..pane }, Area { y: pane.y + pane.h * 0.8, h: pane.h * 0.2, ..pane });
    s.shape(rounded(top, PANE_ROUND), Fill::falling(WATER, 0.24, 0.0));
    s.shape(rounded(foot, PANE_ROUND), Fill::falling(WATER, 0.0, 0.09));
    s.rim(pane, PANE_ROUND, 1.0);
}

/// The panel itself.
fn panel(card: bool) -> Scene {
    let mut s = Scene::new(if card { WITH_CARD } else { WIDTH }, HEIGHT);
    let [side, rows] = PANES.map(|pane| rounded(pane, PANE_ROUND));
    s.outline = both(side, &rows);
    // Solid: players leave the menu open for its figures, and glass would soften the game behind it in every frame. What
    // makes it look like glass is painted: light from under water at the top, a little of it again at the foot, the rim.
    s.veil = Some(Veil { x: [0.0, WIDTH], opacity: [1.0, 1.0] });
    s.glass = false;
    for pane in PANES {
        painted_glass(&mut s, pane);
    }
    s
}

fn wordmark(s: &mut Scene) {
    s.puppy(area(24.0, 26.0, 54.0, 54.0));
    s.text(88.0, 41.0, "Scuba", 19.0, Weight::Bold, theme::WHITE, Align::Left);
    s.text(88.0, 63.0, scuba_gpu::branding::BUILT_ON, 12.5, Weight::Regular, theme::DIM, Align::Left);
}

fn sidebar(s: &mut Scene, v: &View) {
    for &(first, key) in &SECTIONS {
        if first < v.categories.len() {
            heading(s, 28.0, category(first).y - 13.0, t(key));
        }
    }
    for (i, &(glyph, name, active, waits)) in v.categories.iter().enumerate() {
        let a = category(i);
        let field = area(a.x, a.y + 2.0, a.w, a.h - 4.0);
        let middle = a.y + a.h / 2.0;
        let (colour, weight) = match (active, v.in_side) {
            (true, true) => {
                s.drop(field, ROUND);
                (theme::INK, Weight::Bold)
            }
            (true, false) => {
                s.rect(field, ROUND, theme::LIFT);
                s.rim(field, ROUND, 0.8);
                (theme::GREEN, Weight::Semibold)
            }
            _ => (theme::TEXT, Weight::Regular),
        };
        s.text(39.0, middle, glyph.to_string(), 17.0, Weight::Icon, if active { colour } else { theme::DIM }, Align::Center);
        s.text_max(63.0, middle, name, 16.0, weight, colour, a.x + a.w - 63.0 - 24.0);
        if waits {
            s.rect(area(a.x + a.w - 22.0, middle - 4.0, 8.0, 8.0), 4.0, if active && v.in_side { theme::INK } else { theme::GREEN });
        }
    }
}

/// The last second as measured, under the categories: the frame rate first, large, and the others beside their names.
fn figures(s: &mut Scene, v: &View) {
    hairline(s, 28.0, FIGURES - 14.0, SIDE - 56.0);
    let mut y = FIGURES + 20.0;
    for (i, (name, value, colour)) in v.live.iter().enumerate() {
        if i == 0 && value.chars().all(|c| c.is_ascii_digit()) {
            s.flow(28.0, y, Align::Left, 6.0, vec![
                words(value.as_str(), 34.0, Weight::Display, *colour),
                Part::Unit { text: (*name).into(), size: 14.0, colour: theme::DIM, beside: 34.0 },
            ]);
            y += 36.0;
        } else {
            s.text(28.0, y, *name, 14.0, Weight::Regular, theme::DIM, Align::Left);
            ending(s, SIDE - 28.0, y, value, 14.0, *colour, 140.0);
            y += 24.0;
        }
    }
    // How the picture is made this run.
    let mut parts = Vec::new();
    for (i, (text, colour)) in v.chain.iter().enumerate() {
        if i > 0 {
            parts.push(words("\u{203A}", 12.0, Weight::Semibold, theme::DIM));
        }
        parts.push(words(text.as_str(), 12.0, Weight::Semibold, *colour));
    }
    s.flow(28.0, y.max(FIGURES + 104.0), Align::Left, 5.0, parts);
}

/// The category's name and what is in it; or, in place of that, what waits for a restart.
fn header(s: &mut Scene, v: &View) {
    s.text_max(LEFT, 44.0, v.title, 30.0, Weight::Display, theme::WHITE, 540.0);
    let y = 81.0;
    match &v.pending {
        Some(pending) => s.flow(LEFT, y, Align::Left, 8.0, vec![Part::Mark(theme::AMBER), words(pending.as_str(), 15.0, Weight::Semibold, theme::AMBER)]),
        None => s.text_max(LEFT, y, v.about_title, 15.0, Weight::Regular, theme::DIM, RIGHT - LEFT),
    }
    centred(s, close(), "\u{E711}", 14.0, Weight::Icon, theme::DIM, 0.0);
}

/// Room for a value's words where they are longer than the field.
const LONGEST: f32 = 330.0;

/// Whether the value asks for the longer field.
pub(super) fn is_long(r: &RowView) -> bool {
    r.arrows && about_wide(&r.value, 16.5) > FIELD[1] - FIELD[0] - 2.0 * GLYPH
}

/// Where the field of the row's value starts.
fn field_start(r: &RowView) -> f32 {
    if is_long(r) { LONG_FIELD } else { FIELD[0] }
}

/// Where the row's value starts: the row's own words end before it.
fn value_start(r: &RowView, selected: bool) -> f32 {
    match r.control {
        Control::Level(_) => if selected { RESET[0] } else { TRACK[0] },
        Control::Switch(_) if selected && !r.quiet => SIDES.x,
        Control::Switch(_) => SWITCH - 14.0 - about_wide(&r.value, 16.0),
        Control::Button => BUTTON,
        _ if r.rail.as_ref().is_some_and(|rail| rail.at.is_some()) => RIGHT,
        _ if r.editing || (selected && r.arrows) => field_start(r),
        Control::Share(_) | Control::Words => RIGHT - about_wide(&r.value, 16.5).min(LONGEST),
    }
}

/// The colours of what is drawn on a row.
struct Paint {
    /// Words, what is reached or on, what is not, and what lies on a thing that is on.
    text: Rgb,
    on: Rgb,
    off: Rgb,
    under: Rgb,
}

fn paint(r: &RowView, focused: bool) -> Paint {
    let text = if r.staged || r.editing {
        theme::BRIGHT
    } else if r.quiet && !focused {
        theme::DIM
    } else {
        theme::WHITE
    };
    Paint { text, on: if r.quiet && !focused { theme::DIM } else { theme::GREEN }, off: theme::TRACK, under: theme::INK }
}

/// A bar filled up to `part`, with a knob at its end where it can be moved.
fn bar(s: &mut Scene, x: [f32; 2], middle: f32, part: f32, p: &Paint, knob: bool) {
    let wide = x[1] - x[0];
    let end = x[0] + wide * part.clamp(0.0, 1.0);
    s.rect(area(x[0], middle - 3.0, wide, 6.0), 3.0, p.off);
    if end - x[0] >= 1.0 {
        s.rect(area(x[0], middle - 3.0, end - x[0], 6.0), 3.0, p.on);
    }
    if knob {
        s.rect(area(end - 9.0, middle - 9.0, 18.0, 18.0), 9.0, p.on);
    }
}

fn switch(s: &mut Scene, middle: f32, on: bool, p: &Paint) {
    let a = area(SWITCH, middle - 13.0, 50.0, 26.0);
    if on {
        s.rect(a, 13.0, p.on);
        s.rect(area(a.x + 27.0, a.y + 3.0, 20.0, 20.0), 10.0, p.under);
    } else {
        s.border(a, 13.0, 2.0, theme::RIM);
        s.rect(area(a.x + 6.0, a.y + 6.0, 14.0, 14.0), 7.0, theme::DIM);
    }
}

/// The two sides of the selected switch, the one it is on lit: left is off and right is on, as the arrows go.
fn sides(s: &mut Scene, middle: f32, on: bool) {
    let all = Area { y: middle - SIDES.h / 2.0, ..SIDES };
    s.rect(all, SIDES.h / 2.0, theme::TRACK);
    s.rim(all, SIDES.h / 2.0, 0.7);
    for (side, key) in [(false, "menu.choice.off"), (true, "menu.choice.on")] {
        let half = area(all.x + if side { all.w / 2.0 } else { 0.0 } + 3.0, all.y + 3.0, all.w / 2.0 - 6.0, all.h - 6.0);
        if side == on {
            s.drop(half, half.h / 2.0);
        }
        let (weight, colour) = if side == on { (Weight::Bold, theme::INK) } else { (Weight::Regular, theme::TEXT) };
        centred(s, half, t(key), 15.0, weight, colour, half.w - 6.0);
    }
}

/// The choices of the selected row side by side, the chosen one lit and the one in force with an edge.
fn rail(s: &mut Scene, a: Area, r: &Rail, places: Pills) {
    let top = a.y + PITCH - 4.0;
    let (mut first, mut last) = (usize::MAX, 0);
    for (i, x, w) in places.iter() {
        (first, last) = (first.min(i), i);
        let pill = area(x, top, w, PILL);
        let (weight, colour) = if r.at == Some(i) {
            s.drop(pill, PILL / 2.0);
            (Weight::Bold, theme::INK)
        } else {
            s.rect(pill, PILL / 2.0, theme::TRACK);
            if r.now == Some(i) {
                s.border(pill, PILL / 2.0, 1.5, theme::DEEP);
            }
            (Weight::Regular, theme::TEXT)
        };
        centred(s, pill, &r.items[i], if places.close { 14.0 } else { 15.0 }, weight, colour, w - if places.close { 8.0 } else { 14.0 });
    }
    // More of them on that side.
    let middle = top + PILL / 2.0;
    if first > 0 && first != usize::MAX {
        s.text(LEFT + 4.0, middle, "\u{E76B}", 13.0, Weight::Icon, theme::GREEN, Align::Center);
    }
    if last + 1 < r.items.len() {
        s.text(RIGHT - 4.0, middle, "\u{E76C}", 13.0, Weight::Icon, theme::GREEN, Align::Center);
    }
}

fn value(s: &mut Scene, middle: f32, r: &RowView, focused: bool) {
    // The lit choice under it says it.
    if r.rail.as_ref().is_some_and(|rail| rail.at.is_some()) {
        return;
    }
    let p = paint(r, focused);
    let field = r.editing || (focused && r.arrows);
    match r.control {
        Control::Level(part) => {
            bar(s, TRACK, middle, part, &p, true);
            let max = RIGHT - TRACK[1] - 16.0;
            let size = if about_wide(&r.value, 16.5) > max { 14.0 } else { 16.5 };
            ending(s, RIGHT, middle, &r.value, size, p.text, max);
            if focused {
                centred(s, area(RESET[0], middle - 15.0, RESET[1] - RESET[0], 30.0), "\u{E7A7}", 14.0, Weight::Icon, p.text, 0.0);
            }
        }
        Control::Switch(on) if focused && !r.quiet => sides(s, middle, on),
        Control::Switch(on) => {
            switch(s, middle, on, &p);
            ending(s, SWITCH - 14.0, middle, &r.value, 16.0, p.text, 180.0);
        }
        Control::Button => {
            let a = area(BUTTON, middle - 17.0, RIGHT - BUTTON, 34.0);
            if focused { s.drop(a, 17.0) } else { s.border(a, 17.0, 1.5, theme::RIM) }
            centred(s, a, &r.value, 15.0, Weight::Semibold, if focused { theme::INK } else { p.text }, a.w - 20.0);
        }
        Control::Words | Control::Share(_) if field => {
            let a = area(field_start(r), middle - 20.0, FIELD[1] - field_start(r), 40.0);
            if r.arrows {
                for (x, glyph) in [(a.x + ARROW / 2.0, "\u{E76B}"), (a.x + a.w - ARROW / 2.0, "\u{E76C}")] {
                    s.text(x, middle, glyph, 14.0, Weight::Icon, p.text, Align::Center);
                }
            }
            if let Control::Share(part) = r.control {
                bar(s, [a.x + ARROW, a.x + a.w - ARROW], middle + 16.0, part, &p, false);
            }
            let max = a.w - 2.0 * if r.arrows { GLYPH } else { 16.0 };
            let size = if about_wide(&r.value, 16.5) > max { 14.0 } else { 16.5 };
            centred(s, Area { y: a.y - if matches!(r.control, Control::Share(_)) { 3.0 } else { 0.0 }, ..a }, &r.value, size, Weight::Bold, p.text, max);
        }
        Control::Share(_) | Control::Words => ending(s, RIGHT, middle, &r.value, 16.5, p.text, LONGEST),
    }
}

/// A row; `focused` where it has the focus, `marked` where it would once the categories let go of it.
fn row(s: &mut Scene, a: Area, r: &RowView, focused: bool, marked: bool, places: Pills) {
    let middle = a.y + PITCH / 2.0;
    if let Some(group) = r.group {
        heading(s, LEFT, a.y - 13.0, group);
    }
    if focused {
        let field = area(a.x, a.y + 1.0, a.w, a.h - 2.0);
        s.rect(field, ROUND, theme::LIFT);
        s.shape(rounded(field, ROUND), Fill::falling(theme::GREEN, 0.16, 0.02));
        s.rim(field, ROUND, 1.0);
        s.border(field, ROUND, 2.0, if r.editing { theme::WHITE } else { theme::GREEN });
    } else if marked {
        s.rect(area(a.x, a.y + 1.0, a.w, a.h - 2.0), ROUND, theme::LIFT);
        s.rim(area(a.x, a.y + 1.0, a.w, a.h - 2.0), ROUND, 0.8);
    } else {
        hairline(s, LEFT, a.y + a.h - 1.0, RIGHT - LEFT);
    }
    let (weight, colour) = if focused { (Weight::Bold, theme::WHITE) } else { (Weight::Regular, if r.quiet { theme::DIM } else { theme::TEXT }) };
    const BETWEEN: f32 = 12.0;
    let mut max = value_start(r, focused) - LEFT - 16.0;
    let tag = r.tag.map(|(text, colour)| {
        max -= text.chars().count() as f32 * 7.2 + BETWEEN;
        Part::Text { text: text.to_owned(), size: 13.0, weight: Weight::Semibold, colour, spacing: 0.0 }
    });
    let was = r.was.as_ref().and_then(|was| {
        let text = say("menu.was", &[was]);
        let wide = about_wide(&text, 13.0).min(190.0) + BETWEEN;
        // Beside a slider there is less room: its name goes first.
        if matches!(r.control, Control::Level(_)) && about_wide(&r.label, 17.0) > max - wide {
            return None;
        }
        max -= wide;
        Some(Part::Cut { text, size: 13.0, weight: Weight::Regular, colour: theme::TEXT, max: 190.0 })
    });
    let label = Part::Cut { text: r.label.clone(), size: 17.0, weight, colour, max: max.max(60.0) };
    s.flow(LEFT, middle, Align::Left, BETWEEN, [label].into_iter().chain(was).chain(tag).collect());
    value(s, middle, r, focused);
    if let Some(choices) = r.rail.as_ref().filter(|_| focused || marked) {
        rail(s, a, choices, places);
    }
}

/// What the selected row does: under the rows, each piece where the one before it ends.
fn help(s: &mut Scene, h: &Help) {
    const WIDE: f32 = RIGHT - LEFT;
    let box_ = area(ROW[0], HELP[0], ROW[1] - ROW[0], HELP[1] - HELP[0]);
    s.rect(box_, ROUND, theme::LIFT);
    s.rim(box_, ROUND, 0.8);
    let mut blocks = Vec::new();
    let mut say = |text: &str, size: f32, weight: Weight, colour: Rgb, lines: usize| {
        blocks.push(Block::Words { text: text.into(), size, weight, colour, lines });
    };
    if !h.about.is_empty() {
        say(&h.about, 15.5, Weight::Regular, theme::TEXT, if h.reason.is_some() { 3 } else { 4 });
    } else if !h.name.is_empty() {
        say(&h.name, 15.5, Weight::Semibold, theme::WHITE, 1);
    }
    if let Some((text, colour)) = &h.reason {
        say(text, 14.5, Weight::Semibold, *colour, 2);
    }
    if !blocks.is_empty() {
        blocks.push(Block::Space(4.0));
    }
    let mut runs = Vec::new();
    if !h.card {
        for (name, value, colour) in &h.facts {
            runs.push(vec![
                words(name.as_str(), 14.0, Weight::Regular, theme::DIM),
                Part::Cut { text: value.clone(), size: 14.0, weight: Weight::Semibold, colour: *colour, max: 280.0 },
            ]);
        }
    }
    // A short one goes on beside the facts, a long one over them. There may be no room for all: what is left out is
    // a fact then.
    let (short, long): (Vec<_>, Vec<_>) = h.effect.iter().partition(|(text, _)| text.chars().count() < 60);
    for (text, colour) in short {
        runs.insert(0, vec![words(text.as_str(), 14.0, Weight::Semibold, *colour)]);
    }
    for (text, colour) in long {
        blocks.push(Block::Words { text: text.clone(), size: 14.0, weight: Weight::Semibold, colour: *colour, lines: 3 });
    }
    if !runs.is_empty() {
        blocks.push(Block::Runs { runs, gap: 22.0 });
    }
    if let Some((text, colour)) = h.status.as_ref().filter(|_| !h.card) {
        blocks.push(Block::Words { text: text.clone(), size: 14.0, weight: Weight::Regular, colour: *colour, lines: 3 });
    }
    s.stack(area(LEFT, HELP[0] + 12.0, WIDE, HELP[1] - HELP[0] - 20.0), 21.0, blocks);
}

/// The text's lines in `width` at `size`, about, and rather one more: how much of the card they are given.
pub(super) fn lines(text: &str, width: f32, size: f32) -> usize {
    (about_wide(text, size) * 0.92 / width + 0.2).ceil() as usize
}

/// The table beside the panel.
fn card(s: &mut Scene, h: &Help) {
    const PAD: f32 = 26.0;
    const LINE: f32 = 27.0;
    const NOTE: f32 = 20.0;
    const X: f32 = WIDTH + CARD_GAP;
    let wide = CARD - 2.0 * PAD;
    let table = CARD_AT + 50.0;
    let pairs = h.pairs.get(1..).unwrap_or_default();
    let rows = if pairs.is_empty() { h.facts.len() } else { pairs.len() };
    let under = table + LINE * rows as f32;
    let note = h.status.as_ref().map_or(0, |(text, _)| lines(text, wide, 14.0).min(8)) as f32 * NOTE;
    let end = under + if note > 0.0 { 12.0 + note } else { 0.0 } + 18.0;
    let pane = area(X, CARD_AT, CARD, end - CARD_AT);
    s.aside = rounded(pane, PANE_ROUND);
    painted_glass(s, pane);
    let title = CARD_AT + 28.0;
    heading(s, X + PAD, title, t("menu.card.details"));
    /// Where each column of a comparison ends.
    const COLUMNS: [f32; 3] = [0.58, 0.77, 1.0];
    let column = |s: &mut Scene, y: f32, i: usize, text: &str, colour: Rgb| {
        ending(s, X + PAD + wide * COLUMNS[i], y, text, 14.0, colour, 0.0);
    };
    if let Some((_, first, second, ..)) = h.pairs.first() {
        column(s, title, 0, first, theme::GREEN);
        column(s, title, 1, second, theme::BRIGHT);
    }
    for (i, (name, first, second, change, colour)) in pairs.iter().enumerate() {
        let y = table + LINE * (i as f32 + 0.5);
        hairline(s, X + PAD, y - LINE / 2.0, wide);
        s.text_max(X + PAD, y, name.as_str(), 14.0, Weight::Regular, theme::DIM, wide * 0.43);
        column(s, y, 0, first, theme::TEXT);
        column(s, y, 1, second, theme::WHITE);
        column(s, y, 2, change, *colour);
    }
    for (i, (name, value, colour)) in h.facts.iter().enumerate().filter(|_| pairs.is_empty()) {
        let y = table + LINE * (i as f32 + 0.5);
        hairline(s, X + PAD, y - LINE / 2.0, wide);
        s.text_max(X + PAD, y, name.as_str(), 14.0, Weight::Regular, theme::DIM, wide * 0.54);
        ending(s, X + PAD + wide, y, value, 14.0, *colour, wide * 0.44);
    }
    if let Some((text, colour)) = &h.status {
        let y = under + 12.0;
        let block = Block::Words { text: text.clone(), size: 14.0, weight: Weight::Regular, colour: *colour, lines: 8 };
        s.stack(area(X + PAD, y, wide, note), NOTE, vec![block]);
    }
}

/// A key or a button as it is drawn: a pad's own as its face.
fn key(name: &'static str, size: f32) -> Part {
    let face = match name {
        "A" | "B" | "X" | "Y" => Face::Letter(name.chars().next().unwrap_or('A')),
        CROSS => Face::Cross,
        CIRCLE => Face::Circle,
        SQUARE => Face::Square,
        TRIANGLE => Face::Triangle,
        _ => return Part::Key { text: name.into(), size },
    };
    Part::Face { face, size }
}

/// The four of a PlayStation's pad, as the hints name them.
pub(super) const CROSS: &str = "cross";
pub(super) const CIRCLE: &str = "circle";
pub(super) const SQUARE: &str = "square";
pub(super) const TRIANGLE: &str = "triangle";

pub(super) fn button(s: &mut Scene, a: Area, text: &str, focused: bool, usable: bool, main: bool, hint: Option<&'static str>) {
    let round = a.h / 2.0;
    let (colour, weight) = if usable && (focused || main) {
        s.drop(a, round);
        (theme::INK, Weight::Bold)
    } else if usable {
        s.rect(a, round, theme::LIFT);
        s.rim(a, round, 1.0);
        (theme::WHITE, Weight::Semibold)
    } else {
        s.border(a, round, 1.0, theme::LINE);
        (theme::DIM, Weight::Regular)
    };
    if focused && main {
        s.border(area(a.x - 4.0, a.y - 4.0, a.w + 8.0, a.h + 8.0), round + 4.0, 2.0, theme::WHITE);
    }
    match hint.filter(|_| usable) {
        Some(name) => s.flow(a.x + a.w / 2.0, a.y + a.h / 2.0, Align::Center, 9.0, vec![
            key(name, 14.0),
            Part::Cut { text: text.to_owned(), size: 15.0, weight, colour, max: a.w - 92.0 },
        ]),
        None => centred(s, a, text, 15.0, weight, colour, a.w - 18.0),
    }
}

fn actions(s: &mut Scene, v: &View) {
    for (i, action) in v.actions.iter().enumerate() {
        let hint = Some(v.apply_key).filter(|key| i == 0 && !key.is_empty());
        button(s, action_area(i), &action.text, v.action == Some(i), action.usable, action.main, hint);
    }
    if let Some(note) = &v.note {
        s.text_max(LEFT, NOTE, note.as_str(), 15.0, Weight::Semibold, theme::BRIGHT, RIGHT - LEFT);
    }
}

fn footer(s: &mut Scene, v: &View) {
    let run = |&(name, what): &(&'static str, &'static str)| vec![key(name, 14.0), words(what, 14.0, Weight::Regular, theme::TEXT)];
    s.stack(area(LEFT, KEYS, RIGHT - LEFT + 16.0, 28.0), 28.0, vec![Block::Runs { runs: v.hints.iter().map(run).collect(), gap: 18.0 }]);
}

fn dialog(s: &mut Scene, d: &DialogView) {
    let [from, to] = DIALOG_WORDS;
    // What is under it waits for the answer.
    let all = [[0.0, 0.0], [s.width, 0.0], [s.width, HEIGHT], [0.0, HEIGHT]];
    s.shape(all.into(), Fill::veil(theme::EDGE, 0.72));
    s.rect(DIALOG, PANE_ROUND, theme::SOLID);
    s.border(DIALOG, PANE_ROUND, 1.0, theme::RIM);
    s.rim(DIALOG, PANE_ROUND, 1.4);
    s.text_max(from, DIALOG.y + 46.0, d.title.as_str(), 24.0, Weight::Display, theme::WHITE, to - from);
    s.stack(area(from, DIALOG.y + 76.0, to - from, 120.0), 24.0, vec![Block::Words {
        text: d.about.clone(),
        size: 16.0,
        weight: Weight::Regular,
        colour: theme::TEXT,
        lines: 5,
    }]);
    for (i, text) in d.buttons.iter().enumerate() {
        button(s, button_area(i, d.buttons.len()), text, d.at == i, true, false, None);
    }
}

/// The menu as `v` has it, everything where `shown` says it is.
pub(super) fn draw(v: &View, shown: Shown) -> Scene {
    let mut s = panel(v.help.card);
    wordmark(&mut s);
    sidebar(&mut s, v);
    figures(&mut s, v);
    header(&mut s, v);
    for (slot, r) in v.rows.iter().enumerate() {
        let selected = v.selected == Some(v.first + slot);
        row(&mut s, row_area(slot, shown), r, selected && !v.in_side, selected && v.in_side, shown.pills);
    }
    if v.total > v.rows.len() {
        let track = area(960.0, ROWS[0] + FIRST_HEAD, 4.0, ROWS[1] - ROWS[0] - FIRST_HEAD);
        let of = |rows: usize| track.h * rows as f32 / v.total as f32;
        s.rect(track, 2.0, theme::TRACK);
        s.rect(Area { y: track.y + of(v.first), h: of(v.rows.len()), ..track }, 2.0, theme::RIM);
    }
    help(&mut s, &v.help);
    actions(&mut s, v);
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
    fn the_mark_and_its_name_are_in_the_side_bar_over_the_categories() {
        let mut s = Scene::new(WIDTH, HEIGHT);
        wordmark(&mut s);
        let mark = s.items.iter().find_map(|i| if let Item::Puppy { area } = i { Some(*area) } else { None }).expect("the puppy");
        assert!(mark.x + mark.w < 88.0 && mark.y + mark.h < CATEGORY_AT);
        assert!(s.texts().starts_with("Scuba\n") && s.texts().contains("Scuba"), "{}", s.texts());
    }

    /// Nothing overlaps, and nothing goes past the panel's side.
    #[test]
    fn the_zones_do_not_overlap() {
        let ends = |a: Area| a.x + a.w < WIDTH;
        assert!(ends(close()) && close().y + close().h < ROWS[0]);
        let n = super::super::rows::PAGES.len();
        assert!((1..n).all(|i| category(i - 1).y + CATEGORY_PITCH <= category(i).y));
        let last = category(n - 1);
        assert!(last.y + last.h <= FIGURES - 14.0, "{}", last.y + last.h);
        assert!(SIDE < ROW[0] && ROW[0] < LEFT && RIGHT < ROW[1] && ROW[1] < WIDTH);
        assert!(ROWS[1] <= HELP[0] && HELP[1] <= ACTIONS);
        assert!(LEFT < RESET[0] && RESET[1] < TRACK[0] && TRACK[1] < RIGHT && LEFT < FIELD[0] && FIELD[0] + 2.0 * ARROW < FIELD[1] && FIELD[1] <= ROW[1]);
        // A drag starts a little before the track.
        assert!(RESET[1] + 4.0 <= TRACK[0] - super::super::mouse::NEAR && LEFT < LONG_FIELD && LONG_FIELD < FIELD[0]);
        let all: Vec<Area> = (0..4).map(action_area).collect();
        assert!(all.windows(2).all(|a| a[0].x + a[0].w < a[1].x), "{all:?}");
        assert!(all.iter().all(|&a| a.x >= ROW[0] && a.x + a.w <= ROW[1] + 0.01 && a.y + a.h < NOTE), "{all:?}");
        for of in 1..=3 {
            let all: Vec<Area> = (0..of).map(|i| button_area(i, of)).collect();
            assert!(all.windows(2).all(|a| a[0].x + a[0].w < a[1].x) && all.iter().all(|&a| a.x + a.w <= DIALOG.x + DIALOG.w), "{all:?}");
        }
        assert!(DIALOG.x > PANES[1].x && DIALOG.x + DIALOG.w < PANES[1].x + PANES[1].w, "whole in its pane");
        assert!(WIDTH + CARD_GAP + CARD <= WITH_CARD);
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
                    let last = row_area(count - 1, Shown { heads, rail_slot: Some(0), ..Shown::default() });
                    assert!(last.y + last.h <= ROWS[1] + 0.01, "{first} {count}: {}", last.y + last.h);
                    top = first;
                }
            }
        }
        // Scrolled down, and then only four rows are left.
        assert_eq!(window(&[false; 4], 60, 60), (0, 4));
        assert_eq!(window(&[], 3, 5), (0, 0));
        let (first, count) = window(&[false; 80], 60, 79);
        assert_eq!((first + count, count), (80, ((ROWS[1] - ROWS[0] - RAIL) / PITCH) as usize), "the last one at the end of the room");
    }

    #[test]
    fn a_question_takes_every_click() {
        let shown = Shown { categories: 14, rows: 11, buttons: 2, heads: 1, arrows: 1 << 3, actions: 4, ..Shown::default() };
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

    /// The chosen one is always among those shown, all of them are where they fit, and none passes the row's end.
    #[test]
    fn the_choices_have_room_around_the_chosen_one() {
        for n in [2, 5, 7, 12, 62] {
            for at in 0..n {
                let items: Vec<String> = (0..n).map(|i| if n < 12 { "Performance".to_owned() } else { format!("{}", 60 + i) }).collect();
                let shown: Vec<(usize, f32, f32)> = pills(&Rail { items, at: Some(at), now: None }).iter().collect();
                assert!(shown.iter().any(|(i, ..)| *i == at), "{n} {at}");
                assert!(n > 5 || shown.len() == n || n == 5 && shown.len() >= 4, "{n}: {}", shown.len());
                assert!(shown.windows(2).all(|two| two[0].1 + two[0].2 < two[1].1), "{shown:?}");
                assert!(shown.iter().all(|(_, x, w)| *x >= LEFT && x + w <= RIGHT), "{shown:?}");
            }
        }
    }

    /// A row is found where it is drawn, whatever headings are over it.
    #[test]
    fn the_mouse_finds_each_row_where_it_is_drawn() {
        let shown = Shown { rows: 10, heads: 0b1_0010_1001, ..Shown::default() };
        let mut before = ROWS[0];
        for slot in 0..shown.rows {
            let a = row_area(slot, shown);
            assert!(a.y >= before, "{slot}");
            before = a.y + a.h;
            assert_eq!(hit([LEFT, a.y + 1.0], shown), Some(Hit::Row(slot, Spot::Body)));
            assert_eq!(hit([LEFT, a.y + a.h - 1.0], shown), Some(Hit::Row(slot, Spot::Body)));
        }
    }
}
