// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows' 2 MB pages for the engine's memory. The engine asks for them on its own and goes on with
//! ordinary pages without them; what it needs is a right of the player's Windows account
//! (`SeLockMemoryPrivilege`, "Lock pages in memory"), which is given here once, with administrator
//! rights and only when the player asks. Ported from `large_pages.rs` of the launcher that came with
//! the engine (GPL-3.0-or-later).
//!
//! The right is added to that account and to nobody else; nothing is taken from it. Windows puts it in
//! the account's next session: the player signs out and in again. On an administrator's account with
//! UAC on, Windows keeps it out of ordinary programs, so the launcher has to be run as administrator.

use super::elevate::{self, Handle};
use crate::home::{self, Home};
use serde::Serialize;
use std::ffi::c_void;
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::{LocalFree, ERROR_INVALID_PARAMETER, HANDLE, HLOCAL, LUID};
use windows::Win32::Security::Authentication::Identity::{
    LsaAddAccountRights, LsaClose, LsaNtStatusToWinError, LsaOpenPolicy, LSA_HANDLE, LSA_OBJECT_ATTRIBUTES, LSA_UNICODE_STRING,
    POLICY_CREATE_ACCOUNT, POLICY_LOOKUP_NAMES,
};
use windows::Win32::Security::Authorization::{ConvertSidToStringSidW, ConvertStringSidToSidW};
use windows::Win32::Security::{
    GetTokenInformation, LookupPrivilegeValueW, TokenElevationType, TokenElevationTypeLimited, TokenPrivileges, TokenUser, LUID_AND_ATTRIBUTES,
    PSID, SE_LOCK_MEMORY_NAME, TOKEN_ELEVATION_TYPE, TOKEN_INFORMATION_CLASS, TOKEN_PRIVILEGES, TOKEN_QUERY, TOKEN_USER,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

pub const RIGHT: &str = "SeLockMemoryPrivilege";
/// When the right was given from here (a program without it cannot ask Windows about the account).
const NOTE: &str = "large-pages.txt";

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct State {
    /// "ready": this session has the right, and so has what it starts. "admin_start": an
    /// administrator's account whose ordinary programs do not get it. "missing". "unknown".
    pub status: &'static str,
    /// It was given from this launcher already: with "missing", what is left is to sign out.
    pub granted: bool,
    /// The right [`allow`] adds to the player's account, for the text shown before.
    pub right: &'static str,
}

pub fn state(home: &Home) -> State {
    let status = match (session_has_it(), limited_administrator()) {
        (Some(true), _) => "ready",
        (Some(false), Some(true)) => "admin_start",
        (Some(false), _) => "missing",
        (None, _) => "unknown",
    };
    State { status, granted: home.launcher().join(NOTE).is_file(), right: RIGHT }
}

/// Gives the right to the account this launcher runs under, after Windows' question. The account is read
/// before: the question may be answered with another administrator's password.
pub fn allow(home: &Home) -> Result<State, String> {
    let now = state(home);
    if now.status == "ready" {
        return Ok(now);
    }
    let sid = own_sid().ok_or("large_pages_account")?;
    match elevate::run_self(&format!("{} {sid}", elevate::LARGE_PAGES))? {
        0 => {}
        code => return Err(format!("large_pages_failed:{code}")),
    }
    Ok(given(home))
}

/// Windows gave the right: that is the answer, also when the note of it cannot be written.
fn given(home: &Home) -> State {
    let _ = home::write_atomic(&home.launcher().join(NOTE), home::now().to_string().as_bytes());
    State { granted: true, ..state(home) }
}

/// `S-1-<digits>(-<digits>)*`: nothing else reaches a command line or Windows.
fn sid_ok(sid: &str) -> bool {
    sid.len() <= 184 && sid.strip_prefix("S-1-").is_some_and(|rest| rest.split('-').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())))
}

struct Local(*mut c_void);
impl Drop for Local {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: memory Windows gave us to free with this call.
            unsafe {
                let _ = LocalFree(Some(HLOCAL(self.0)));
            }
        }
    }
}

struct Policy(LSA_HANDLE);
impl Drop for Policy {
    fn drop(&mut self) {
        // SAFETY: the handle of a policy that was opened.
        unsafe {
            let _ = LsaClose(self.0);
        }
    }
}

/// The elevated run: adds the right to `sid` in Windows' local policy. 0, or Windows' error number.
pub fn grant(sid: &str) -> u32 {
    if !sid_ok(sid) {
        return ERROR_INVALID_PARAMETER.0;
    }
    let mut account = PSID::default();
    // SAFETY: a string of ours and an out value; what comes back is freed by its guard.
    if let Err(e) = unsafe { ConvertStringSidToSidW(&HSTRING::from(sid), &mut account) } {
        let code = e.code().0 as u32 & 0xFFFF;
        return if code == 0 { ERROR_INVALID_PARAMETER.0 } else { code };
    }
    let _account = Local(account.0);
    let attributes = LSA_OBJECT_ATTRIBUTES { Length: size_of::<LSA_OBJECT_ATTRIBUTES>() as u32, ..Default::default() };
    let mut policy = LSA_HANDLE::default();
    let mut name: Vec<u16> = RIGHT.encode_utf16().collect();
    let bytes = (name.len() * 2) as u16;
    name.push(0);
    let right = LSA_UNICODE_STRING { Length: bytes, MaximumLength: bytes + 2, Buffer: PWSTR(name.as_mut_ptr()) };
    // SAFETY: structures of ours that live through the calls; the policy is closed by its guard.
    unsafe {
        let opened = LsaOpenPolicy(None, &attributes, (POLICY_CREATE_ACCOUNT | POLICY_LOOKUP_NAMES) as u32, &mut policy);
        match LsaNtStatusToWinError(opened) {
            0 => {}
            code => return code,
        }
        let policy = Policy(policy);
        LsaNtStatusToWinError(LsaAddAccountRights(policy.0, account, &[right]))
    }
}

