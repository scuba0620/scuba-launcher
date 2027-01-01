//! Native launch handoff. The logo has no privileges, update callbacks or app state.
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewWindowBuilder, WindowEvent};

const MAIN: &str = "main";
const INTRO: &str = "vs-intro";
const MAX_WAIT: Duration = Duration::from_secs(12);
// The logo and the main page load concurrently. Notify retains one permit if
// the animation completes before the launcher sends its ready command.
static INTRO_FINISHED: tokio::sync::Notify = tokio::sync::Notify::const_new();
const INTRO_FAILSAFE: Duration = Duration::from_secs(4);

// This launcher has one main window for its entire lifetime. In particular a
// delayed watchdog must never reshow it after the game has minimized it.
static SHOWN: AtomicBool = AtomicBool::new(false);
static CLOSED: AtomicBool = AtomicBool::new(false);

/// Tells a page before it loads whose mark it has: the intro asks the launcher nothing, and the first page may
/// have to say that the settings cannot be read.
fn mark_script(odin: bool) -> String {
    format!("window.SCUBA_ODIN = {odin};")
}

/// The window's and the taskbar's icon: Odin's in Odin mode, else Scuba's. The program file keeps Scuba's.
#[cfg(windows)]
pub(super) fn show_icon(app: &AppHandle, odin: bool) {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SendMessageW, ICON_BIG, ICON_SMALL, SM_CXICON, SM_CXSMICON, WM_SETICON};
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(hwnd) = handle.get_webview_window(MAIN).and_then(|w| w.hwnd().ok()) else { return };
        // SAFETY: the launcher's own window, on its own thread; the icons are never destroyed.
        unsafe {
            for (kind, side) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
                if let Some(icon) = icon_of(odin, GetSystemMetrics(side).max(16)) {
                    SendMessageW(HWND(hwnd.0 as _), WM_SETICON, Some(WPARAM(kind as usize)), Some(LPARAM(icon)));
                }
            }
        }
    });
}

#[cfg(not(windows))]
pub(super) fn show_icon(_: &AppHandle, _: bool) {}

/// The icon of this side, made once and kept for as long as the launcher runs.
#[cfg(windows)]
fn icon_of(odin: bool, side: i32) -> Option<isize> {
    use windows::Win32::UI::WindowsAndMessaging::{CreateIconFromResourceEx, LR_DEFAULTCOLOR};
    static MADE: std::sync::Mutex<Vec<((bool, i32), isize)>> = std::sync::Mutex::new(Vec::new());
    let mut made = MADE.lock().ok()?;
    if let Some((_, icon)) = made.iter().find(|(of, _)| *of == (odin, side)) {
        return Some(*icon);
    }
    let file: &[u8] = if odin { include_bytes!("../../branding/odin.ico") } else { include_bytes!("../../branding/scuba.ico") };
    // SAFETY: one whole picture of an icon file, which Windows copies.
    let icon = unsafe { CreateIconFromResourceEx(picture_of(file, side as usize)?, true, 0x0003_0000, side, side, LR_DEFAULTCOLOR) }.ok()?;
    made.push(((odin, side), icon.0 as isize));
    Some(icon.0 as isize)
}

/// The smallest picture of an .ico file that has this side, else its largest.
#[cfg(any(windows, test))]
fn picture_of(file: &[u8], side: usize) -> Option<&[u8]> {
    let count = usize::from(u16::from_le_bytes(file.get(4..6)?.try_into().ok()?));
    let mut pictures: Vec<(usize, &[u8])> = file.get(6..)?.chunks_exact(16).take(count).filter_map(|entry| {
        let number = |at: usize| Some(u32::from_le_bytes(entry.get(at..at + 4)?.try_into().ok()?) as usize);
        let (size, from) = (number(8)?, number(12)?);
        // 0 stands for 256.
        Some((match entry[0] { 0 => 256, n => usize::from(n) }, file.get(from..from.checked_add(size)?)?))
    }).collect();
    pictures.sort_by_key(|(of, _)| *of);
    pictures.iter().find(|(of, _)| *of >= side).or(pictures.last()).map(|(_, bytes)| *bytes)
}

#[cfg(windows)]
fn show_logo(app: &AppHandle, odin: bool) -> bool {
    WebviewWindowBuilder::new(app, INTRO, tauri::WebviewUrl::App("vs-intro.html".into()))
        .initialization_script(mark_script(odin))
        .title("Scuba")
        .inner_size(136.0, 96.0)
        .center()
        .resizable(false)
        .decorations(false)
        .shadow(false)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .transparent(true)
        .background_color(tauri::window::Color(0, 0, 0, 0))
        .no_redirection_bitmap(true)
        // The frameless intro signals completion without any IPC permissions.
        .on_document_title_changed(|_, title| {
            if title == "SCUBA-ready" {
                INTRO_FINISHED.notify_one();
            }
        })
        .build()
        .is_ok()
}

