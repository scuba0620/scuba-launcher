//! The order the real-time queues' reads start in: the live `[scuba]` option `driving_detail`, off unless asked for.
//!
//! The title has several real-time queues. By default they take turns by bytes, so a queue that asked late can go
//! ahead of detail asked for earlier. With the option on, their reads start in the order the title submitted them,
//! and a short batch the title stands waiting for ([`Polls`]) goes first, at most [`MOST_JUMPS`] times in a row.
//!
//! The idea of both comes from the work named in NOTICE.md (the polled barrier's rule and its limits from 0.9.0, the submission order from the
//! notes of 0.9.1), GPL-3.0-or-later. The rule that tells a waiting title from a frame's own look is Scuba's.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// The class of the real-time queues.
pub(super) const REALTIME: usize = 3;
/// A batch with more reads left than this is a stream, not something the title waits for.
pub(super) const SHORT_BATCH: usize = 32;
/// Every fourth real-time read is the oldest one, whatever is waited for.
pub(super) const MOST_JUMPS: u8 = 3;

/// Looks that make a wait, and the longest mean time between them. The title waits in a `Sleep(1)` loop; a look
/// once a frame is far slower.
const LOOKS: u32 = 4;
const LOOP_US: u64 = 5_000;

static IN_ORDER: AtomicBool = AtomicBool::new(false);

/// Turns the option on or off, also while the title runs.
pub fn set_in_order(on: bool) {
    IN_ORDER.store(on, Relaxed);
}

pub(super) fn in_order() -> bool {
    IN_ORDER.load(Relaxed)
}

/// Microseconds since the first call, never 0.
pub(super) fn now_us() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_micros() as u64 + 1
}

/// How the title has looked at a pending status entry since it was enqueued. A race with the next use of the entry
/// can only misjudge one start's order.
#[derive(Default)]
pub(super) struct Polls {
    first: AtomicU64,
    looks: AtomicU32,
}

impl Polls {
    pub(super) fn clear(&self) {
        self.looks.store(0, Relaxed);
        self.first.store(0, Relaxed);
    }

    pub(super) fn look(&self, now: u64) {
        let _ = self.first.compare_exchange(0, now, Relaxed, Relaxed);
        let _ = self.looks.fetch_update(Relaxed, Relaxed, |n| n.checked_add(1));
    }

    /// When the wait began, if the title waits for the entry now.
    pub(super) fn waited(&self, now: u64) -> Option<u64> {
        let (first, looks) = (self.first.load(Relaxed), self.looks.load(Relaxed));
        (first != 0 && looks >= LOOKS && now.saturating_sub(first) <= u64::from(looks) * LOOP_US).then_some(first)
    }
}

/// How long real-time reads waited for a worker, said once a minute in either order, so the two can be compared.
pub(super) struct Waits {
    since: Instant,
    /// Reads by wait: under 1 ms, then up to each power of two in ms.
    by_ms: [u32; 14],
    most: Duration,
    jumps: u32,
    in_order: bool,
}

impl Waits {
    pub(super) fn new() -> Self {
        Self { since: Instant::now(), by_ms: [0; 14], most: Duration::ZERO, jumps: 0, in_order: in_order() }
    }

    pub(super) fn add(&mut self, wait: Duration, jumped: bool) {
        let ms = wait.as_millis().min(u128::from(u32::MAX)) as u32;
        let at = (u32::BITS - ms.leading_zeros()) as usize;
        self.by_ms[at.min(self.by_ms.len() - 1)] += 1;
        self.most = self.most.max(wait);
        self.jumps += u32::from(jumped);
    }

    /// The wait in ms that `percent` of the reads stay under.
    fn under(&self, percent: u64) -> u32 {
        let all: u64 = self.by_ms.iter().map(|&n| u64::from(n)).sum();
        let mut seen = 0;
        for (at, &n) in self.by_ms.iter().enumerate() {
            seen += u64::from(n);
            if seen * 100 >= all * percent {
                return 1 << at;
            }
        }
        1 << (self.by_ms.len() - 1)
    }

    /// Says the last minute and starts the next; a change of the order starts one too, so none mixes both.
    pub(super) fn say(&mut self) {
        if self.since.elapsed() < Duration::from_secs(60) && self.in_order == in_order() {
            return;
        }
        let reads: u32 = self.by_ms.iter().sum();
        if reads != 0 {
            tracing::info!(
                in_order = self.in_order, seconds = self.since.elapsed().as_secs(), reads,
                p50_under_ms = self.under(50), p95_under_ms = self.under(95), p99_under_ms = self.under(99),
                most_ms = self.most.as_millis() as u64, waited_first = self.jumps,
                "SCUBA_STREAM_WAITS"
            );
        }
        *self = Self::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sleep_loop_is_a_wait_and_a_look_a_frame_is_not() {
        let polls = Polls::default();
        assert_eq!(polls.waited(1), None);
        for at in [1_000, 2_500, 4_000] {
            polls.look(at);
            assert_eq!(polls.waited(at), None);
        }
        polls.look(5_500);
        assert_eq!(polls.waited(5_600), Some(1_000));
        // The title stopped looking.
        assert_eq!(polls.waited(60_000), None);
        polls.clear();
        assert_eq!(polls.waited(5_600), None);
        for frame in 1..200 {
            polls.look(frame * 8_333);
            assert_eq!(polls.waited(frame * 8_333), None, "{frame}");
        }
    }

    #[test]
    fn the_waits_are_told_by_share() {
        let mut waits = Waits::new();
        for ms in [0, 0, 0, 0, 0, 0, 0, 0, 0, 3] {
            waits.add(Duration::from_millis(ms), ms != 0);
        }
        assert_eq!((waits.under(50), waits.under(95), waits.jumps), (1, 4, 1));
        waits.add(Duration::from_secs(1_000_000), false);
        assert_eq!(waits.under(100), 1 << 13);
    }
}
