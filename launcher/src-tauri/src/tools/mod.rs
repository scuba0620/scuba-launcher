// SPDX-License-Identifier: GPL-3.0-or-later
//! The tools of the launcher that came with the engine and that this one did not have: Windows' large
//! pages and page file, notices about the PC, achievements, the cache by parts, copies of the settings and
//! the MFG Unlocker's file. Here are only the window's commands; each module says what
//! it does and what it changes.
//!
//! Every `*_state` and `*_list` only reads. What changes something is a command of its own, for a press
//! of the player's, and waits for the game to be closed. The two that change Windows ask for
//! administrator rights then, and what they would change is in their state, to be shown before.
//!
//! Errors are the window's codes (`e_<code>`), with a detail after `:` where there is one.

pub mod achievements;
pub mod elevate;
pub mod large_pages;
pub mod mfg;
pub mod notices;
pub mod pagefile;
pub mod shader_cache;
pub mod snapshots;

use crate::dialect::{self, Dialect};
use crate::home::{local_app_data, Config, Home};
use crate::{carry, component, engine, off, pc, settings, Answer};
use std::path::Path;

/// Runs a change with the game closed and nothing else of ours starting meanwhile, here or in another
/// window of the launcher.
async fn change<T: Send + 'static>(work: impl FnOnce(&Home) -> Answer<T> + Send + 'static) -> Answer<T> {
    off(move || {
        let home = Home::find()?;
        let _guard = component::reserve(&home)?;
        work(&home)
    })
    .await
}

async fn look<T: Send + 'static>(work: impl FnOnce(&Home) -> Answer<T> + Send + 'static) -> Answer<T> {
    off(move || work(&Home::find()?)).await
}

/// Whether the engine chosen has its settings in `scuba.toml`.
fn later(home: &Home, cfg: &Config) -> bool {
    engine::chosen(home, cfg).is_some_and(|c| dialect::of(&c) == Dialect::Toml)
}

/// Whether the player's settings generate frames, by the file of the engine chosen.
fn generates(home: &Home, cfg: &Config) -> bool {
    if later(home, cfg) {
        return carry::document(home, cfg).is_ok_and(|doc| settings::find("graphics.fg_multiplier").is_some_and(|d| d.read(&doc) != "off"));
    }
    let word = cfg.options.get("frame_generation").cloned().or_else(|| crate::agree::in_game(home, cfg).values.get("frame_generation").cloned());
    word.is_some_and(|w| !matches!(w.as_str(), "" | "off" | "default"))
}

fn path_in(text: &str) -> Option<&Path> {
    Some(Path::new(text.trim())).filter(|p| !p.as_os_str().is_empty())
}

// ---- Windows ----

#[tauri::command]
pub async fn large_pages_state() -> Answer<large_pages::State> {
    look(|home| Ok(large_pages::state(home))).await
}

/// Windows asks for administrator rights; "cancelled" when the player says no.
#[tauri::command]
pub async fn large_pages_allow() -> Answer<large_pages::State> {
    look(large_pages::allow).await
}

#[tauri::command]
pub async fn pagefile_state() -> Answer<pagefile::State> {
    look(|_| Ok(pagefile::state())).await
}

/// `shown` is the `change` of [`pagefile_state`] the player agreed to: nothing else is written. Windows
/// asks for administrator rights; "cancelled" when the player says no.
#[tauri::command]
pub async fn pagefile_fix(shown: pagefile::PageFile) -> Answer<pagefile::State> {
    look(move |home| pagefile::fix(home, shown)).await
}

#[tauri::command]
pub async fn pc_notices() -> Answer<Vec<notices::Notice>> {
    look(|home| Ok(notices::look(&pc(false), generates(home, &Config::load(home))))).await
}

/// "developer", "power", "graphics" or "page_file": Windows' own page for it.
#[tauri::command]
pub fn open_windows_page(which: String) -> Answer<()> {
    notices::open(&which)
}

// ---- achievements ----

#[tauri::command]
pub async fn achievements_list() -> Answer<achievements::Listed> {
    look(|home| Ok(achievements::list(home))).await
}

/// `path`: a file or folder the player chose; empty: what is found on this PC.
#[tauri::command]
pub async fn achievements_import(path: String) -> Answer<achievements::Import> {
    change(move |home| achievements::import(home, path_in(&path), &local_app_data()?)).await
}

#[tauri::command]
pub async fn achievements_reset() -> Answer<achievements::Reset> {
    change(achievements::reset).await
}

// ---- the cache ----

#[tauri::command]
pub async fn shader_cache_state() -> Answer<shader_cache::State> {
    look(|home| Ok(shader_cache::state(home, &Config::load(home)))).await
}

