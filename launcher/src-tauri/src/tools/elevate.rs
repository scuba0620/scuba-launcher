// SPDX-License-Identifier: GPL-3.0-or-later
//! One elevated run of this same program for one change of Windows, after Windows' own question.
//! Ported from `large_pages.rs` of the launcher that came with the engine (GPL-3.0-or-later).
//!
//! The elevated run gets no file and no address: only the arguments [`worker`] knows, and its exit
//! code is Windows' own error number.

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub const LARGE_PAGES: &str = "--grant-large-pages";
pub const PAGE_FILE: &str = "--fix-pagefile";
const WAIT_MS: u32 = 120_000;

/// What an elevated run of this program was asked to do: its exit code, or `None` when the arguments
/// are not of this kind.
pub fn worker(args: &[String]) -> Option<i32> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let code = match args[..] {
        [LARGE_PAGES, sid] => super::large_pages::grant(sid),
        [PAGE_FILE] => super::pagefile::apply(),
        // Nothing more is taken, and the window does not open with administrator rights by mistake.
        [LARGE_PAGES | PAGE_FILE, ..] => 87,
        _ => return None,
    };
    Some(code as i32)
}

/// A Windows handle of ours, closed at the end.
pub struct Handle(pub HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: the handle is ours and is not used after this.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// COM for the shell call, on a thread that may have it already in another mode.
struct Apartment(bool);
impl Apartment {
    fn new() -> Apartment {
        // SAFETY: undone on the same thread when it is ours to undo.
        Apartment(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok())
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: the pair of the successful call above.
            unsafe { CoUninitialize() }
        }
    }
}

/// Runs this program as administrator with `args` and waits for it: its exit code. "cancelled" when
/// the player says no to Windows' question; nothing was changed then.
pub fn run_self(args: &str) -> Result<u32, String> {
    let exe = std::env::current_exe().map_err(|_| "no_launcher")?;
    let (file, args) = (HSTRING::from(exe.as_os_str()), HSTRING::from(args));
    let _com = Apartment::new();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: the strings live through the call; the process handle is ours and closed by its guard.
    unsafe {
        if let Err(e) = ShellExecuteExW(&mut info) {
            return Err(if e.code() == ERROR_CANCELLED.to_hresult() { "cancelled".into() } else { format!("elevate_failed:{}", e.message()) });
        }
        if info.hProcess.is_invalid() {
            return Err("elevate_failed".into());
        }
        let process = Handle(info.hProcess);
        if WaitForSingleObject(process.0, WAIT_MS) != WAIT_OBJECT_0 {
            return Err("elevate_slow".into());
        }
        let mut code = 1;
        GetExitCodeProcess(process.0, &mut code).map_err(|e| e.to_string())?;
        Ok(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only what never reaches Windows is tried here: the two real changes are not run in a test.
    #[test]
    fn should_take_only_its_own_arguments() {
        let of = |line: &str| worker(&line.split_whitespace().map(str::to_string).collect::<Vec<_>>());
        assert_eq!(of(""), None);
        assert_eq!(of("--play"), None);
        assert_eq!(of("--play --grant-large-pages S-1-5-18"), None);
        assert_eq!(of("--grant-large-pages"), Some(87));
        assert_eq!(of("--grant-large-pages S-1-5-18 --other"), Some(87));
        assert_eq!(of("--grant-large-pages Administrators"), Some(87), "not a SID");
        assert_eq!(of("--fix-pagefile D:"), Some(87));
        assert_eq!(of("--fix-pagefile 16384 32768"), Some(87));
    }
}
