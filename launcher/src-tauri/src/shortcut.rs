// SPDX-License-Identifier: GPL-3.0-or-later
//! Start without the launcher: a desktop shortcut to this program with `--play`, as VODKA's
//! launcher makes one (its `shortcut.rs`, "Create shortcut" in Settings). The same `--play` goes in
//! Steam's launch options. The shortcut names this program, so a start always uses the saved
//! settings. It is made and removed only when the player presses the button, and a file this
//! launcher did not make is never replaced or removed.

use std::path::{Path, PathBuf};

/// What a shortcut (or Steam) gives this program: the same start as the window's Play.
pub const ARG: &str = "--play";
/// The names tried in turn: the second when the first is another file of the player's.
const NAMES: [&str; 2] = ["Scuba.lnk", "Scuba (2).lnk"];
/// What it was called up to 2.1.3: found and removed, never made.
const BEFORE: [&str; 2] = ["Scuba Private.lnk", "Scuba Private (2).lnk"];
const DESCRIPTION: &str = "Scuba";

/// The command a shortcut or Steam runs: the program quoted, then `--play`.
pub fn command(exe: &Path) -> String {
    format!("\"{}\" {ARG}", exe.display())
}

/// What a `.lnk` file starts.
#[derive(Debug, PartialEq)]
struct Link {
    target: PathBuf,
    args: String,
    folder: PathBuf,
}

fn same(a: &Path, b: &Path) -> bool {
    a.as_os_str().to_string_lossy().to_lowercase() == b.as_os_str().to_string_lossy().to_lowercase()
}

fn ours(path: &Path, exe: &Path) -> bool {
    read(path).is_some_and(|l| same(&l.target, exe) && l.args.trim() == ARG)
}

/// The name (without `.lnk`) of our shortcut on that desktop, if there is one.
pub fn look(desktop: &Path, exe: &Path) -> Option<String> {
    NAMES.iter().chain(&BEFORE).find(|n| ours(&desktop.join(n), exe)).map(|n| n.trim_end_matches(".lnk").to_string())
}

/// Makes the shortcut: `(true, name)` when made now, `(false, name)` when it was already there.
pub fn make(desktop: &Path, exe: &Path) -> Result<(bool, String), String> {
    if !desktop.is_dir() {
        return Err("no_desktop".into());
    }
    if !exe.is_absolute() || !exe.is_file() {
        return Err("no_launcher".into());
    }
    if let Some(name) = look(desktop, exe) {
        return Ok((false, name));
    }
    for name in NAMES {
        let path = desktop.join(name);
        // Taken only if it is not there yet: a file of the player's is never written over.
        if std::fs::OpenOptions::new().write(true).create_new(true).open(&path).is_err() {
            continue;
        }
        if let Err(e) = write(&path, exe) {
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        return Ok((true, name.trim_end_matches(".lnk").to_string()));
    }
    Err("shortcut_taken".into())
}

/// Removes our shortcut: its name, or `None` when there was none.
pub fn remove(desktop: &Path, exe: &Path) -> Result<Option<String>, String> {
    let mut gone = None;
    for name in NAMES.into_iter().chain(BEFORE) {
        let path = desktop.join(name);
        if ours(&path, exe) {
            std::fs::remove_file(&path).map_err(|e| e.to_string())?;
            gone = Some(name.trim_end_matches(".lnk").to_string());
        }
    }
    Ok(gone)
}

/// Runs `f` with a shell link object, on a thread of its own (a clean COM apartment).
fn with_link<T: Send + 'static>(f: impl FnOnce(&windows::Win32::UI::Shell::IShellLinkW) -> windows::core::Result<T> + Send + 'static) -> Option<T> {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::ShellLink;
    std::thread::spawn(move || {
        // SAFETY: every interface is used and dropped on this thread, before CoUninitialize.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok()?;
            let out = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).and_then(|link| f(&link)).ok();
            CoUninitialize();
            out
        }
    })
    .join()
    .ok()
    .flatten()
}

fn text(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())])
}

/// What a shortcut file starts; `None` for anything that is not a shortcut. Nothing is run.
fn read(path: &Path) -> Option<Link> {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::{IPersistFile, STGM_READ};
    // A shortcut is small: anything big is not one, and is not opened as one.
    if !std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && m.len() > 0 && m.len() < 1 << 20) {
        return None;
    }
    let file = HSTRING::from(path.as_os_str());
    with_link(move |link| {
        let (mut target, mut args, mut folder) = (vec![0u16; 32768], vec![0u16; 4096], vec![0u16; 32768]);
        // SAFETY: the buffers live through each call; the link is only loaded and read.
        unsafe {
            link.cast::<IPersistFile>()?.Load(&file, STGM_READ)?;
            link.GetPath(&mut target, std::ptr::null_mut(), 0)?;
            link.GetArguments(&mut args)?;
            link.GetWorkingDirectory(&mut folder)?;
        }
        Ok(Link { target: text(&target).into(), args: text(&args), folder: text(&folder).into() })
    })
}