/// "shaders", "game_data", "all" or "left": the bytes freed.
#[tauri::command]
pub async fn shader_cache_clear(what: String) -> Answer<u64> {
    change(move |home| shader_cache::clear(home, &Config::load(home), &what)).await
}

/// Takes both caches to `folder` (empty: the launcher's own) with what they hold: the bytes moved.
#[tauri::command]
pub async fn shader_cache_move(folder: String) -> Answer<u64> {
    change(move |home| shader_cache::relocate(home, path_in(&folder))).await
}

// ---- copies of the settings ----

#[tauri::command]
pub async fn snapshots_list() -> Answer<Vec<snapshots::Snapshot>> {
    look(|home| Ok(snapshots::list(home))).await
}

#[tauri::command]
pub async fn snapshot_make(note: String) -> Answer<snapshots::Snapshot> {
    look(move |home| snapshots::make(home, "own", &note)).await
}

#[tauri::command]
pub async fn snapshot_restore(id: String) -> Answer<()> {
    change(move |home| snapshots::restore(home, &id)).await
}

#[tauri::command]
pub async fn snapshot_remove(id: String) -> Answer<()> {
    look(move |home| snapshots::remove(home, &id)).await
}

/// Shows the settings file in its folder.
#[tauri::command]
pub fn settings_file_show() -> Answer<()> {
    let file = settings::path(&Home::find()?);
    if !file.is_file() {
        return Err("no_settings".into());
    }
    tauri_plugin_opener::reveal_item_in_dir(file).map_err(|e| e.to_string())
}

// ---- MFG Unlocker ----

#[tauri::command]
pub async fn mfg_state() -> Answer<mfg::State> {
    look(|home| Ok(mfg::state(home, &Config::load(home), arch()))).await
}

fn arch() -> crate::gpu::Arch {
    pc(false).card.map(|c| c.arch).unwrap_or_default()
}

/// `path`: the DLL or ZIP the player downloaded, or the `other` of [`mfg_state`].
#[tauri::command]
pub async fn mfg_install(path: String) -> Answer<mfg::Done> {
    change(move |home| {
        let mut cfg = Config::load(home);
        let later = later(home, &cfg);
        // The earlier choices first: without a settings file there would be nothing to set.
        if later {
            carry::settle(home, &cfg)?;
        }
        mfg::install(home, &mut cfg, path_in(&path).ok_or("mfg_missing")?, later)
    })
    .await
}

/// Gets the version of the unlocker that was checked from its maker's releases and uses it. Only for the cards that
/// need it: the engine does the same by itself on RTX 40.
#[tauri::command]
pub async fn mfg_download() -> Answer<mfg::Done> {
    if !matches!(arch(), crate::gpu::Arch::Turing | crate::gpu::Arch::Ampere) {
        return Err("mfg_not_needed".into());
    }
    let zip = mfg::download(&Home::find()?).await?;
    let done = mfg_install(zip.display().to_string()).await;
    let _ = std::fs::remove_file(zip);
    done
}

#[tauri::command]
pub async fn mfg_remove() -> Answer<mfg::Done> {
    change(|home| {
        let mut cfg = Config::load(home);
        let later = later(home, &cfg);
        mfg::remove(home, &mut cfg, arch(), later)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;

    /// Frame generation is asked of the settings the engine chosen reads, not of the other kind's.
    #[test]
    fn frame_generation_is_asked_of_the_engine_chosen() {
        let s = Scratch::new("tools-generates");
        for tag in ["v1.2.0", "v2.0.0"] {
            let root = s.0.versions().join(tag);
            std::fs::create_dir_all(&root).unwrap();
            std::fs::write(root.join(crate::home::ENGINE_EXE), "x").unwrap();
        }
        let with = |tag: &str, options: &[(&str, &str)]| Config { selected: tag.into(), options: options.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..Config::default() };
        let (old, new) = (with("v1.2.0", &[]), with("v2.0.0", &[]));
        carry::settle(&s.0, &new).unwrap();
        settings::change(&s.0, &[settings::Change { id: "graphics.fg_multiplier".into(), value: Some("2x".into()) }]).unwrap();
        assert!(generates(&s.0, &new) && !generates(&s.0, &old));
        assert!(generates(&s.0, &with("v1.2.0", &[("frame_generation", "2x")])));
        let ini = crate::engine::ini_path(&s.0);
        std::fs::create_dir_all(ini.parent().unwrap()).unwrap();
        std::fs::write(&ini, "frame_generation = 3x\n").unwrap();
        assert!(generates(&s.0, &old) && later(&s.0, &new) && !later(&s.0, &old));
    }
}
