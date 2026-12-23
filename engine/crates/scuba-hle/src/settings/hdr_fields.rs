//! The title's own HDR settings, from the `[scuba]` options `game_hdr_peak`, `game_hdr_black_level` and
//! `game_hdr_brightness`: the hdrPeakBrightness, hdrBlackLevels and hdrIntensity of its settings.xml, in the graphics
//! part of its settings block beside gamma. Written into a live block they change nothing; the title takes them at its
//! settings manager's apply, so a change goes the way of the title's own menu ([`super::asking`]).
//!
//! What they do, measured on HDR10 captures of one scene for the work this comes from (NOTICE.md): a peak of
//! 400, 1000 and 2000 took the brightest pixel to about 450, 1050 and 1950 nits; a black level of 0, 50 and 100 the
//! darkest to about 0.21, 0.34 and 1.1; a brightness of 0, 50 and 100 the median to about 9, 55 and 91. The engine's own
//! tone mappers work after them with their own peak and brightness.
//!
//! With `hdr_game_menu` on, the player sets HDR in the title's own menu: the three options rest, the engine's tone
//! mapping hands the picture on unchanged, and the title is made to take its saved HDR settings once at the start
//! ([`Nudge`]).
//!
//! The settings manager is hooked on the builds the engine knows, so nothing of this reaches another one.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use scuba_game::settings::Kind;

use super::own;

/// An option and its field, a `u32`.
struct Field {
    option: &'static str,
    at: usize,
}

const FIELDS: [Field; 3] = [
    Field { option: "game_hdr_peak", at: 0x484 },
    Field { option: "game_hdr_black_level", at: 0x488 },
    Field { option: "game_hdr_brightness", at: 0x474 },
];

#[derive(Clone, Copy, Default)]
struct Value {
    /// The option's value, also while it rests.
    asked: Option<u32>,
    /// The option's value in force; `None` at `default`, and while the title's own menu decides.
    ours: Option<u32>,
    /// The title's own, as its blocks carried it where ours was not in them.
    title: Option<u32>,
    /// Changed in the menu and not given to the title yet.
    waits: bool,
}

static VALUES: Mutex<[Value; FIELDS.len()]> = Mutex::new([Value { asked: None, ours: None, title: None, waits: false }; FIELDS.len()]);

fn values() -> std::sync::MutexGuard<'static, [Value; FIELDS.len()]> {
    VALUES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Takes the options, and from then on their changes. Before the title runs.
pub(super) fn start() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        own::on_change("hdr_game_menu", |_, word| {
            let on = word == "on";
            scuba_gpu::tonemap::leave_to_the_title(on);
            let mut changed = GAME_MENU.swap(on, Ordering::AcqRel) != on;
            changed &= values().iter_mut().fold(false, |any, value| value.rest(on) | any);
            if changed {
                super::QUEUED.store(true, Ordering::Release);
            }
        });
        for field in &FIELDS {
            own::on_change(field.option, |def, word| {
                let Some(i) = FIELDS.iter().position(|field| field.option == def.key) else { return };
                let changed = values()[i].choose(def.number(word), GAME_MENU.load(Ordering::Acquire));
                if changed {
                    super::QUEUED.store(true, Ordering::Release);
                }
            });
        }
    });
}

impl Value {
    /// The option's number (below 0: `default`); whether the title has to hear of it.
    fn choose(&mut self, number: Option<f64>, rests: bool) -> bool {
        self.asked = number.filter(|n| *n >= 0.0).map(|n| n as u32);
        self.rest(rests)
    }

    /// The title's own menu decides from now on, or the option again; whether the title has to hear of it.
    fn rest(&mut self, rests: bool) -> bool {
        let ours = self.asked.filter(|_| !rests);
        let changed = self.ours != ours;
        self.waits |= changed;
        self.ours = ours;
        changed
    }

    /// The title makes a block current: what goes into it, `was` being in it.
    fn applied(&mut self, was: u32) -> Option<u32> {
        match self.ours {
            Some(ours) => {
                self.title.get_or_insert(was);
                self.waits = false;
                Some(ours)
            }
            // Back at `default` and the title not told yet: what is in the block is still ours.
            None if self.waits && self.title.is_some() => self.given(),
            None => {
                self.title = Some(was);
                None
            }
        }
    }

    /// A change that waited: ours, or the title's own back.
    fn given(&mut self) -> Option<u32> {
        std::mem::take(&mut self.waits).then(|| self.ours.or(self.title)).flatten()
    }
}

