// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows' page file. Making the game's shaders needs about 24 GB of RAM and page file together; below
//! that the game may end without memory. The fix writes one page file of a fixed size on the system
//! drive (`Session Manager\Memory Management\PagingFiles`), with administrator rights and only when the
//! player asks; Windows uses it from its next start. Ported from `pagefile.rs` and `preflight.rs` of the
//! launcher that came with the engine (GPL-3.0-or-later).
//!
//! What it changes is said first ([`State::change`]), and [`fix`] refuses anything other than what was
//! shown. Page files of other drives stay. The lines Windows had are kept in
//! `launcher\page-file-before.txt`.

use super::elevate;
use crate::home::{self, Home};
use serde::{Deserialize, Serialize};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_INVALID_DATA, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_MULTI_SZ,
    REG_SAM_FLAGS, REG_VALUE_TYPE,
};
use windows::Win32::System::SystemInformation::{GetSystemWindowsDirectoryW, GlobalMemoryStatusEx, MEMORYSTATUSEX};

/// RAM and page file together that making the shaders needs.
pub const WANTED_MB: u64 = 24_576;
/// What stays free on the drive with the page file at its largest.
const LEFT_FREE_MB: u64 = 8_192;
const SMALLEST_MB: u64 = 16_384;
const LARGEST_MB: u64 = 32_768;
/// The elevated run's answer when the drive is too full (`ERROR_DISK_FULL`).
const DISK_FULL: u32 = 112;
/// The drive letter of the page file Windows manages alone (`?:\pagefile.sys`).
const ANY_DRIVE: char = '?';
const BEFORE: &str = "page-file-before.txt";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct PageFile {
    pub drive: char,
    pub initial_mb: u64,
    pub max_mb: u64,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct Full {
    pub drive: char,
    pub free_mb: u64,
    pub needed_mb: u64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct State {
    /// "ok", "low", "restart" (enough is set: Windows takes it at its next start) or "unknown".
    pub status: &'static str,
    pub ram_mb: u64,
    /// RAM and page file together now.
    pub commit_mb: u64,
    pub wanted_mb: u64,
    /// The page files Windows has set now, as it writes them.
    pub now: Vec<String>,
    /// What [`fix`] would write.
    pub change: Option<PageFile>,
    /// Why there is nothing to write: the system drive is too full.
    pub full: Option<Full>,
}

/// RAM and the page file's first size reach 32 GB together, with at least 16 GB of page file.
fn sized(drive: char, ram_mb: u64) -> PageFile {
    let initial_mb = LARGEST_MB.saturating_sub(ram_mb).clamp(SMALLEST_MB, LARGEST_MB);
    PageFile { drive: drive.to_ascii_uppercase(), initial_mb, max_mb: LARGEST_MB }
}

fn planned(drive: char, ram_mb: u64, free_mb: u64) -> Result<PageFile, Full> {
    let file = sized(drive, ram_mb);
    let needed_mb = file.max_mb + LEFT_FREE_MB;
    if free_mb < needed_mb {
        return Err(Full { drive: file.drive, free_mb, needed_mb });
    }
    Ok(file)
}

fn status(commit_mb: u64, ram_mb: u64, set: Option<PageFile>) -> &'static str {
    if commit_mb == 0 {
        "unknown"
    } else if commit_mb >= WANTED_MB {
        "ok"
    } else if set.is_some_and(|f| ram_mb + f.initial_mb >= WANTED_MB) {
        "restart"
    } else {
        "low"
    }
}

/// The strings of a `REG_MULTI_SZ`, as Windows has them (a page file's path need not be valid text).
fn split(raw: &[u16]) -> Vec<Vec<u16>> {
    raw.split(|&c| c == 0).take_while(|s| !s.is_empty()).map(<[u16]>::to_vec).collect()
}

fn joined(entries: &[Vec<u16>]) -> Vec<u16> {
    let mut raw = Vec::new();
    for entry in entries.iter().filter(|e| !e.is_empty()) {
        raw.extend_from_slice(entry);
        raw.push(0);
    }
    if raw.is_empty() {
        raw.push(0);
    }
    raw.push(0);
    raw
}

fn drive_of(entry: &[u16]) -> Option<char> {
    let text = String::from_utf16_lossy(entry);
    let path = text.trim_start();
    let mut letters = path.strip_prefix(r"\??\").unwrap_or(path).chars();
    let drive = letters.next()?;
    (letters.next() == Some(':')).then(|| drive.to_ascii_uppercase())
}

/// `file` in place of every entry of its drive and of the one Windows manages alone; the others stay.
fn merged(entries: &[Vec<u16>], file: PageFile) -> Vec<Vec<u16>> {
    let own = format!(r"{}:\pagefile.sys {} {}", file.drive, file.initial_mb, file.max_mb).encode_utf16().collect();
    let others = entries.iter().filter(|e| !drive_of(e).is_some_and(|d| d == file.drive || d == ANY_DRIVE)).cloned();
    std::iter::once(own).chain(others).collect()
}

/// The fixed size `drive` has set, if it has one.
fn fixed(entries: &[Vec<u16>], drive: char) -> Option<PageFile> {
    entries.iter().filter(|e| drive_of(e) == Some(drive)).find_map(|e| {
        let text = String::from_utf16_lossy(e);
        let mut fields = text.trim().rsplitn(3, char::is_whitespace);
        let max_mb = fields.next()?.parse().ok()?;
        let initial_mb = fields.next()?.parse().ok()?;
        fields.next()?;
        (initial_mb > 0 && max_mb >= initial_mb).then_some(PageFile { drive, initial_mb, max_mb })
    })
}

// ---- Windows ----

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: a key of ours that was opened.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

const PAGING_FILES: PCWSTR = w!("PagingFiles");

fn ok(code: WIN32_ERROR) -> Result<(), u32> {
    if code == ERROR_SUCCESS { Ok(()) } else { Err(code.0) }
}

fn number(e: windows::core::Error) -> u32 {
    match e.code().0 as u32 & 0xFFFF {
        0 => ERROR_INVALID_DATA.0,
        code => code,
    }
}

fn system_drive() -> Result<char, u32> {
    let mut path = [0u16; 260];
    // SAFETY: a buffer of ours with its length.
    unsafe { GetSystemWindowsDirectoryW(Some(&mut path)) };
    let letter = char::from_u32(path[0].into()).filter(|c| c.is_ascii_alphabetic() && path[1] == u16::from(b':'));
    letter.map(|c| c.to_ascii_uppercase()).ok_or(ERROR_INVALID_DATA.0)
}

/// RAM, and RAM and page file together (Windows' commit limit), in MiB.
fn memory() -> Result<(u64, u64), u32> {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: our structure with its length set.
    unsafe { GlobalMemoryStatusEx(&mut m) }.map_err(number)?;
    Ok((m.ullTotalPhys >> 20, m.ullTotalPageFile >> 20))
}

fn free_mb(drive: char) -> Result<u64, u32> {
    let mut free = 0u64;
    // SAFETY: a string and an out value of ours.
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(format!(r"{drive}:\")), None, None, Some(&mut free)) }.map_err(number)?;
    Ok(free >> 20)
}

fn open(access: REG_SAM_FLAGS) -> Result<Key, u32> {
    let mut key = HKEY::default();
    // SAFETY: a constant path and an out value.
    ok(unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, w!(r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management"), Some(0), access, &mut key) })?;
    Ok(Key(key))
}

fn entries(key: &Key) -> Result<Vec<Vec<u16>>, u32> {
    let (mut kind, mut bytes) = (REG_VALUE_TYPE::default(), 0u32);
    // SAFETY: out values of ours; the second call gets a buffer of the size the first gave.
    unsafe {
        match RegQueryValueExW(key.0, PAGING_FILES, None, Some(&mut kind), None, Some(&mut bytes)) {
            ERROR_FILE_NOT_FOUND => return Ok(Vec::new()),
            code => ok(code)?,
        }
        let mut raw = vec![0u16; (bytes as usize).div_ceil(2)];
        bytes = (raw.len() * 2) as u32;
        ok(RegQueryValueExW(key.0, PAGING_FILES, None, Some(&mut kind), Some(raw.as_mut_ptr().cast()), Some(&mut bytes)))?;
        if kind != REG_MULTI_SZ {
            return Err(ERROR_INVALID_DATA.0);
        }
        raw.truncate(bytes as usize / 2);
        Ok(split(&raw))
    }
}

fn read() -> Result<Vec<Vec<u16>>, u32> {
    entries(&open(KEY_QUERY_VALUE)?)
}

/// The elevated run: works the page file out again on this PC and writes it. 0, or Windows' error number.
pub fn apply() -> u32 {
    let write = || -> Result<(), u32> {
        let drive = system_drive()?;
        let file = planned(drive, memory()?.0, free_mb(drive)?).map_err(|_| DISK_FULL)?;
        let key = open(KEY_QUERY_VALUE | KEY_SET_VALUE)?;
        let raw = joined(&merged(&entries(&key)?, file));
        let bytes: Vec<u8> = raw.iter().flat_map(|c| c.to_le_bytes()).collect();
        // SAFETY: a key of ours opened for writing, and the value's bytes.
        ok(unsafe { RegSetValueExW(key.0, PAGING_FILES, Some(0), REG_MULTI_SZ, Some(&bytes)) })
    };
    write().err().unwrap_or(0)
}

/// Read without administrator rights; nothing is changed.
pub fn state() -> State {
    let (ram_mb, commit_mb) = memory().unwrap_or_default();
    let now = read().unwrap_or_default();
    let drive = system_drive().ok();
    let status = status(commit_mb, ram_mb, drive.and_then(|d| fixed(&now, d)));
    let plan = drive.filter(|_| status == "low").and_then(|d| Some(planned(d, ram_mb, free_mb(d).ok()?)));
    State {
        status,
        ram_mb,
        commit_mb,
        wanted_mb: WANTED_MB,
        now: now.iter().map(|e| String::from_utf16_lossy(e)).collect(),
        change: plan.and_then(Result::ok),
        full: plan.and_then(Result::err),
    }
}

/// Writes the page file that was `shown` to the player, after Windows' question.
pub fn fix(home: &Home, shown: PageFile) -> Result<State, String> {
    let before = state();
    if let Some(full) = before.full {
        return Err(format!("pagefile_full:{}", full.needed_mb / 1024));
    }
    if before.change != Some(shown) {
        return Err("pagefile_changed".into());
    }
    home::write_atomic(&home.launcher().join(BEFORE), before.now.join("\r\n").as_bytes())?;
    match elevate::run_self(elevate::PAGE_FILE)? {
        0 => {}
        DISK_FULL => return Err(format!("pagefile_full:{}", (shown.max_mb + LEFT_FREE_MB) / 1024)),
        code => return Err(format!("pagefile_failed:{code}")),
    }
    if read().ok().and_then(|now| fixed(&now, shown.drive)) != Some(shown) {
        return Err("pagefile_not_kept".into());
    }
    Ok(state())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }
    fn list(entries: &[&str]) -> Vec<Vec<u16>> {
        entries.iter().map(|e| wide(e)).collect()
    }
    fn texts(entries: &[Vec<u16>]) -> Vec<String> {
        entries.iter().map(|e| String::from_utf16_lossy(e)).collect()
    }
    fn file(drive: char, initial_mb: u64, max_mb: u64) -> PageFile {
        PageFile { drive, initial_mb, max_mb }
    }

    #[test]
    fn should_reach_32_gb_with_the_ram_and_never_go_under_16() {
        for (ram, initial) in [(0, 32_768), (3_950, 28_818), (8_192, 24_576), (16_300, 16_468), (16_384, 16_384), (65_536, 16_384), (u64::MAX, 16_384)] {
            assert_eq!(sized('c', ram), file('C', initial, 32_768), "{ram}");
        }
    }

    #[test]
    fn should_leave_8_gb_free_on_the_drive() {
        let needed = 32_768 + 8_192;
        assert_eq!(planned('C', 16_384, needed - 1), Err(Full { drive: 'C', free_mb: needed - 1, needed_mb: needed }));
        assert_eq!(planned('C', 16_384, needed), Ok(file('C', 16_384, 32_768)));
        assert_eq!(planned('d', 8_192, 500_000), Ok(file('D', 24_576, 32_768)));
    }

    #[test]
    fn should_tell_a_short_page_file_from_one_waiting_for_a_restart() {
        let set = Some(file('C', 16_384, 32_768));
        assert_eq!(status(18_432, 16_384, None), "low");
        assert_eq!(status(18_432, 16_384, set), "restart");
        assert_eq!(status(18_432, 16_384, Some(file('C', 2_048, 4_096))), "low", "what is set is not enough either");
        assert_eq!(status(24_576, 16_384, None), "ok");
        assert_eq!(status(0, 0, set), "unknown");
    }

    #[test]
    fn should_replace_only_the_system_drives_page_file() {
        let ours = file('C', 16_384, 32_768);
        let of = |now: &[&str]| texts(&merged(&list(now), ours));
        let want = r"C:\pagefile.sys 16384 32768";
        for now in [&[][..], &[r"?:\pagefile.sys"], &[r"c:\pagefile.sys 0 0"], &[r"\??\C:\pagefile.sys"], &[r"C:\Custom Dir\page.sys 512 512"]] {
            assert_eq!(of(now), [want], "{now:?}");
        }
        assert_eq!(
            of(&[r"D:\pagefile.sys 4096 8192", r"C:\pagefile.sys 0 0", r"e:\Swap Files\pagefile.sys 0 0", "not a path"]),
            [want, r"D:\pagefile.sys 4096 8192", r"e:\Swap Files\pagefile.sys 0 0", "not a path"]
        );
    }

    #[test]
    fn should_keep_windows_strings_byte_for_byte() {
        // A path with half a surrogate pair is not text, and is not ours to change.
        let odd = vec![0x44, 0x3A, 0x5C, 0xD800, 0x20, 0x31, 0x20, 0x32];
        let all = merged(&[wide(r"?:\pagefile.sys"), odd.clone()], file('C', 16_384, 32_768));
        assert_eq!(all, [wide(r"C:\pagefile.sys 16384 32768"), odd]);
        let raw = joined(&all);
        assert_eq!(raw[raw.len() - 2..], [0, 0]);
        assert_eq!(split(&raw), all);
        assert_eq!(joined(&[]), [0, 0]);
        assert_eq!(split(&[]), Vec::<Vec<u16>>::new());
        assert_eq!(texts(&split(&wide(r"C:\pagefile.sys 1024 2048"))), [r"C:\pagefile.sys 1024 2048"], "without its end");
    }

    #[test]
    fn should_read_only_a_fixed_size_of_the_asked_drive() {
        let of = |now: &[&str]| fixed(&list(now), 'C');
        for none in [&[][..], &[r"?:\pagefile.sys"], &[r"C:\pagefile.sys"], &[r"C:\pagefile.sys 0 0"], &[r"C:\pagefile.sys 4096 2048"], &[r"D:\pagefile.sys 1 2"]] {
            assert_eq!(of(none), None, "{none:?}");
        }
        assert_eq!(of(&[r"D:\pagefile.sys 1 2", r"c:\Swap Files\pagefile.sys 24576 32768"]), Some(file('C', 24_576, 32_768)));
    }

    /// Reads this PC and changes nothing.
    #[test]
    fn should_say_what_this_pc_has() {
        let now = state();
        assert!(now.ram_mb > 0 && now.commit_mb >= now.ram_mb && now.wanted_mb == 24_576, "{now:?}");
        assert!(now.status == "low" || (now.change.is_none() && now.full.is_none()), "a change is offered only when it is short: {now:?}");
    }

    #[test]
    fn should_refuse_a_change_that_was_not_the_one_shown() {
        let s = crate::home::scratch::Scratch::new("pagefile");
        // No PC gets this size, so this stops before Windows is asked anything.
        let e = fix(&s.0, file('Q', 1, 2)).unwrap_err();
        assert!(e == "pagefile_changed" || e.starts_with("pagefile_full:"), "{e}");
        assert!(!s.0.launcher().join(BEFORE).exists());
    }
}