fn write(path: &Path, exe: &Path) -> Result<(), String> {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::IPersistFile;
    let (file, target, folder) = (HSTRING::from(path.as_os_str()), HSTRING::from(exe.as_os_str()), HSTRING::from(exe.parent().unwrap_or(exe).as_os_str()));
    with_link(move |link| {
        // SAFETY: owned, NUL-terminated strings that live through each call.
        unsafe {
            link.SetPath(&target)?;
            link.SetArguments(&HSTRING::from(ARG))?;
            link.SetWorkingDirectory(&folder)?;
            link.SetIconLocation(&target, 0)?;
            link.SetDescription(&HSTRING::from(DESCRIPTION))?;
            link.cast::<IPersistFile>()?.Save(&file, true)
        }
    })
    .ok_or_else(|| "shortcut_failed".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;

    fn fixture(name: &str) -> (Scratch, PathBuf, PathBuf) {
        let s = Scratch::new(name);
        let desktop = s.0.root.join("Escritorio de prueba");
        let exe = s.0.root.join("Juegos ñ").join("Scuba-Private-Launcher.exe");
        std::fs::create_dir_all(&desktop).unwrap();
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "x").unwrap();
        (s, desktop, exe)
    }

    #[test]
    fn the_command_quotes_the_launcher_and_asks_for_play() {
        assert_eq!(command(Path::new(r"D:\Juegos\Scuba\Scuba-Launcher.exe")), r#""D:\Juegos\Scuba\Scuba-Launcher.exe" --play"#);
    }

    #[test]
    fn a_shortcut_starts_this_launcher_with_play_and_comes_and_goes_once() {
        let (_s, desktop, exe) = fixture("shortcut-round");
        assert_eq!(look(&desktop, &exe), None);
        assert_eq!(make(&desktop, &exe).unwrap(), (true, "Scuba".to_string()));
        let link = read(&desktop.join(NAMES[0])).unwrap();
        assert!(same(&link.target, &exe), "{link:?}");
        assert_eq!((link.args.as_str(), link.folder.as_path()), (ARG, exe.parent().unwrap()));
        assert_eq!(look(&desktop, &exe).as_deref(), Some("Scuba"));
        assert_eq!(make(&desktop, &exe).unwrap(), (false, "Scuba".to_string()));
        assert!(!desktop.join(NAMES[1]).exists(), "no second shortcut");
        assert_eq!(remove(&desktop, &exe).unwrap().as_deref(), Some("Scuba"));
        assert!(!desktop.join(NAMES[0]).exists());
        assert_eq!(remove(&desktop, &exe).unwrap(), None);
    }

    #[test]
    fn a_shortcut_of_the_earlier_name_is_still_ours() {
        let (_s, desktop, exe) = fixture("shortcut-before");
        write(&desktop.join(BEFORE[0]), &exe).unwrap();
        assert_eq!(make(&desktop, &exe).unwrap(), (false, "Scuba Private".to_string()));
        assert!(!desktop.join(NAMES[0]).exists(), "no second shortcut");
        assert_eq!(remove(&desktop, &exe).unwrap().as_deref(), Some("Scuba Private"));
        assert!(!desktop.join(BEFORE[0]).exists());
    }

    #[test]
    fn a_file_of_the_player_is_never_written_over_nor_removed() {
        let (_s, desktop, exe) = fixture("shortcut-taken");
        std::fs::write(desktop.join(NAMES[0]), "personal").unwrap();
        assert_eq!(make(&desktop, &exe).unwrap(), (true, "Scuba (2)".to_string()));
        assert_eq!(remove(&desktop, &exe).unwrap().as_deref(), Some("Scuba (2)"));
        assert_eq!(std::fs::read(desktop.join(NAMES[0])).unwrap(), b"personal");
        // A shortcut to another program with --play is not ours either.
        let other = exe.with_file_name("other.exe");
        std::fs::write(&other, "y").unwrap();
        write(&desktop.join(NAMES[1]), &other).unwrap();
        assert_eq!(look(&desktop, &exe), None);
        assert_eq!(make(&desktop, &exe).unwrap_err(), "shortcut_taken");
        assert_eq!(remove(&desktop, &exe).unwrap(), None);
        assert!(desktop.join(NAMES[1]).is_file() && std::fs::read(desktop.join(NAMES[0])).unwrap() == b"personal");
        assert_eq!(make(&desktop.join("missing"), &exe).unwrap_err(), "no_desktop");
        assert!(!desktop.join("missing").exists());
    }
}
