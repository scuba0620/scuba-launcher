// SPDX-License-Identifier: GPL-3.0-or-later
//! The player's own MFG Unlocker (dashdogy's, MIT licence, unofficial: not NVIDIA's). It lifts
//! NVIDIA's limits on frame generation. An engine up to 2.0.0-beta loads it from `SUSPECT_MFG_UNLOCKER`
//! (`load_mfg_unlocker` of its `streamline.rs`), and leaves it out when the DLSS INT8 package does frame
//! generation (the two crash together); in a later one that variable says whether to unlock, and the file
//! goes in the version's `mfg` folder (`toml_start.rs`). This launcher neither ships
//! nor downloads it: the player points to the `MFGUnlocker.dll` they downloaded, and only an
//! existing `.dll` file is taken. Its SHA-256 and whether it has a valid Authenticode signature
//! are said; it is usually unsigned, which is said, not refused.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// What a start of an engine up to 2.0.0-beta sets to the file's absolute path.
pub const ENV: &str = "SUSPECT_MFG_UNLOCKER";

#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct Unlocker {
    /// The path as chosen.
    pub path: String,
    /// Still an existing `.dll` file; a start leaves it out otherwise, and `why` says why.
    pub there: bool,
    pub why: &'static str,
    pub sha256: String,
    /// A valid Authenticode signature, checked offline (no revocation lookup).
    pub signed: bool,
    /// The name its certificate is issued to, where it is signed.
    pub signer: String,
}

/// The file a start hands the engine: an absolute path to an existing `.dll` file. Errors are
/// the window's codes (`e_<code>`).
pub fn usable(path: &str) -> Result<PathBuf, &'static str> {
    let path = path.trim();
    let p = Path::new(path);
    if path.is_empty() {
        Err("mfg_none")
    } else if !p.is_absolute() {
        Err("mfg_not_absolute")
    } else if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll")) {
        Err("mfg_not_dll")
    } else if !p.is_file() {
        Err("mfg_missing")
    } else {
        Ok(p.to_path_buf())
    }
}

/// What the window says of the chosen file; `None`: none chosen.
pub fn look(path: &str) -> Option<Unlocker> {
    if path.trim().is_empty() {
        return None;
    }
    let file = match usable(path) {
        Ok(file) => file,
        Err(why) => return Some(Unlocker { path: path.into(), why, ..Unlocker::default() }),
    };
    let signer = signed_by(&file);
    Some(Unlocker {
        path: file.display().to_string(),
        there: true,
        why: "",
        sha256: crate::update::sha256_file(&file).unwrap_or_default(),
        signed: signer.is_some(),
        signer: signer.unwrap_or_default(),
    })
}

/// Whether a start hands the engine an MFG Unlocker: the chosen file is usable.
pub fn set(path: &str) -> bool {
    usable(path).is_ok()
}