/// At the title's apply ([`super::applying`]).
///
/// # Safety
/// `block` must be a writable settings block of the title's.
pub(super) unsafe fn applying(block: *mut u8) {
    let mut said = Vec::new();
    for (field, value) in FIELDS.iter().zip(values().iter_mut()) {
        // SAFETY: the caller's block; the field lies inside it.
        let was = unsafe { super::read(block, field.at, Kind::U32) } as u32;
        let first = value.title.is_none();
        if let Some(ours) = value.applied(was) {
            // SAFETY: as above, and writable.
            unsafe { super::write(block, field.at, Kind::U32, f64::from(ours)) };
            if first {
                said.push(format!("{} {ours} (the title's {was})", field.option));
            }
        }
    }
    if !said.is_empty() {
        println!("settings       the title's own HDR settings: {}", said.join(", "));
    }
}

static GAME_MENU: AtomicBool = AtomicBool::new(false);

/// The title sometimes misses its saved HDR settings at the start and shows a dim picture until one of them changes
/// (the finding and the way out are credited in NOTICE.md, GPL-3.0-or-later). So once the city has been drawn for two seconds, its
/// black level goes one step off for one apply and back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Nudge {
    Waiting,
    /// Given; the level before it.
    Off(u32),
    Done,
}

const BLACK_LEVEL_AT: usize = 0x488;
const SETTLES: std::time::Duration = std::time::Duration::from_secs(2);
static NUDGE: Mutex<(Nudge, Option<std::time::Instant>)> = Mutex::new((Nudge::Waiting, None));
static NUDGED: AtomicBool = AtomicBool::new(false);

impl Nudge {
    /// The level to give now that the title holds `level`, and what comes after.
    fn next(self, level: u32) -> (Option<u32>, Nudge) {
        let stepped = |level: u32| if level < 100 { level + 1 } else { level - 1 };
        match self {
            // Not a level: this is not the block the engine knows.
            Nudge::Waiting if level > 100 => (None, Nudge::Done),
            Nudge::Waiting => (Some(stepped(level)), Nudge::Off(level)),
            Nudge::Off(before) if level == stepped(before) => (Some(before), Nudge::Done),
            // The player changed it meanwhile, or the title did not take it.
            Nudge::Off(_) | Nudge::Done => (None, Nudge::Done),
        }
    }
}

/// Whether the title is due its nudge, asked every frame.
pub(super) fn nudge_due() -> bool {
    if NUDGED.load(Ordering::Relaxed) || !GAME_MENU.load(Ordering::Relaxed) {
        return false;
    }
    let mut nudge = NUDGE.lock().unwrap_or_else(|e| e.into_inner());
    match nudge.0 {
        Nudge::Done => false,
        Nudge::Off(_) => true,
        Nudge::Waiting if !scuba_gpu::hdr::hdr_active() || !scuba_gpu::world_entered() => {
            nudge.1 = None;
            false
        }
        Nudge::Waiting => nudge.1.get_or_insert_with(std::time::Instant::now).elapsed() >= SETTLES,
    }
}

/// # Safety
/// As [`applying`].
unsafe fn nudge(block: *mut u8) -> Option<String> {
    let mut nudge = NUDGE.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: the caller's block; the field lies inside it.
    let level = unsafe { super::read(block, BLACK_LEVEL_AT, Kind::U32) } as u32;
    let (give, next) = nudge.0.next(level);
    nudge.0 = next;
    NUDGED.store(next == Nudge::Done, Ordering::Relaxed);
    let to = give?;
    // SAFETY: as above.
    unsafe { super::write(block, BLACK_LEVEL_AT, Kind::U32, f64::from(to)) };
    Some(format!("the title's HDR black level {level} -> {to}, so it takes its HDR settings"))
}

/// Whether a change still waits, one that came after [`give`].
pub(super) fn waits() -> bool {
    any_waits(&values()[..])
}

fn any_waits(values: &[Value]) -> bool {
    values.iter().any(|value| value.waits)
}

