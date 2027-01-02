//! What the mods that are on answer to, for a player who never used one: a card for each new mod, once, when the game is
//! really being played, and all of them again from "Mod controls".
//!
//! The launcher writes them (`SCUBA_MOD_GUIDE`, its `modlist.rs`), one thing a line, the line's first word saying what:
//! `mod <id>` begins one, then `name`, `about`, `how` (what to do first), `key <keyboard>\t<controller>\t<what it does>`,
//! `note`, and `takes <key>` for a key of Scuba's that is the mod's while it is on. The ids that were shown go in
//! `guide-seen.txt` beside that file; the launcher takes one out again when its mod is turned off.

use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use scuba_gpu::overlay::scuba as panel;
use scuba_gpu::overlay::scuba::scene::{Align, Area, Block, Part, Scene, Veil, Weight, area, rounded};
use scuba_gpu::overlay::scuba::theme;

use super::view::{self, button, heading, lines, painted_glass, words};
use super::words::{say, t};
use super::{APPLY, BACK, BACK_SOURCES, CONFIRM, Device, LEFT, Menu, NEXT_PAGE, OPEN, PREV_PAGE, Poll, REFRESH, RIGHT, pages, stable};

const HEAD: &str = "scuba-mod-guide 1";
const MOST: u64 = 1 << 20;
/// Play without a break before a card comes over it.
const SETTLED: Duration = Duration::from_secs(4);
/// A press this soon after a card came up by itself was meant for the game.
const DEAF: Duration = Duration::from_millis(1200);

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Entry {
    id: String,
    name: String,
    about: String,
    how: String,
    /// On the keyboard, on a controller, what it does.
    keys: Vec<[String; 3]>,
    note: String,
    takes: Vec<u8>,
}

fn parse(text: &str) -> Vec<Entry> {
    let mut lines = text.lines();
    if lines.next() != Some(HEAD) {
        return Vec::new();
    }
    let mut out: Vec<Entry> = Vec::new();
    for line in lines {
        let (what, rest) = line.split_once(' ').unwrap_or((line, ""));
        if what == "mod" {
            out.push(Entry { id: rest.to_owned(), ..Entry::default() });
            continue;
        }
        let Some(entry) = out.last_mut() else { continue };
        match what {
            "name" => entry.name = rest.to_owned(),
            "about" => entry.about = rest.to_owned(),
            "how" => entry.how = rest.to_owned(),
            "note" => entry.note = rest.to_owned(),
            "takes" => entry.takes.extend(crate::modules::gameinput::mouse::parse_vk(rest)),
            "key" => {
                let mut parts = rest.split('\t').map(str::to_owned);
                if let (Some(key), Some(pad), Some(does)) = (parts.next(), parts.next(), parts.next()) {
                    entry.keys.push([key, pad, does]);
                }
            }
            // Of a newer launcher.
            _ => {}
        }
    }
    out.retain(|entry| !entry.id.is_empty() && !entry.name.is_empty());
    out
}

fn file() -> Option<PathBuf> {
    std::env::var_os("SCUBA_MOD_GUIDE").filter(|path| !path.is_empty()).map(PathBuf::from)
}

fn read(path: &std::path::Path) -> String {
    match std::fs::metadata(path) {
        Ok(meta) if meta.len() <= MOST => std::fs::read_to_string(path).unwrap_or_default(),
        _ => String::new(),
    }
}

/// The mods that are on, as this run began.
fn entries() -> &'static [Entry] {
    static ENTRIES: OnceLock<Vec<Entry>> = OnceLock::new();
    ENTRIES.get_or_init(|| file().map(|path| parse(&read(&path))).unwrap_or_default())
}

/// A mod that is on has `vk`, which Scuba leaves to it.
pub(crate) fn is_a_mods(vk: u8) -> bool {
    entries().iter().any(|entry| entry.takes.contains(&vk))
}

/// Whether there is anything to show.
pub(super) fn there() -> bool {
    !entries().is_empty()
}

#[derive(Default)]
pub(super) struct Guide {
    /// The mods not shown yet, by their place in [`entries`]; `None` before the first look.
    fresh: Option<Vec<usize>>,
    playing: Option<Instant>,
    looked: Option<Instant>,
    shown: Option<Shown>,
}

