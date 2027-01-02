// SPDX-License-Identifier: GPL-3.0-or-later
//! Test-only guard: every Tauri API the window's script uses has its permission in the capability,
//! and no browser dialog (confirm/alert/prompt) is left. Launcher 0.4.0 used `confirm()`, which the
//! dialog plugin routes to `plugin:dialog|message` (not granted, so it failed) and turns into a
//! promise (so a bare `if (!confirm(..))` never stopped anything). And every command is of both sides, the
//! window's and the program's, and every option of the engine is on a page of the window.

use std::collections::BTreeSet;

const CAPABILITY: &str = include_str!("../capabilities/default.json");
const SCRIPTS: [(&str, &str); 7] = [("app.js", include_str!("../../ui/app.js")), ("settings.js", include_str!("../../ui/settings.js")), ("tools.js", include_str!("../../ui/tools.js")), ("scuba.js", include_str!("../../ui/scuba.js")), ("discord.js", include_str!("../../ui/discord.js")), ("modlist.js", include_str!("../../ui/modlist.js")), ("hyper.js", include_str!("../../ui/hyper.js"))];
const INDEX_HTML: &str = include_str!("../../ui/index.html");

/// What the script may call and the permission each one needs. Any `T.<ns>.<fn>` not listed fails
/// the test, so a new API cannot be used without deciding its permission here.
const API_PERMISSIONS: &[(&str, &[&str])] = &[
    ("T.core.invoke", &["core:default"]),
    ("T.event.listen", &["core:default"]),
    ("T.window.getCurrentWindow", &["core:default"]),
    ("T.dialog.open", &["dialog:allow-open"]),
    ("T.dialog.save", &["dialog:allow-save"]),
    // ask/confirm/message all reach `plugin:dialog|message`; allow-ask/allow-confirm are its aliases.
    ("T.dialog.confirm", &["dialog:allow-message", "dialog:allow-confirm", "dialog:allow-ask"]),
    ("T.dialog.ask", &["dialog:allow-message", "dialog:allow-ask", "dialog:allow-confirm"]),
    ("T.dialog.message", &["dialog:allow-message"]),
    ("win.minimize(", &["core:window:allow-minimize"]),
    ("win.toggleMaximize(", &["core:window:allow-toggle-maximize"]),
    ("win.close(", &["core:window:allow-close"]),
];

fn granted() -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(CAPABILITY).expect("capability JSON");
    v["permissions"]
        .as_array()
        .expect("permissions array")
        .iter()
        .filter_map(|p| p.as_str().map(str::to_owned))
        .collect()
}

/// The script without whole-line `//` comments (they may name the forbidden calls on purpose).
fn code_lines(src: &str) -> impl Iterator<Item = (usize, &str)> {
    src.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")).map(|(i, l)| (i + 1, l))
}

/// Every line of code of the window: the script, the line's number and the line.
fn window_lines() -> impl Iterator<Item = (&'static str, usize, &'static str)> {
    SCRIPTS.iter().flat_map(|(name, src)| code_lines(src).map(move |(n, l)| (*name, n, l)))
}

/// Byte offsets where `name(` is called as a free function (not `x.name(` and not `othername(`).
fn free_calls(line: &str, name: &str) -> Vec<usize> {
    let needle = format!("{name}(");
    line.match_indices(&needle)
        .map(|(i, _)| i)
        .filter(|&i| {
            let before = line[..i].chars().next_back();
            !matches!(before, Some(c) if c.is_alphanumeric() || c == '_' || c == '$' || c == '.')
        })
        .collect()
}

#[test]
fn every_tauri_api_the_ui_uses_is_granted_by_the_capability() {
    let granted = granted();
    let mut missing = Vec::new();
    for (api, perms) in API_PERMISSIONS {
        if SCRIPTS.iter().any(|(_, src)| src.contains(api)) && !perms.iter().any(|p| granted.iter().any(|g| g == p)) {
            missing.push(format!("{api} needs one of {perms:?}"));
        }
    }
    if INDEX_HTML.contains("data-tauri-drag-region") && !granted.iter().any(|g| g == "core:window:allow-start-dragging") {
        missing.push("data-tauri-drag-region needs core:window:allow-start-dragging".into());
    }
    assert!(missing.is_empty(), "capabilities/default.json lacks: {missing:#?}");
}

#[test]
fn the_ui_uses_no_unlisted_tauri_api() {
    let mut unknown = Vec::new();
    for (file, n, line) in window_lines() {
        for (i, _) in line.match_indices("T.") {
            if i > 0 && line[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
                continue;
            }
            let rest = &line[i..];
            let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '.' || c == '_')).unwrap_or(rest.len());
            let api = rest[..end].trim_end_matches('.');
            if api.matches('.').count() >= 2 && !API_PERMISSIONS.iter().any(|(a, _)| *a == api) {
                unknown.push(format!("{file}:{n}: {api}"));
            }
        }
        if line.contains("plugin:") {
            unknown.push(format!("{file}:{n}: direct plugin command"));
        }
    }
    assert!(unknown.is_empty(), "add these to API_PERMISSIONS with their permission: {unknown:#?}");
}