/// Puts the changes that wait into a copy of the title's block ([`super::asking`]) and names them.
///
/// # Safety
/// As [`applying`].
pub(super) unsafe fn give(block: *mut u8) -> Vec<String> {
    let mut given = Vec::new();
    for (field, value) in FIELDS.iter().zip(values().iter_mut()) {
        if let Some(to) = value.given() {
            // SAFETY: the caller's block; the field lies inside it.
            unsafe { super::write(block, field.at, Kind::U32, f64::from(to)) };
            given.push(format!("{}={to}", field.option));
        }
    }
    if nudge_due() {
        // SAFETY: the caller's.
        given.extend(unsafe { nudge(block) });
    }
    given
}

#[cfg(test)]
mod tests {
    use super::*;
    use scuba_game::settings::{BLOCK_SIZE, SETTINGS, Target};

    #[test]
    fn a_change_goes_to_the_title_once_and_default_gives_its_own_back() {
        let mut value = Value::default();
        assert!(!value.choose(Some(-1.0), false), "default from the start: nothing to say");
        assert_eq!((value.applied(1000), value.title), (None, Some(1000)));
        assert!(value.choose(Some(600.0), false));
        assert_eq!((value.given(), value.given()), (Some(600), None));
        assert_eq!((value.applied(600), value.title), (Some(600), Some(1000)), "ours is never taken as the title's");
        assert!(value.choose(Some(-1.0), false));
        assert_eq!(value.given(), Some(1000));
        assert_eq!((value.applied(1100), value.title), (None, Some(1100)), "the title's own change stands");
        assert!(value.choose(Some(700.0), false) && value.choose(Some(-1.0), false));
        assert_eq!((value.applied(700), value.title, value.given()), (Some(1100), Some(1100), None), "applied before it was told");
    }

    #[test]
    fn a_change_after_the_title_was_given_the_others_still_waits() {
        let mut values = [Value::default(); 2];
        assert!(!any_waits(&values));
        values[0].choose(Some(600.0), false);
        assert!(any_waits(&values));
        assert_eq!((values[0].given(), values[1].given()), (Some(600), None));
        assert!(!any_waits(&values), "given is done, so the title is not asked again every frame");
        values[0].choose(Some(700.0), false);
        assert!(any_waits(&values));
        assert_eq!(values[0].given(), Some(700));
    }

    #[test]
    fn the_titles_own_menu_decides_while_the_options_rest() {
        let mut value = Value::default();
        value.choose(Some(600.0), false);
        assert_eq!(value.applied(1000), Some(600));
        assert!(value.rest(true));
        assert_eq!(value.given(), Some(1000), "the title gets its own back");
        assert_eq!((value.applied(1500), value.title), (None, Some(1500)), "its menu stands");
        assert!(!value.choose(Some(700.0), true), "changed at rest: kept for later");
        assert_eq!(value.applied(1600), None);
        assert!(value.rest(false));
        assert_eq!((value.given(), value.applied(700)), (Some(700), Some(700)));
        // Resting from the start.
        let mut value = Value::default();
        assert!(!value.choose(Some(600.0), true));
        assert_eq!((value.applied(1000), value.given()), (None, None));
    }

    #[test]
    fn the_nudge_is_one_step_and_back() {
        for (level, step) in [(50, 51), (0, 1), (100, 99)] {
            let (give, off) = Nudge::Waiting.next(level);
            assert_eq!((give, off), (Some(step), Nudge::Off(level)));
            assert_eq!(off.next(step), (Some(level), Nudge::Done));
            assert_eq!(off.next(level), (None, Nudge::Done), "the title did not take it");
        }
        assert_eq!(Nudge::Off(50).next(30), (None, Nudge::Done), "the player's change stands");
        assert_eq!(Nudge::Waiting.next(4000), (None, Nudge::Done));
        assert_eq!(Nudge::Done.next(50), (None, Nudge::Done));
    }

    #[test]
    fn a_value_from_the_file_is_in_the_first_block_the_title_makes_current() {
        let mut value = Value::default();
        value.choose(Some(40.0), false);
        assert_eq!((value.applied(50), value.title), (Some(40), Some(50)));
        value.choose(Some(-1.0), false);
        assert_eq!(value.given(), Some(50));
    }

    #[test]
    fn the_fields_are_inside_the_block_and_no_other_option_writes_them() {
        for field in &FIELDS {
            assert!(field.at + 4 <= BLOCK_SIZE);
            assert!(scuba_settings_core::own::find(field.option).is_some(), "{}", field.option);
            let taken = SETTINGS.iter().any(|s| matches!(s.target, Target::Field { at, .. } if at == field.at));
            assert!(!taken, "{} shares its field", field.option);
        }
    }
}