struct Shown {
    list: Vec<usize>,
    at: usize,
    /// It came by itself, over the game.
    first: bool,
    since: Instant,
    buttons: Vec<(Area, Do)>,
    /// The button under the cursor, and the one the left button went down on.
    over: Option<Do>,
    down: Option<Do>,
    held: bool,
    drawn: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Do {
    Previous,
    /// The next one; after the last, the game.
    Next,
    Close,
}

impl Guide {
    pub(super) fn is_shown(&self) -> bool {
        self.shown.is_some()
    }
}

fn seen_file() -> Option<PathBuf> {
    file().map(|path| path.with_file_name("guide-seen.txt"))
}

/// Keeps that these were shown. One that cannot be kept is shown again with the next start, which does no harm.
fn saw(ids: &[&str]) {
    let Some(path) = seen_file() else { return };
    let before = read(&path);
    let new: String = ids.iter().filter(|id| !before.lines().any(|line| line == **id)).map(|id| format!("{id}\n")).collect();
    if new.is_empty() {
        return;
    }
    let kept = std::fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut file| file.write_all(new.as_bytes()));
    if let Err(e) = kept {
        tracing::warn!(%e, "mod guide: what was shown is not kept");
    }
}

/// Once a second while nothing of the menu is open: the cards of new mods, when the game has been played for a moment.
pub(super) fn tick(menu: &mut Menu) {
    let now = Instant::now();
    if menu.guide.looked.is_some_and(|at| now.saturating_duration_since(at) < Duration::from_secs(1)) {
        return;
    }
    menu.guide.looked = Some(now);
    if menu.guide.fresh.as_ref().is_some_and(Vec::is_empty) || !there() {
        return;
    }
    let playing = !menu.open && !crate::benchmark::running() && stable::is_play_now();
    step(menu, playing, now);
}

pub(super) fn step(menu: &mut Menu, playing: bool, now: Instant) {
    if !playing {
        menu.guide.playing = None;
        return;
    }
    if now.saturating_duration_since(*menu.guide.playing.get_or_insert(now)) < SETTLED {
        return;
    }
    let fresh = menu.guide.fresh.take().unwrap_or_else(|| {
        let seen = seen_file().map(|path| read(&path)).unwrap_or_default();
        entries().iter().enumerate().filter(|(_, entry)| !seen.lines().any(|id| id == entry.id)).map(|(i, _)| i).collect()
    });
    menu.guide.fresh = Some(Vec::new());
    if !fresh.is_empty() {
        show(menu, fresh, true, now);
    }
}

/// All of them, from the menu.
pub(super) fn open_all(menu: &mut Menu) {
    if there() {
        show(menu, (0..entries().len()).collect(), false, Instant::now());
    }
}

fn show(menu: &mut Menu, list: Vec<usize>, first: bool, since: Instant) {
    menu.guide.shown = Some(Shown { list, at: 0, first, since, buttons: Vec::new(), over: None, down: None, held: true, drawn: None });
    OPEN.store(true, std::sync::atomic::Ordering::Release);
    draw(menu);
}

/// One poll while the cards are up: they have all of it. `pressed`: the menu's actions that went down with it.
pub(super) fn poll(menu: &mut Menu, poll: &Poll, pressed: u32) {
    let Some(shown) = &mut menu.guide.shown else { return };
    let now = Instant::now();
    let mut what = None;
    let point = poll.pointer.and_then(|[x, y]| panel::scene_point(x, y));
    let over = point.and_then(|[x, y]| {
        shown.buttons.iter().find(|(a, _)| x >= a.x && x < a.x + a.w && y >= a.y && y < a.y + a.h).map(|(_, what)| *what)
    });
    let moved = std::mem::replace(&mut shown.over, over) != over;
    let down = poll.buttons[0];
    if down && !shown.held {
        shown.down = over;
    } else if !down && shown.held {
        what = shown.down.take().filter(|pressed| Some(*pressed) == over);
    }
    shown.held = down;
    if pressed & BACK != 0 {
        what = Some(Do::Close);
    } else if pressed & (CONFIRM | RIGHT | NEXT_PAGE | APPLY) != 0 {
        // The arrow alone does not leave the last one.
        let last = shown.at + 1 == shown.list.len();
        what = Some(Do::Next).filter(|_| !last || pressed & (CONFIRM | APPLY) != 0);
    } else if pressed & (LEFT | PREV_PAGE) != 0 {
        what = Some(Do::Previous);
    }
    if shown.first && now.saturating_duration_since(shown.since) < DEAF {
        what = None;
    }
    let due = shown.drawn.is_none_or(|at| now.saturating_duration_since(at) >= REFRESH);
    match what {
        Some(Do::Previous) => shown.at = shown.at.saturating_sub(1),
        Some(Do::Next) if shown.at + 1 < shown.list.len() => shown.at += 1,
        Some(Do::Next | Do::Close) => return close(menu, BACK_SOURCES | CONFIRM | APPLY),
        None if !moved && !due => return,
        None => {}
    }
    draw(menu);
}

