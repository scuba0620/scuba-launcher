// SPDX-License-Identifier: GPL-3.0-or-later
//! The statistics of a run from the engine's own file of every time between the title's frames
//! (`SUSPECT_FRAME_TIMES`): real frames, never the generated ones. Blocks written while the start was
//! still making pipelines are left out.
//!
//! The 1% (and 0.1%) low is the average rate of the slowest 1% (0.1%) of the frames, counted by
//! frames. The average FPS is frames over time, not the mean of rates.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Stats {
    pub frames: u64,
    pub seconds: f64,
    pub avg_fps: f64,
    pub low1_fps: f64,
    /// `None` under 1000 frames: a tenth of a percent would be less than one frame.
    pub low01_fps: Option<f64>,
    pub mean_ms: f64,
    pub median_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub longest_ms: f64,
    /// Frames over 50 ms and over 100 ms.
    pub over_50: u64,
    pub over_100: u64,
    /// Pipelines the run had to make while playing (the count at the end minus at the start).
    pub made_in_play: u64,
}

/// One block of the file: the times it holds end at `at` seconds from the first block.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub at: f64,
    pub startup: bool,
    pub made: u64,
    pub unix_ms: u64,
    pub times: Vec<u32>,
}

/// The `# settings` line and the blocks. A cut last line (the game was closed) is skipped.
pub fn parse(text: &str) -> (String, Vec<Block>) {
    let mut settings = String::new();
    let mut blocks: Vec<Block> = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("# settings") {
            settings = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("# ") {
            let mut words = rest.split_ascii_whitespace();
            let Some(at) = words.next().and_then(|w| w.parse().ok()) else { continue };
            let mut b = Block { at, startup: false, made: 0, unix_ms: 0, times: Vec::new() };
            for (k, v) in words.filter_map(|w| w.split_once('=')) {
                match k {
                    "startup" => b.startup = v == "1",
                    "made_in_play" => b.made = v.parse().unwrap_or(0),
                    "unix_ms" => b.unix_ms = v.parse().unwrap_or(0),
                    _ => {}
                }
            }
            blocks.push(b);
        } else if let (Some(b), Ok(us)) = (blocks.last_mut(), line.trim().parse::<u32>()) {
            b.times.push(us);
        }
    }
    (settings, blocks)
}

/// The blocks of a measured stretch: played ones (no start-up), from `skip` seconds after the
/// first played one and for `length` seconds (0: to the end).
pub fn stretch(blocks: &[Block], skip: f64, length: f64) -> Vec<&Block> {
    let played: Vec<&Block> = blocks.iter().filter(|b| !b.startup).collect();
    let Some(first) = played.first().map(|b| b.at) else { return Vec::new() };
    played.into_iter().filter(|b| b.at >= first + skip && (length <= 0.0 || b.at <= first + skip + length)).collect()
}

fn round(v: f64, digits: i32) -> f64 {
    let by = 10f64.powi(digits);
    (v * by).round() / by
}

pub fn stats(blocks: &[&Block]) -> Option<Stats> {
    let mut us: Vec<u32> = blocks.iter().flat_map(|b| b.times.iter().copied()).filter(|&t| t > 0).collect();
    if us.is_empty() {
        return None;
    }
    us.sort_unstable();
    let n = us.len();
    let total: f64 = us.iter().map(|&t| f64::from(t)).sum();
    let at = |share: f64| f64::from(us[((n - 1) as f64 * share).round() as usize]) / 1e3;
    let low = |share: f64| {
        let count = ((n as f64 * share).ceil() as usize).max(1);
        let sum: f64 = us[n - count..].iter().map(|&t| f64::from(t)).sum();
        round(count as f64 * 1e6 / sum, 1)
    };
    let over = |ms: u32| us.iter().rev().take_while(|&&t| t > ms * 1000).count() as u64;
    Some(Stats {
        frames: n as u64,
        seconds: round(total / 1e6, 1),
        avg_fps: round(n as f64 * 1e6 / total, 1),
        low1_fps: low(0.01),
        low01_fps: (n >= 1000).then(|| low(0.001)),
        mean_ms: round(total / n as f64 / 1e3, 2),
        median_ms: round(at(0.5), 2),
        p95_ms: round(at(0.95), 2),
        p99_ms: round(at(0.99), 2),
        longest_ms: round(at(1.0), 1),
        over_50: over(50),
        over_100: over(100),
        made_in_play: blocks.last().map_or(0, |b| b.made).saturating_sub(blocks.first().map_or(0, |b| b.made)),
    })
}

/// The whole played part of a file. Blocking.
pub fn of_file(path: &std::path::Path, skip: f64, length: f64) -> Option<Stats> {
    let (_, blocks) = parse(&std::fs::read_to_string(path).ok()?);
    stats(&stretch(&blocks, skip, length))
}

/// At most `points` values in milliseconds for the session's chart: the slowest frame of each piece.
pub fn curve(blocks: &[&Block], points: usize) -> Vec<f64> {
    let all: Vec<u32> = blocks.iter().flat_map(|b| b.times.iter().copied()).collect();
    if all.is_empty() || points == 0 {
        return Vec::new();
    }
    all.chunks(all.len().div_ceil(points)).map(|c| round(f64::from(c.iter().copied().max().unwrap_or(0)) / 1e3, 2)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "# settings SUSPECT_HITCH_MS=50\n# 0.0 startup=1 made_in_play=0 unix_ms=1\n900000\n# 5.0 startup=0 made_in_play=2 unix_ms=2\n10000\n10000\n# 10.0 startup=0 made_in_play=5 unix_ms=3\n10000\n110000\nnot a num";

    #[test]
    fn should_leave_the_start_out_and_count_frames_over_time() {
        let (settings, blocks) = parse(FILE);
        assert_eq!((settings.as_str(), blocks.len()), ("SUSPECT_HITCH_MS=50", 3));
        let s = stats(&stretch(&blocks, 0.0, 0.0)).unwrap();
        assert_eq!((s.frames, s.longest_ms, s.over_50, s.over_100, s.made_in_play), (4, 110.0, 1, 1, 3));
        // 4 frames in 0.14 s, not the mean of the rates (77.3).
        assert_eq!(s.avg_fps, 28.6);
        assert_eq!((s.low1_fps, s.low01_fps), (9.1, None));
        let only = stats(&stretch(&blocks, 3.0, 5.0)).unwrap();
        assert_eq!(only.frames, 2);
    }

    #[test]
    fn should_average_the_slowest_frames_for_the_lows() {
        // 1000 frames: 990 of 10 ms, 9 of 20 ms and one of 100 ms.
        let mut times = vec![10_000u32; 990];
        times.extend([20_000; 9]);
        times.push(100_000);
        let b = Block { at: 0.0, startup: false, made: 0, unix_ms: 0, times };
        let s = stats(&[&b]).unwrap();
        assert_eq!(s.low1_fps, 35.7, "10 frames in 280 ms");
        assert_eq!(s.low01_fps, Some(10.0));
        assert_eq!((s.p95_ms, s.p99_ms), (10.0, 10.0));
        assert_eq!(curve(&[&b], 100).len(), 100);
        assert_eq!(curve(&[&b], 100).last(), Some(&100.0));
    }

    #[test]
    fn should_say_nothing_of_an_empty_run() {
        assert!(stats(&[]).is_none());
        assert!(stats(&stretch(&parse("# settings \n").1, 0.0, 0.0)).is_none());
    }
}