#[cfg(not(windows))]
fn show_logo(_: &AppHandle, _: bool) -> bool {
    false
}

fn dismiss(app: &AppHandle) {
    if let Some(logo) = app.get_webview_window(INTRO) {
        let _ = logo.hide();
        let _ = logo.destroy();
    }
}

fn reveal(app: &AppHandle, dismiss_logo: bool) -> bool {
    if CLOSED.load(Ordering::Acquire) {
        return false;
    }
    let Some(main) = app.get_webview_window(MAIN) else {
        return false;
    };
    if !SHOWN.swap(true, Ordering::AcqRel) {
        if main.show().is_err() {
            SHOWN.store(false, Ordering::Release);
            return false;
        }
        let _ = main.set_focus();
        if dismiss_logo {
            dismiss(app);
        }
    }
    true
}

pub(super) fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let app = app.handle();
    let config = app.config().app.windows.iter().find(|w| w.label == MAIN)
        .ok_or("missing launcher window configuration")?;
    // The main window uses its original config, but starts hidden. Creating
    // the logo first lets it paint while WebView2 loads the launcher.
    let home = crate::home::Home::find().ok();
    let odin = home.as_ref().is_some_and(|home| crate::home::Config::load(home).odin);
    let main = WebviewWindowBuilder::from_config(app, config)?.initialization_script(mark_script(odin));
    let logo = show_logo(app, odin);
    if let Err(error) = main.build() {
        dismiss(app);
        return Err(error.into());
    }
    if odin {
        show_icon(app, true);
    }
    // A shortcut made in Windows since the last time, or one that could not be changed then.
    if let Some(home) = home {
        let handle = app.clone();
        let _ = std::thread::Builder::new().name("shortcut-icons".into()).spawn(move || crate::dress_shortcuts(&handle, &home, odin));
    }
    if !logo || app.get_webview_window(INTRO).is_none() {
        reveal(app, false);
        return Ok(());
    }

    // Neither a failed renderer nor a missing ready notification should leave
    // the launcher invisible. This path never acknowledges a successful update.
    let handle = app.clone();
    if std::thread::Builder::new().name("vs-intro-timeout".into()).spawn(move || {
        std::thread::sleep(MAX_WAIT);
        if !SHOWN.load(Ordering::Acquire) && !CLOSED.load(Ordering::Acquire) {
            let display = handle.clone();
            let _ = handle.run_on_main_thread(move || { reveal(&display, true); });
        }
    }).is_err() {
        reveal(app, true);
    }
    Ok(())
}

pub(super) fn window_event(window: &tauri::Window, event: &WindowEvent) {
    if !matches!(event, WindowEvent::Destroyed) {
        return;
    }
    match window.label() {
        MAIN => {
            CLOSED.store(true, Ordering::Release);
            dismiss(window.app_handle());
        }
        INTRO if !SHOWN.load(Ordering::Acquire) => {
            INTRO_FINISHED.notify_one();
            reveal(window.app_handle(), false);
        }
        _ => {}
    }
}

pub(super) async fn ready(window: &tauri::WebviewWindow, failed: bool) -> bool {
    if window.label() != MAIN {
        return false;
    }
    let app = window.app_handle();
    if !failed && !SHOWN.load(Ordering::Acquire) && app.get_webview_window(INTRO).is_some() {
        // A missing intro script must never trap the launcher behind the logo.
        let _ = tokio::time::timeout(INTRO_FAILSAFE, INTRO_FINISHED.notified()).await;
    }
    reveal(app, true) && !failed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_marks_have_a_picture_for_every_size_of_icon() {
        for file in [&include_bytes!("../../branding/scuba.ico")[..], include_bytes!("../../branding/odin.ico")] {
            for (side, gets) in [(16, 16), (20, 24), (32, 32), (40, 48), (64, 64), (96, 128), (256, 256), (400, 256)] {
                let png = picture_of(file, side).unwrap();
                assert!(png.starts_with(b"\x89PNG"));
                assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), gets, "{side}");
            }
        }
        assert!(picture_of(b"", 16).is_none());
    }

    /// Windows takes both, and gives the same one again.
    #[cfg(windows)]
    #[test]
    fn windows_makes_an_icon_of_both_marks() {
        let icons = [true, false].map(|odin| [16, 32].map(|side| icon_of(odin, side).expect("an icon")));
        assert_ne!(icons[0], icons[1]);
        assert_eq!(icon_of(true, 32), Some(icons[0][1]));
    }
}