/// Back to the menu it was asked from, or to the game; `sources` are the presses that did it. Whoever leaves the cards
/// has seen them: they are under "Mod controls" too.
pub(super) fn close(menu: &mut Menu, sources: u32) {
    let Some(shown) = menu.guide.shown.take() else { return };
    saw(&shown.list.iter().map(|&i| entries()[i].id.as_str()).collect::<Vec<_>>());
    if menu.open {
        menu.mouse.forget_press();
        menu.show();
    } else {
        menu.close_with(sources);
    }
}

fn draw(menu: &mut Menu) {
    let device = menu.device;
    let menu_key = super::super::own::get("menu_key");
    let Some(shown) = &mut menu.guide.shown else { return };
    let (scene, buttons) = scene(&entries()[shown.list[shown.at]], shown.at, shown.list.len(), shown.first, shown.over, device, menu_key);
    shown.buttons = buttons;
    shown.drawn = Some(Instant::now());
    panel::show_menu(scene);
}

/// As if the cards had been up for a while.
#[cfg(test)]
pub(super) fn settle(menu: &mut Menu) {
    if let Some(shown) = &mut menu.guide.shown {
        shown.since = Instant::now().checked_sub(DEAF).unwrap_or(shown.since);
        shown.first = false;
    }
}

// ---- The card ----------------------------------------------------------------------

const PANE_X: f32 = 24.0;
const WIDE: f32 = 880.0;
const FROM: f32 = PANE_X + 44.0;
const ROOM: f32 = WIDE - 88.0;
/// Where the columns of the keys begin: what one does, the keyboard, the controller.
const COLUMNS: [f32; 3] = [FROM, FROM + 300.0, FROM + 546.0];
const LINE: f32 = 27.0;
const ROW: f32 = 39.0;

/// A controller's button as the pad in the player's hands has it.
fn on_pad(text: &str, playstation: bool) -> String {
    renamed(text, if playstation { 11 } else { 0 })
}