fn token() -> Option<Handle> {
    let mut token = HANDLE::default();
    // SAFETY: this process' own token, for reading, closed by its guard.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.ok()?;
    Some(Handle(token))
}

/// One piece of the token's information, in memory aligned for its structure.
fn asked(token: &Handle, what: TOKEN_INFORMATION_CLASS) -> Option<(Vec<u64>, usize)> {
    let mut size = 0u32;
    // SAFETY: the first call only asks for the size; the second gets a buffer of that size.
    unsafe {
        let _ = GetTokenInformation(token.0, what, None, 0, &mut size);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u64; (size as usize).div_ceil(8)];
        GetTokenInformation(token.0, what, Some(data.as_mut_ptr().cast()), size, &mut size).ok()?;
        Some((data, size as usize))
    }
}

/// Whether this program's session has the right: there, turned on or not.
fn session_has_it() -> Option<bool> {
    let mut wanted = LUID::default();
    // SAFETY: a constant name and an out value.
    unsafe { LookupPrivilegeValueW(None, SE_LOCK_MEMORY_NAME, &mut wanted) }.ok()?;
    let (data, size) = asked(&token()?, TokenPrivileges)?;
    let head = std::mem::offset_of!(TOKEN_PRIVILEGES, Privileges);
    if size < head {
        return None;
    }
    // SAFETY: Windows wrote a TOKEN_PRIVILEGES there, and the entries read are inside what it wrote.
    let rights = unsafe {
        let count = (*data.as_ptr().cast::<TOKEN_PRIVILEGES>()).PrivilegeCount as usize;
        let first = data.as_ptr().cast::<u8>().add(head).cast::<LUID_AND_ATTRIBUTES>();
        std::slice::from_raw_parts(first, count.min((size - head) / size_of::<LUID_AND_ATTRIBUTES>()))
    };
    Some(rights.iter().any(|r| r.Luid.LowPart == wanted.LowPart && r.Luid.HighPart == wanted.HighPart))
}

/// An administrator's account running an ordinary program: UAC leaves the right out of it.
fn limited_administrator() -> Option<bool> {
    let (data, size) = asked(&token()?, TokenElevationType)?;
    // SAFETY: Windows wrote a TOKEN_ELEVATION_TYPE there.
    (size >= size_of::<TOKEN_ELEVATION_TYPE>()).then(|| unsafe { *data.as_ptr().cast::<TOKEN_ELEVATION_TYPE>() } == TokenElevationTypeLimited)
}

fn own_sid() -> Option<String> {
    let (data, size) = asked(&token()?, TokenUser)?;
    if size < size_of::<TOKEN_USER>() {
        return None;
    }
    let mut text = PWSTR::null();
    // SAFETY: Windows wrote a TOKEN_USER there, whose SID is inside the same memory; the string is freed
    // by its guard after it is copied.
    let sid = unsafe {
        ConvertSidToStringSidW((*data.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut text).ok()?;
        let _text = Local(text.0.cast());
        text.to_string().ok()?
    };
    sid_ok(&sid).then_some(sid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;

    #[test]
    fn should_take_only_a_sid() {
        for good in ["S-1-5-21-3623811015-3361044348-30300820-1001", "S-1-5-32-544", "S-1-1-0", "S-1-5-18"] {
            assert!(sid_ok(good), "{good}");
        }
        for bad in [
            "", "S-1-", "S-1-5-", "S-1--5", "S-2-5-21-1001", "s-1-5-21-1001", "*S-1-5-21-1001", "S-1-5-21-1001 ", "S-1-5-21-1001,BUILTIN\\Users",
            "S-1-5-21-1001 --other", "S-1-5-21-1001\r\nSeDebugPrivilege = *S-1-1-0", "Administrators",
        ] {
            assert!(!sid_ok(bad), "{bad:?}");
            assert_eq!(grant(bad), 87, "refused before Windows is asked anything");
        }
        assert!(!sid_ok(&format!("S-1-{}", "1".repeat(200))));
    }

    /// Reads this test's own session and changes nothing.
    #[test]
    fn should_say_what_this_session_has() {
        let s = Scratch::new("large-pages");
        let now = state(&s.0);
        assert!(["ready", "admin_start", "missing"].contains(&now.status), "{now:?}");
        assert!(!now.granted && now.right == "SeLockMemoryPrivilege");
        home::write_atomic(&s.0.launcher().join(NOTE), b"1").unwrap();
        assert!(state(&s.0).granted);
        assert!(own_sid().is_some_and(|sid| sid.starts_with("S-1-5-")));
    }

    /// Windows gave the right: a note that cannot be written makes no error of it.
    #[test]
    fn should_say_it_was_given_when_the_note_cannot_be_written() {
        let s = Scratch::new("large-pages-note");
        std::fs::write(s.0.launcher(), "in the way").unwrap();
        assert!(given(&s.0).granted && !state(&s.0).granted);
    }
}
