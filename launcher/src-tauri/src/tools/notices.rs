// SPDX-License-Identifier: GPL-3.0-or-later
//! What Windows and the PC have set that costs frames, and the page of Windows' own settings where the
//! player changes it. Read-only: nothing is changed from here. Ported from `preflight.rs` and
//! `discover.rs` of the launcher that came with the engine (GPL-3.0-or-later).

use crate::gpu::{reg_dword, Pc, NVIDIA};
use serde::Serialize;
use windows::core::GUID;
use windows::Win32::Foundation::{LocalFree, ERROR_SUCCESS, HLOCAL};
use windows::Win32::System::Power::PowerGetActiveScheme;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::SystemInformation::{GetSystemFirmwareTable, FIRMWARE_TABLE_PROVIDER};

/// The oldest NVIDIA driver the engine is tried with.
const OLDEST_DRIVER: (u32, u32) = (576, 0);

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Notice {
    /// "power_saver", "developer_mode", "hags", "ram_speed" or "driver_old".
    pub code: &'static str,
    /// "info" or "warn".
    pub level: &'static str,
    /// What the text names: the RAM's speed or the driver.
    pub value: String,
    /// What [`page`] opens for it ("": nothing of Windows).
    pub open: &'static str,
}

#[derive(Clone, Debug, Default)]
struct Facts {
    power_saver: Option<bool>,
    developer_mode: Option<bool>,
    hags: Option<bool>,
    ram: Option<Ram>,
    driver: String,
    /// The player's settings generate frames.
    generates: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ram {
    kind: u8,
    mts: u32,
}

impl Ram {
    /// At the speed DDR4 and DDR5 start with, before XMP or EXPO is on in the BIOS.
    fn at_base_speed(self) -> bool {
        match self.kind {
            0x1A => self.mts <= 2133,
            0x22 => self.mts <= 4800,
            _ => false,
        }
    }
}

/// What to say of this PC. `generates`: the player's settings generate frames.
pub fn look(pc: &Pc, generates: bool) -> Vec<Notice> {
    let driver = pc.card.as_ref().filter(|c| c.vendor == NVIDIA).map(|c| c.driver.clone()).unwrap_or_default();
    notices(&Facts { power_saver: power_saver(), developer_mode: developer_mode(), hags: pc.hags, ram: ram(), driver, generates })
}

fn notices(f: &Facts) -> Vec<Notice> {
    let mut out = Vec::new();
    let mut say = |code, level, value: String, open| out.push(Notice { code, level, value, open });
    if f.power_saver == Some(true) {
        say("power_saver", "warn", String::new(), "power");
    }
    if f.generates && f.hags == Some(false) {
        say("hags", "warn", String::new(), "graphics");
    }
    if f.developer_mode == Some(false) {
        say("developer_mode", if f.generates { "warn" } else { "info" }, String::new(), "developer");
    }
    if let Some(ram) = f.ram.filter(|r| r.at_base_speed()) {
        say("ram_speed", "info", ram.mts.to_string(), "");
    }
    if version(&f.driver).is_some_and(|v| v < OLDEST_DRIVER) {
        say("driver_old", "warn", f.driver.clone(), "");
    }
    out
}

/// The address or program of Windows for one of the notices, or for the page file by hand. The window
/// names one of these words, never an address.
pub fn page(which: &str) -> Option<Page> {
    match which {
        "developer" => Some(Page::Settings("ms-settings:developers")),
        "power" => Some(Page::Settings("ms-settings:powersleep")),
        "graphics" => Some(Page::Settings("ms-settings:display-advancedgraphics")),
        "page_file" => Some(Page::Program("SystemPropertiesPerformance.exe")),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    Settings(&'static str),
    /// A program of Windows' own `System32`.
    Program(&'static str),
}

pub fn open(which: &str) -> Result<(), String> {
    match page(which).ok_or("unknown")? {
        Page::Settings(address) => tauri_plugin_opener::open_url(address, None::<&str>),
        Page::Program(name) => {
            let windows = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).filter(|p| p.is_absolute()).ok_or("unknown")?;
            tauri_plugin_opener::open_path(windows.join("System32").join(name), None::<&str>)
        }
    }
    .map_err(|e| e.to_string())
}

fn version(driver: &str) -> Option<(u32, u32)> {
    let (major, minor) = driver.split_once('.')?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// Missing means it was never turned on.
fn developer_mode() -> Option<bool> {
    Some(reg_dword(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock", "AllowDevelopmentWithoutDevLicense") == Some(1))
}

fn power_saver() -> Option<bool> {
    const POWER_SAVER: GUID = GUID::from_u128(0xa1841308_3541_4fab_bc81_f71556f20b4a);
    let mut scheme: *mut GUID = std::ptr::null_mut();
    // SAFETY: an out value of ours; the memory Windows gives is copied and then freed once.
    unsafe {
        if PowerGetActiveScheme(None, &mut scheme) != ERROR_SUCCESS || scheme.is_null() {
            return None;
        }
        let active = *scheme;
        let _ = LocalFree(Some(HLOCAL(scheme.cast())));
        Some(active == POWER_SAVER)
    }
}

/// The RAM's kind and the speed it runs at, as the BIOS says.
fn ram() -> Option<Ram> {
    const RSMB: FIRMWARE_TABLE_PROVIDER = FIRMWARE_TABLE_PROVIDER(0x5253_4D42);
    // SAFETY: the first call only asks for the size; the second gets a buffer of that size.
    unsafe {
        let size = GetSystemFirmwareTable(RSMB, 0, None) as usize;
        if size <= 8 || size > 1 << 20 {
            return None;
        }
        let mut data = vec![0u8; size];
        let read = GetSystemFirmwareTable(RSMB, 0, Some(&mut data)) as usize;
        // Eight bytes of Windows' own come before the table.
        ram_in(data.get(8..read.min(size))?)
    }
}

/// The fastest memory device (type 17) of an SMBIOS table.
fn ram_in(table: &[u8]) -> Option<Ram> {
    let word = |at: usize| u32::from(u16::from_le_bytes([table[at], table[at + 1]]));
    let (mut at, mut best) = (0, None::<Ram>);
    while at + 4 <= table.len() {
        let len = usize::from(table[at + 1]);
        if len < 4 || at + len > table.len() {
            break;
        }
        if table[at] == 17 && len >= 0x17 && !matches!(word(at + 0x0C), 0 | 0xFFFF) {
            let rated = word(at + 0x15);
            let mts = if len >= 0x22 { Some(word(at + 0x20)).filter(|v| !matches!(v, 0 | 0xFFFF)).unwrap_or(rated) } else { rated };
            if !matches!(mts, 0 | 0xFFFF) && best.is_none_or(|b| mts > b.mts) {
                best = Some(Ram { kind: table[at + 0x12], mts });
            }
        }
        // The texts of a structure end with two zeros.
        let texts = &table[at + len..];
        at += len + texts.windows(2).position(|p| p == [0, 0]).map_or(texts.len(), |end| end + 2);
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(f: &Facts) -> Vec<(&'static str, &'static str)> {
        notices(f).iter().map(|n| (n.code, n.level)).collect()
    }

    #[test]
    fn should_say_only_what_costs_frames() {
        assert_eq!(codes(&Facts::default()), [], "what could not be read is not said");
        let good = Facts { power_saver: Some(false), developer_mode: Some(true), hags: Some(true), ram: Some(Ram { kind: 0x22, mts: 6000 }), driver: "621.47".into(), generates: true };
        assert_eq!(codes(&good), []);
        let bad = Facts { power_saver: Some(true), developer_mode: Some(false), hags: Some(false), ram: Some(Ram { kind: 0x1A, mts: 2133 }), driver: "572.42".into(), generates: false };
        assert_eq!(codes(&bad), [("power_saver", "warn"), ("developer_mode", "info"), ("ram_speed", "info"), ("driver_old", "warn")]);
        assert_eq!(codes(&Facts { generates: true, ..bad.clone() })[1..3], [("hags", "warn"), ("developer_mode", "warn")]);
        assert_eq!(notices(&bad)[2].value, "2133");
    }

    #[test]
    fn should_open_only_windows_own_pages() {
        for n in notices(&Facts { power_saver: Some(true), developer_mode: Some(false), hags: Some(false), generates: true, ..Facts::default() }) {
            assert!(matches!(page(n.open), Some(Page::Settings(a)) if a.starts_with("ms-settings:")), "{}", n.code);
        }
        assert_eq!(page("page_file"), Some(Page::Program("SystemPropertiesPerformance.exe")));
        for other in ["", "ms-settings:developers", "https://example.com", "C:\\Windows\\System32\\cmd.exe"] {
            assert_eq!(page(other), None);
        }
    }

    #[test]
    fn should_read_the_rams_speed_from_the_bios_table() {
        let stick = |rated: u16, runs: u16| {
            let mut t = vec![0u8; 0x24];
            (t[0], t[1], t[0x12]) = (17, 0x22, 0x22);
            t[0x0C..0x0E].copy_from_slice(&16384u16.to_le_bytes());
            t[0x15..0x17].copy_from_slice(&rated.to_le_bytes());
            t[0x20..0x22].copy_from_slice(&runs.to_le_bytes());
            t
        };
        assert_eq!(ram_in(&stick(6000, 4800)), Some(Ram { kind: 0x22, mts: 4800 }));
        assert!(ram_in(&stick(6000, 4800)).unwrap().at_base_speed());
        assert!(!ram_in(&stick(6000, 6000)).unwrap().at_base_speed());
        assert_eq!(ram_in(&stick(5600, 0)).unwrap().mts, 5600, "a BIOS that only gives the rated speed");
        // Another structure with texts before it, and an empty slot.
        let mut table = vec![1, 4, 0, 0, b'P', b'C', 0, 0];
        let mut empty = stick(0, 0);
        empty[0x0C] = 0;
        empty[0x0D] = 0;
        table.extend(empty);
        table.extend(stick(6400, 6400));
        assert_eq!(ram_in(&table).unwrap().mts, 6400);
        for broken in [&[][..], &[17], &[17, 200, 0, 0], &[17, 0, 0, 0]] {
            assert_eq!(ram_in(broken), None);
        }
    }

    /// Reads this PC and changes nothing (run with --ignored).
    #[test]
    #[ignore]
    fn reads_this_pc() {
        println!("{:?} {:?} {:?}", power_saver(), developer_mode(), ram());
        println!("{:#?}", look(&crate::gpu::read(), true));
        println!("{:#?}", super::super::pagefile::state());
        println!("{:#?}", super::super::large_pages::state(&crate::home::scratch::Scratch::new("this-pc").0));
    }
}