/// The first `of` names, which are no letters of the keyboard up to the fourth.
fn renamed(text: &str, of: usize) -> String {
    const NAMES: [(&str, &str); 11] = [
        ("LB", "L1"), ("RB", "R1"), ("LT", "L2"), ("RT", "R2"), ("A", "Cross"), ("B", "Circle"),
        ("X", "Square"), ("Y", "Triangle"), ("View", "Create"), ("Menu", "Options"), ("Start", "Options"),
    ];
    text.split(' ')
        .map(|word| {
            let bare = word.trim_end_matches([',', '.']);
            NAMES[..of].iter().find(|(name, _)| *name == bare).map_or(word.to_owned(), |(_, other)| format!("{other}{}", &word[bare.len()..]))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// "LB + D-pad right, held": the keys as keycaps, and the rest as words.
fn caps(text: &str) -> Vec<Part> {
    if text.is_empty() {
        return vec![words("\u{2013}", 15.0, Weight::Regular, theme::DIM)];
    }
    let (keys, rest) = match text.split_once(", ") {
        Some((keys, rest)) => (keys, Some(rest)),
        None => text.strip_suffix(" twice").map_or((text, None), |keys| (keys, Some("twice"))),
    };
    let mut out = Vec::new();
    for part in keys.split(' ').fold(Vec::<String>::new(), |mut all, word| {
        match all.last_mut() {
            Some(last) if !matches!(word, "+" | "/") && !matches!(last.as_str(), "+" | "/") => *last += &format!(" {word}"),
            _ => all.push(word.to_owned()),
        }
        all
    }) {
        out.push(match part.as_str() {
            "+" | "/" => words(part, 14.0, Weight::Regular, theme::DIM),
            _ => Part::Key { text: part, size: 14.0 },
        });
    }
    out.extend(rest.map(|rest| words(rest, 14.0, Weight::Regular, theme::TEXT)));
    out
}

fn scene(entry: &Entry, at: usize, of: usize, first: bool, over: Option<Do>, device: Device, menu_key: &'static str) -> (Scene, Vec<(Area, Do)>) {
    let playstation = pages::playstation();
    let how_to = renamed(&entry.how, if playstation { 4 } else { 0 });
    let paragraph = |text: &str, size: f32, colour, most: usize| Block::Words { text: text.to_owned(), size, weight: Weight::Regular, colour, lines: most };
    let tall = |text: &str, size: f32, most: usize| lines(text, ROOM, size).clamp(1, most) as f32 * LINE;
    let (about, how, note) = (tall(&entry.about, 17.0, 2), tall(&how_to, 19.0, 5), if entry.note.is_empty() { 0.0 } else { tall(&entry.note, 15.5, 2) + 18.0 });
    let keys = if entry.keys.is_empty() { 0.0 } else { 62.0 + ROW * entry.keys.len() as f32 };
    let high = 138.0 + about + 52.0 + how + keys + note + 148.0;
    let pane = area(PANE_X, ((view::HEIGHT - high) / 2.0).max(14.0), WIDE, high);

    let mut s = Scene::new(PANE_X + WIDE + 12.0, view::HEIGHT);
    s.outline = rounded(pane, view::PANE_ROUND);
    s.veil = Some(Veil { x: [0.0, s.width], opacity: [1.0, 1.0] });
    painted_glass(&mut s, pane);

    let mut y = pane.y + 50.0;
    s.puppy(area(FROM, y - 22.0, 44.0, 44.0));
    s.text(FROM + 58.0, y, t(if first { "guide.new" } else { "guide.all" }), 16.0, Weight::Semibold, theme::DEEP, Align::Left);
    if of > 1 {
        s.text(FROM + ROOM, y, say("guide.count", &[&(at + 1), &of]), 15.0, Weight::Regular, theme::DIM, Align::Right);
    }
    y += 62.0;
    s.text_max(FROM, y, entry.name.as_str(), 34.0, Weight::Display, theme::WHITE, ROOM);
    y += 28.0;
    s.stack(area(FROM, y, ROOM, about + 2.0), LINE, vec![paragraph(&entry.about, 17.0, theme::TEXT, 2)]);
    y += about + 26.0;
    heading(&mut s, FROM, y, t("guide.start"));
    y += 16.0;
    s.stack(area(FROM, y, ROOM, how + 2.0), LINE, vec![paragraph(&how_to, 19.0, theme::WHITE, 5)]);
    y += how;
    if !entry.keys.is_empty() {
        y += 32.0;
        for (x, name) in COLUMNS.into_iter().zip(["guide.keys", "guide.keyboard", "guide.controller"]) {
            heading(&mut s, x, y, t(name));
        }
        y += 12.0;
        for [key, pad, does] in &entry.keys {
            s.rect(area(FROM, y, ROOM, 1.0), 0.0, theme::LINE);
            let middle = y + ROW / 2.0;
            s.text_max(COLUMNS[0], middle, does.as_str(), 16.0, Weight::Semibold, theme::TEXT, COLUMNS[1] - COLUMNS[0] - 14.0);
            s.flow(COLUMNS[1], middle, Align::Left, 6.0, caps(key));
            s.flow(COLUMNS[2], middle, Align::Left, 6.0, caps(&on_pad(pad, playstation)));
            y += ROW;
        }
        y += 18.0;
    }
    if !entry.note.is_empty() {
        y += 14.0;
        s.stack(area(FROM, y, ROOM, note), LINE, vec![paragraph(&entry.note, 15.5, theme::AMBER, 2)]);
    }

    let foot = pane.y + pane.h - 104.0;
    let last = at + 1 == of;
    let pad = device == Device::Pad;
    let by = |on_pad: &'static str, on_keys: &'static str| if pad { on_pad } else { on_keys };
    let next = t(match (last, first) {
        (false, _) => "guide.next",
        (true, true) => "guide.play",
        (true, false) => "guide.done",
    });
    let mut buttons = vec![(area(FROM, foot, 300.0, 50.0), Do::Next)];
    button(&mut s, buttons[0].0, next, over == Some(Do::Next), true, true, Some(by(pages::confirm_face(), "Enter")));
    if at > 0 {
        let a = area(FROM + 314.0, foot, 200.0, 50.0);
        button(&mut s, a, t("guide.previous"), over == Some(Do::Previous), true, false, None);
        buttons.push((a, Do::Previous));
    }
    if !last {
        let a = area(FROM + ROOM - 250.0, foot, 250.0, 50.0);
        button(&mut s, a, t(if first { "guide.skip" } else { "guide.done" }), over == Some(Do::Close), true, false, Some(by(pages::back_face(), "Esc")));
        buttons.push((a, Do::Close));
    }
    let opens = if pad { say("guide.again", &[&pages::chord_name()]) } else { say("guide.again", &[&menu_key]) };
    s.flow(FROM, foot + 76.0, Align::Left, 8.0, vec![Part::Cut { text: opens, size: 14.0, weight: Weight::Regular, colour: theme::DIM, max: ROOM }]);
    (s, buttons)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in super::super) const TEXT: &str = "scuba-mod-guide 1\nmod vironman\nname VIronMan\nabout A Mark 85 suit that flies.\nhow Pick the arc reactor.\nkey N\tL3 + R3\tSuit on or off\nkey G\t\tFly or land\nnote Flickers.\nmod driveview\nname DriveView\nhow Press F6.\ntakes F6\nlater what a newer launcher says\n";

    /// Every card of this run, as it comes the first time.
    pub(in super::super) fn scenes() -> Vec<(String, Device, Scene)> {
        let list = entries();
        let one = |(i, entry): (usize, &Entry)| {
            let device = if i % 2 == 0 { Device::Keyboard } else { Device::Pad };
            (entry.id.clone(), device, scene(entry, i, list.len(), true, None, device, "F10").0)
        };
        list.iter().enumerate().map(one).collect()
    }

    #[test]
    fn the_launchers_lines_are_read_and_others_are_not() {
        let list = parse(TEXT);
        assert_eq!(list.iter().map(|entry| entry.id.as_str()).collect::<Vec<_>>(), ["vironman", "driveview"]);
        assert_eq!(list[0].keys, [["N", "L3 + R3", "Suit on or off"], ["G", "", "Fly or land"]]);
        assert_eq!((list[0].note.as_str(), list[1].takes.as_slice()), ("Flickers.", &[0x75][..]));
        for text in ["", "scuba-mod-guide 2\nmod a\nname A", "mod a\nname A", "scuba-mod-guide 1\nname A\nmod b"] {
            assert!(parse(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn a_playstations_pad_has_its_own_names() {
        assert_eq!(on_pad("LB + RB, then D-pad up", true), "L1 + R1, then D-pad up");
        assert_eq!(on_pad("A, held", true), "Cross, held");
        assert_eq!(on_pad("RT or LT", true), "R2 or L2");
        assert_eq!(renamed("press Y or LB + RB.", 4), "press Y or L1 + R1.", "Y is the keyboard's there");
        assert_eq!(caps("Page Up / Down, held").len(), 4);
        assert_eq!(on_pad("LB + D-pad right", false), "LB + D-pad right");
    }

    #[test]
    fn the_longest_card_fits() {
        let long = "A word and another one ".repeat(40);
        let entry = Entry { id: "a".into(), name: long.clone(), about: long.clone(), how: long.clone(), keys: vec![[const { String::new() }; 3]; 10], note: long, ..Entry::default() };
        let (s, buttons) = scene(&entry, 1, 3, true, None, Device::Keyboard, "F10");
        let foot = s.outline.iter().map(|p| p[1]).fold(0.0, f32::max);
        assert!(foot <= view::HEIGHT && buttons.iter().all(|(a, _)| a.y + a.h < foot), "{foot}");
    }
}