/// The name the certificate of a valid Authenticode signature of `path` is issued to ("" where
/// Windows gives none); `None`: unsigned, or not validly signed. Offline: no revocation lookup and
/// no retrieval but from the cache (`WinVerifyTrust`, as `verify` of the engine's
/// `streamline.rs`).
fn signed_by(path: &Path) -> Option<String> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);
    #[repr(C)]
    struct FileInfo {
        size: u32,
        path: *const u16,
        file: *mut c_void,
        subject: *const Guid,
    }
    #[repr(C)]
    struct TrustData {
        size: u32,
        policy_callback_data: *mut c_void,
        sip_client_data: *mut c_void,
        ui_choice: u32,
        revocation_checks: u32,
        union_choice: u32,
        file: *mut FileInfo,
        state_action: u32,
        state_data: *mut c_void,
        url_reference: *const u16,
        provider_flags: u32,
        ui_context: u32,
        signature_settings: *mut c_void,
    }
    /// The start of `CRYPT_PROVIDER_CERT` (`wintrust.h`): what is read of it.
    #[repr(C)]
    struct ProviderCert {
        size: u32,
        cert: *const c_void,
    }
    #[link(name = "wintrust")]
    extern "system" {
        fn WinVerifyTrust(window: *mut c_void, action: *const Guid, data: *mut TrustData) -> i32;
        fn WTHelperProvDataFromStateData(state: *mut c_void) -> *mut c_void;
        fn WTHelperGetProvSignerFromChain(provider: *mut c_void, signer: u32, counter_signer: i32, counter: u32) -> *mut c_void;
        fn WTHelperGetProvCertFromChain(signer: *mut c_void, cert: u32) -> *mut ProviderCert;
    }
    #[link(name = "crypt32")]
    extern "system" {
        fn CertGetNameStringW(cert: *const c_void, kind: u32, flags: u32, kind_parameter: *const c_void, name: *mut u16, length: u32) -> u32;
    }
    /// `CERT_NAME_SIMPLE_DISPLAY_TYPE`.
    const SIMPLE_DISPLAY: u32 = 4;
    const GENERIC_VERIFY_V2: Guid = Guid(0x00aa_c56b, 0xcd44, 0x11d0, [0x8c, 0xc2, 0x00, 0xc0, 0x4f, 0xc2, 0x95, 0xee]);
    let name: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut file = FileInfo { size: size_of::<FileInfo>() as u32, path: name.as_ptr(), file: std::ptr::null_mut(), subject: std::ptr::null() };
    let mut data = TrustData {
        size: size_of::<TrustData>() as u32,
        policy_callback_data: std::ptr::null_mut(),
        sip_client_data: std::ptr::null_mut(),
        ui_choice: 2,         // WTD_UI_NONE
        revocation_checks: 0, // WTD_REVOKE_NONE
        union_choice: 1,      // WTD_CHOICE_FILE
        file: &mut file,
        state_action: 1, // WTD_STATEACTION_VERIFY
        state_data: std::ptr::null_mut(),
        url_reference: std::ptr::null(),
        provider_flags: 0x1010, // WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE
        ui_context: 0,
        signature_settings: std::ptr::null_mut(),
    };
    // SAFETY: structures of the layouts `wintrust.h` gives, alive for the calls; the signer's
    // certificate is read from the verification's state while it is open (the first certificate
    // of the first signer's chain is the one it signed with), and the state is closed again.
    unsafe {
        let status = WinVerifyTrust(std::ptr::null_mut(), &GENERIC_VERIFY_V2, &mut data);
        let signer = (status == 0).then(|| {
            let provider = WTHelperProvDataFromStateData(data.state_data);
            let first = if provider.is_null() { std::ptr::null_mut() } else { WTHelperGetProvSignerFromChain(provider, 0, 0, 0) };
            let cert = if first.is_null() { std::ptr::null_mut() } else { WTHelperGetProvCertFromChain(first, 0) };
            if cert.is_null() || (*cert).cert.is_null() {
                return String::new();
            }
            let mut name = [0u16; 256];
            let length = CertGetNameStringW((*cert).cert, SIMPLE_DISPLAY, 0, std::ptr::null(), name.as_mut_ptr(), name.len() as u32);
            // The count includes the terminating null; 1 is no name.
            if length > 1 { String::from_utf16_lossy(&name[..length as usize - 1]) } else { String::new() }
        });
        data.state_action = 2; // WTD_STATEACTION_CLOSE
        WinVerifyTrust(std::ptr::null_mut(), &GENERIC_VERIFY_V2, &mut data);
        signer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;

    #[test]
    fn should_take_only_an_existing_dll_file() {
        let s = Scratch::new("unlocker");
        let dll = s.0.root.join("MFGUnlocker.dll");
        let path = dll.display().to_string();
        assert_eq!(usable(""), Err("mfg_none"));
        assert_eq!(usable("MFGUnlocker.dll"), Err("mfg_not_absolute"));
        assert_eq!(usable(&path), Err("mfg_missing"));
        std::fs::write(s.0.root.join("readme.txt"), "x").unwrap();
        assert_eq!(usable(&s.0.root.join("readme.txt").display().to_string()), Err("mfg_not_dll"));
        std::fs::create_dir_all(s.0.root.join("folder.dll")).unwrap();
        assert_eq!(usable(&s.0.root.join("folder.dll").display().to_string()), Err("mfg_missing"), "a folder is not a file");
        std::fs::write(&dll, b"not a real library").unwrap();
        assert_eq!(usable(&format!("  {path} ")), Ok(dll.clone()));
        assert!(usable(&s.0.root.join("Other.DLL").display().to_string()).is_err_and(|e| e == "mfg_missing"), "any case of .dll");
        assert!(set(&path) && !set(""));
    }

    /// The window is told the file's SHA-256 and that an unsigned one is unsigned, without refusing it.
    #[test]
    fn should_say_the_hash_and_the_signature_of_the_file() {
        let s = Scratch::new("unlocker-look");
        assert_eq!(look(" "), None);
        let dll = s.0.root.join("MFGUnlocker.dll");
        let gone = look(&dll.display().to_string()).unwrap();
        assert!(!gone.there && gone.why == "mfg_missing" && gone.sha256.is_empty());
        std::fs::write(&dll, b"program").unwrap();
        let found = look(&dll.display().to_string()).unwrap();
        assert!(found.there && found.why.is_empty());
        assert_eq!(found.sha256, hex::encode(<sha2::Sha256 as sha2::Digest>::digest(b"program")));
        assert!(!found.signed && found.signer.is_empty(), "unsigned: said, not refused");
    }
}