#[test]
fn the_ui_uses_no_browser_dialogs() {
    let mut found = Vec::new();
    for (file, n, line) in window_lines() {
        for name in ["confirm", "alert", "prompt"] {
            if !free_calls(line, name).is_empty() || line.contains(&format!("window.{name}(")) {
                found.push(format!("{file}:{n}: {name}()"));
            }
        }
    }
    assert!(found.is_empty(), "use ask()/askText() instead: {found:#?}");
}

#[test]
fn every_question_is_awaited() {
    // ask() is async: without await the promise is truthy and the question never stops anything.
    let mut bare = Vec::new();
    for (file, n, line) in window_lines() {
        for i in free_calls(line, "ask") {
            let before = line[..i].trim_end();
            if !(before.ends_with("await") || before.ends_with("function")) {
                bare.push(format!("{file}:{n}"));
            }
        }
    }
    assert!(bare.is_empty(), "ask() without await: {bare:#?}");
}

/// The names of the commands the program answers to, as its handler lists them.
fn commands() -> BTreeSet<&'static str> {
    let source = include_str!("lib.rs");
    let list = source.split("tauri::generate_handler![").nth(1).and_then(|l| l.split(']').next()).expect("the handler's list");
    list.split(',').map(|c| c.trim().rsplit("::").next().unwrap_or_default()).filter(|c| !c.is_empty()).collect()
}

/// A command the window asks for and the program lacks fails only when it is pressed; one nobody asks for is a
/// tool that cannot be reached.
#[test]
fn every_command_is_asked_for_and_answered() {
    let commands = commands();
    let mut asked = BTreeSet::new();
    let mut unknown = Vec::new();
    for (file, n, line) in window_lines() {
        for caller in ["attempt('", "call('", "tool('", "settingsDo('", "modDo('", "again('", "act('", "localChange('", "change('", "installRelease('"] {
            for name in line.split(caller).skip(1).filter_map(|rest| rest.split('\'').next()) {
                if commands.contains(name) {
                    asked.insert(name);
                } else if matches!(caller, "attempt('" | "call('" | "tool('" | "settingsDo('" | "modDo('") {
                    unknown.push(format!("{file}:{n}: {name}"));
                }
            }
        }
    }
    assert!(unknown.is_empty(), "no such command: {unknown:#?}");
    // These are chosen by a value and called by it.
    let by_value = ["engine_download", "engine_install", "engine_update", "launcher_update", "large_pages_state", "pagefile_state", "pc_notices", "shortcut_make", "shortcut_remove"];
    let named: BTreeSet<&str> = by_value.into_iter().filter(|c| SCRIPTS.iter().any(|(_, src)| src.contains(&format!("'{c}'")))).collect();
    let left: Vec<&&str> = commands.iter().filter(|c| !asked.contains(**c) && !named.contains(**c)).collect();
    assert!(left.is_empty(), "nothing in the window asks for: {left:#?}");
}

/// Every option of the engine's tables is on a page and in the search, with its Spanish name and words: the
/// window's own scripts draw each page with the present tables (`ui-preview/pages.test.mjs`).
#[test]
fn every_option_is_on_a_page_of_the_window() {
    let pc = crate::gpu::Pc::default();
    let doc = scuba_settings_core::toml::UnifiedDoc::new();
    let rows = crate::settings::rows(&doc, &pc);
    let dir = crate::home::scratch::Scratch::new("ui-options");
    let file = dir.0.root.join("options.json");
    std::fs::write(&file, serde_json::to_vec(&rows).unwrap()).unwrap();
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui-preview/pages.test.mjs");
    match std::process::Command::new("node").arg(&script).arg(&file).output() {
        Ok(run) => assert!(run.status.success(), "{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr)),
        Err(e) => {
            // Without Node: at least every group of the tables has a page, and every option a Spanish name.
            eprintln!("node: {e}; only the names are checked");
            let (pages, words) = (SCRIPTS[1].1, include_str!("../../ui/options.js"));
            for r in &rows {
                assert!(pages.contains(&format!("{}: '", r.group)) && words.contains(&format!("'{}': [", r.id)), "{}", r.id);
            }
        }
    }
}

/// Writes the options as a new player has them where the preview of the window reads them (run with --ignored).
#[test]
#[ignore]
fn the_options_for_the_preview() {
    let rows = crate::settings::rows(&scuba_settings_core::toml::UnifiedDoc::new(), &crate::gpu::Pc::default());
    let to = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui-preview/options.json");
    std::fs::write(to, serde_json::to_vec(&rows).unwrap()).unwrap();
}

#[test]
fn the_guards_catch_the_040_mistakes() {
    assert_eq!(free_calls("if (!confirm(t('x'))) return;", "confirm").len(), 1);
    assert!(free_calls("T.dialog.confirm(m)", "confirm").is_empty());
    assert_eq!(free_calls("  if (!ask(t('x'))) return;", "ask").len(), 1);
    assert!(free_calls("await askText(x)", "ask").is_empty());
    assert!(code_lines("// confirm(x)\nalert(1)").all(|(n, _)| n == 2));
}
