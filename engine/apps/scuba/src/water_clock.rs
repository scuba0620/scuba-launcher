//! The clock of the water at the shore and in pools: the live `[scuba]` option `water_real_time`, build 1.0.2.1 only.
//!
//! The title moves small water on by a thirtieth of a second in each frame, whatever that frame took: the console draws
//! thirty a second. At 60 its waves run twice as fast. The number stands in the function of one water's two passes, which
//! hands it to both: to the first as it is, to the second by its address. They get the time since the last frame's water
//! now: a thirtieth at the most, as after a pause or below 30 frames a second, where the water stays as slow as the
//! console's. With the option off they get the title's thirtieth. (NOTICE.md)

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// A direct call of the title's: where it is, its bytes, and the function they reach.
struct Site {
    at: usize,
    bytes: [u8; 5],
    to: usize,
}

/// Where a frame's waters are done, all of them; and where one's first pass and its second are given the time.
const FRAME: Site = Site { at: 0x262_66F3, bytes: [0xE8, 0xF8, 0x1F, 0x85, 0x00], to: 0x2E7_86F0 };
const FIRST: Site = Site { at: 0xAA_2A63, bytes: [0xE8, 0x88, 0xAA, 0xDE, 0xFF], to: 0x88_D4F0 };
const SECOND: Site = Site { at: 0xAA_2A9A, bytes: [0xE8, 0xA1, 0x02, 0x00, 0x00], to: 0xAA_2D40 };

static ON: AtomicBool = AtomicBool::new(true);

/// The title's step, in seconds: the most there is. And the least: two frames that begin at once.
const THIRTIETH: f32 = 1.0 / 30.0;
const LEAST: f32 = 0.001;

/// The step of the frame at hand (the bits of an `f32`). Its waters are recorded by the thread that set it.
static STEP: AtomicU32 = AtomicU32::new(THIRTIETH.to_bits());
static FRAME_IS: AtomicUsize = AtomicUsize::new(0);
static FIRST_IS: AtomicUsize = AtomicUsize::new(0);
static SECOND_IS: AtomicUsize = AtomicUsize::new(0);

/// How far the water goes on `now`, if it was last done at `before`.
fn step(before: Option<Instant>, now: Instant) -> f32 {
    before.map_or(THIRTIETH, |at| now.saturating_duration_since(at).as_secs_f32()).clamp(LEAST, THIRTIETH)
}

/// In place of the call of [`FRAME`].
extern "win64" fn frame(waters: usize, list: usize) {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let now = Instant::now();
    let before = LAST.lock().unwrap_or_else(|e| e.into_inner()).replace(now);
    let step = if ON.load(Relaxed) { step(before, now) } else { THIRTIETH };
    STEP.store(step.to_bits(), Relaxed);
    // SAFETY: the function this stands in for, with its arguments.
    unsafe { std::mem::transmute::<usize, extern "win64" fn(usize, usize)>(FRAME_IS.load(Relaxed))(waters, list) }
}

/// In place of the call of [`FIRST`]: its fourth argument is the time.
#[unsafe(naked)]
extern "win64" fn first() {
    core::arch::naked_asm!("movss xmm3, dword ptr [rip + {step}]", "jmp qword ptr [rip + {first}]", step = sym STEP, first = sym FIRST_IS)
}

/// In place of the call of [`SECOND`]: its fourth argument is where the time stands, a number of the caller's own.
#[unsafe(naked)]
extern "win64" fn second() {
    core::arch::naked_asm!(
        "mov eax, dword ptr [rip + {step}]",
        "mov dword ptr [r9], eax",
        "jmp qword ptr [rip + {second}]",
        step = sym STEP,
        second = sym SECOND_IS,
    )
}

/// Gives the water of the title of build `blake3_hex` at `base` the time a frame took, while the option is on.
///
/// # Safety
/// The title's image is mapped at `base` and none of its code runs yet.
pub unsafe fn install(blake3_hex: &str, base: usize) {
    if !blake3_hex.eq_ignore_ascii_case(BUILD) {
        return;
    }
    scuba_hle::settings::own::on_change("water_real_time", |_, word| ON.store(word == "on", Relaxed));
    let sites = [
        (FRAME, &FRAME_IS, frame as *const () as usize),
        (FIRST, &FIRST_IS, first as *const () as usize),
        (SECOND, &SECOND_IS, second as *const () as usize),
    ];
    for (site, ..) in &sites {
        // SAFETY: in the mapped image, by contract.
        if unsafe { std::slice::from_raw_parts((base + site.at) as *const u8, 5) } != site.bytes {
            tracing::warn!("small water keeps the title's step: other code at {:#x}", site.at);
            return;
        }
    }
    // (The frame's first: without it the other two hand on the title's own thirtieth.)
    for (site, is, hook) in sites {
        is.store(base + site.to, Relaxed);
        // SAFETY: by contract; one direct call, compared above, of the function the hook goes on to with the same
        // arguments but for the time.
        if let Err(e) = unsafe { scuba_loader::call_site(base + site.at, &site.bytes, hook) } {
            tracing::warn!("small water keeps the title's step, at {:#x}: {e}", site.at);
            return;
        }
    }
    tracing::info!(on = ON.load(Relaxed), "small water: its waves go by the time a frame took (water_real_time)");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn ten_seconds_of_water_take_ten_seconds_at_any_frame_rate() {
        for fps in [30u32, 48, 60, 144, 300] {
            let begins = Instant::now();
            let at = |n: u32| begins + Duration::from_secs(10) * n / (10 * fps);
            let all: f32 = (1..=10 * fps).map(|n| step(Some(at(n - 1)), at(n))).sum();
            assert!((all - 10.0).abs() < 0.02, "{fps}: {all}");
        }
        let now = Instant::now();
        assert_eq!([step(None, now), step(Some(now), now + Duration::from_secs(3)), step(Some(now), now)], [THIRTIETH, THIRTIETH, LEAST]);
    }

    /// What the two passes are given, by stand-ins of theirs.
    #[test]
    fn both_passes_get_the_step() {
        extern "win64" fn takes(_: usize, _: usize, _: usize, time: f32) -> u32 {
            time.to_bits()
        }
        extern "win64" fn reads(_: usize, _: usize, _: usize, time: *const u32) -> u32 {
            // SAFETY: the test's own number.
            unsafe { *time }
        }
        let mine = 0.0125f32.to_bits();
        FIRST_IS.store(takes as *const () as usize, Relaxed);
        SECOND_IS.store(reads as *const () as usize, Relaxed);
        STEP.store(mine, Relaxed);
        let mut theirs = THIRTIETH.to_bits();
        // SAFETY: `first` and `second` go on to the two above with these arguments.
        let got = unsafe {
            let first = std::mem::transmute::<*const (), extern "win64" fn(usize, usize, usize, f32) -> u32>(first as *const ());
            let second = std::mem::transmute::<*const (), extern "win64" fn(usize, usize, usize, *mut u32) -> u32>(second as *const ());
            [first(1, 2, 3, THIRTIETH), second(1, 2, 3, &mut theirs)]
        };
        assert_eq!((got, theirs), ([mine; 2], mine));
    }

    #[test]
    fn each_call_reaches_the_function_the_hook_goes_on_to() {
        for Site { at, bytes, to } in [FRAME, FIRST, SECOND] {
            let [op, rel @ ..] = bytes;
            assert_eq!((op, (at as i64 + 5 + i64::from(i32::from_le_bytes(rel))) as usize), (0xE8, to), "{at:#x}");
        }
    }
}
