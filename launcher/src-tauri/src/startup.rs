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

#[cfg(windows)]
fn show_logo(app: &AppHandle) -> bool {
    WebviewWindowBuilder::new(app, INTRO, tauri::WebviewUrl::App("vs-intro.html".into()))
        .title("Scuba Private")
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
            if title == "SUSPECT-ready" {
                INTRO_FINISHED.notify_one();
            }
        })
        .build()
        .is_ok()
}

#[cfg(not(windows))]
fn show_logo(_: &AppHandle) -> bool {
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
    let main = WebviewWindowBuilder::from_config(app, config)?;
    let logo = show_logo(app);
    if let Err(error) = main.build() {
        dismiss(app);
        return Err(error.into());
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
