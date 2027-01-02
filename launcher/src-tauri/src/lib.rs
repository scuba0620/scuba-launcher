// SPDX-License-Identifier: GPL-3.0-or-later
//! The Scuba launcher: the window's commands. Each is a thin layer over
//! the modules; the same start is used by the window, by `--play` and by the benchmarks.

mod addons;
mod agree;
mod bench;
mod cachesize;
mod carry;
mod checks;
mod component;
mod cli;
mod dialect;
mod discord;
mod engine;
mod frametimes;
mod fsr4xyz;
mod optiscaler;
mod goback;
mod gpu;
mod home;
mod hyper;
mod logscan;
mod modlist;
mod mods;
mod music;
mod nvfiles;
mod options;
mod redact;
mod report;
mod savefind;
mod saves;
mod screen;
mod scuba;
mod selfupdate;
mod startup;
mod sessions;
mod settings;
mod shortcut;
mod storage;
mod toml_start;
mod tools;
#[cfg(test)]
mod uiacl;
mod unlocker;
mod update;
mod vram;

use dialect::Dialect;
use engine::{Extra, Progress};
use gpu::Pc;
use home::{Config, Home};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter, Manager};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The version as it is shown: [`VERSION`] is the same one as tools order it.
pub const LABEL: &str = concat!("v", env!("CARGO_PKG_VERSION"));

type Answer<T> = Result<T, String>;

static PC: Mutex<Option<Pc>> = Mutex::new(None);
/// The last manifest that passed every check, in this run of the launcher.
static MANIFEST: Mutex<Option<update::Manifest>> = Mutex::new(None);
static UPDATE_ACTION: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn held<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// `engine::driver_profile_set`; once it is there it is not asked again in this run.
fn profile_set(exe: &Path) -> Option<bool> {
    static SET: Mutex<Option<PathBuf>> = Mutex::new(None);
    if held(&SET).as_deref() == Some(exe) {
        return Some(true);
    }
    let set = engine::driver_profile_set(exe);
    if set == Some(true) {
        *held(&SET) = Some(exe.to_path_buf());
    }
    set
}

/// The PC's facts; read once, and again when asked.
fn pc(again: bool) -> Pc {
    let mut kept = held(&PC);
    if again || kept.is_none() {
        *kept = Some(gpu::read());
    }
    kept.clone().unwrap_or_default()
}

/// Runs blocking work off the window's thread.
async fn off<T: Send + 'static>(f: impl FnOnce() -> Answer<T> + Send + 'static) -> Answer<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

// ---- state ----

#[derive(Serialize)]
struct ExperimentRow {
    key: &'static str,
    values: &'static [&'static str],
    aim: &'static str,
    since: &'static str,
}

#[derive(Serialize)]
struct ProfileRow {
    key: &'static str,
    set: std::collections::BTreeMap<&'static str, &'static str>,
}

#[derive(Serialize)]
struct Boot {
    version: &'static str,
    label: &'static str,
    home: String,
    windows_lang: String,
    config: Config,
    pc: Pc,
    tier: u32,
    effective_tier: u32,
    suggestion: vram::Suggestion,
    options: Vec<options::Listed>,
    pictures: &'static [&'static str],
    experiments: Vec<ExperimentRow>,
    /// The performance profiles (`engine::PROFILES`): a name and the switches it sets, for the performance page
    /// and the benchmark page's sides.
    profiles: Vec<ProfileRow>,
    engines: Vec<engine::Installed>,
    /// The engine this launcher can download, while it is not installed.
    engine_online: Option<update::Release>,
    chosen: String,
    /// The settings file of the engine chosen: "scuba.toml" (the settings pages are `settings_view`), or
    /// "settings.ini" (`options`, `experiments`, `vram` and the rest of here), or "" without an engine.
    settings_file: &'static str,
    prepared: bool,
    game_ok: bool,
    busy: bool,
    running: &'static str,
    nvidia_files: Option<nvfiles::State>,
    /// NVIDIA's DLSS 5 model is beside the engine chosen (its signature is the engine's to check).
    neural_model: bool,
    /// AMD's FidelityFX runtime (`fsr\`) is in the engine chosen: what generates the frames where
    /// NVIDIA's generation is not there.
    fsr_runtime: bool,
    xess_sr: bool,
    xess_fg: bool,
    fsr4xyz_available: bool,
    optiscaler: Option<optiscaler::Selection>,
    /// The player's own MFG Unlocker, when one is chosen (`unlocker.rs`).
    mfg_unlocker: Option<unlocker::Unlocker>,
    /// The screen's shape and what each Ultrawide choice does at the next start.
    screen: screen::Screen,
    /// What the game's own file holds for the rows left "as in the game".
    in_game: agree::InGame,
    /// The add-ons whose own package is in the game folder (no licence is checked).
    addons: Vec<addons::Found>,
    mods: mods::State,
    /// The last session ended in a crash or a lost device.
    last_bad: Option<sessions::Session>,
    /// When the engine last kept settings it played well with.
    stable: Option<u64>,
    updates_configured: bool,
    update_failed: Option<String>,
    cache: String,
    backups: String,
    /// What a desktop shortcut or Steam runs to start without the window (`shortcut.rs`).
    quick_command: String,
    hyper: hyper::View,
}

fn backups_dir(cfg: &Config) -> PathBuf {
    let own = Path::new(&cfg.backups_dir);
    if own.is_absolute() {
        own.to_path_buf()
    } else {
        storage::default_backups().unwrap_or_default()
    }
}

/// The output size the recommendation goes by: the one chosen, else the screen's (`None`).
fn suggested_size(home: &Home, cfg: &Config) -> Option<String> {
    if engine::chosen(home, cfg).is_some_and(|c| dialect::of(&c) == Dialect::Toml) {
        return engine::start_size(home, cfg).map(|(size, _)| size);
    }
    cfg.options.get(options::RESOLUTION).cloned()
}

fn boot_now(again: bool) -> Answer<Boot> {
    let home = Home::find()?;
    scuba::choose_built(&home);
    let config = agree::settled(&home);
    let pc = pc(again);
    let card = pc.card.clone().unwrap_or_default();
    let effective = vram::effective_tier(card.vram_mb, card.budget_mb);
    let chosen = engine::chosen(&home, &config);
    let start = engine::plan(&home, &config, &pc, &Extra::default()).ok();
    let last = sessions::load(&home).pop().filter(|s| matches!(s.outcome.as_str(), "crash" | "gpu"));
    let toml = chosen.as_ref().is_some_and(|c| dialect::of(c) == Dialect::Toml);
    Ok(Boot {
        version: VERSION,
        label: LABEL,
        home: home.root.display().to_string(),
        windows_lang: windows_lang().into(),
        tier: vram::tier(card.vram_mb),
        effective_tier: effective,
        suggestion: vram::suggestion(&pc, suggested_size(&home, &config).as_deref()),
        options: options::listed(&pc.features, unlocker::set(&config.mfg_unlocker)),
        settings_file: if toml { dialect::TOML } else if chosen.is_some() { dialect::INI } else { "" },
        pictures: options::PICTURES,
        experiments: engine::EXPERIMENTS.iter().map(|e| ExperimentRow { key: e.key, values: e.values, aim: e.aim, since: e.since }).collect(),
        profiles: engine::PROFILES.iter().map(|&(key, set)| ProfileRow { key, set: set.iter().copied().collect() }).collect(),
        engine_online: update::own_engine().filter(|r| component::offer_pinned(r, &engine::installed(&home))),
        engines: engine::installed(&home),
        prepared: start.as_ref().is_some_and(engine::prepared),
        game_ok: config.game_ok(),
        busy: engine::busy(),
        running: engine::running_game(),
        nvidia_files: chosen.as_ref().map(|c| nvfiles::state(&home.versions().join(&c.tag))),
        neural_model: chosen.as_ref().is_some_and(|c| nvfiles::neural_model(&home.versions().join(&c.tag))),
        xess_sr: chosen.as_ref().is_some_and(|c| home.versions().join(&c.tag).join("xess/libxess.dll").is_file()),
        xess_fg: chosen.as_ref().is_some_and(|c| {
            let path = home.versions().join(&c.tag).join("xess");
            path.join("libxess_fg.dll").is_file() && path.join("libxell.dll").is_file()
        }),
        fsr_runtime: chosen.as_ref().is_some_and(|c| engine::fsr_runtime(&home.versions().join(&c.tag))),
        optiscaler: chosen.as_ref().and_then(|c| optiscaler::selection(&home.versions().join(&c.tag), &c.tag)),
        fsr4xyz_available: start.as_ref().is_some_and(|s| s.fsr4xyz)
            || chosen.as_ref().is_some_and(|c| fsr4xyz::available(&home.versions().join(&c.tag))),
        mfg_unlocker: unlocker::look(&config.mfg_unlocker),
        screen: screen::screen(pc.width, pc.height, engine::start_size(&home, &config)),
        in_game: agree::in_game(&home, &config),
        addons: addons::look(Path::new(&config.game_dir)),
        mods: mods::state(&home),
        chosen: chosen.map(|c| c.tag).unwrap_or_default(),
        last_bad: last,
        stable: if toml { settings::stable_since(&home) } else { agree::stable_since(&home) },
        // The project this is made from has releases of its own engine and launcher: with other names, they are not for this one.
        updates_configured: update::configured(),
        update_failed: selfupdate::failed_version(&home.launcher()),
        cache: home.chosen_cache(&config).display().to_string(),
        backups: backups_dir(&config).display().to_string(),
        quick_command: std::env::current_exe().map(|e| shortcut::command(&e)).unwrap_or_default(),
        hyper: hyper::view(&home),
        config,
        pc,
    })
}

const UI_LANGUAGES: [&str; 13] = [
    "en", "es", "fr", "pt", "ru", "de", "ro", "ar", "it", "tr", "pl", "zh", "ja",
];

fn ui_language(locale: &str) -> Option<&'static str> {
    let short = locale.split(['-', '_']).next()?;
    UI_LANGUAGES.iter().copied().find(|code| code.eq_ignore_ascii_case(short))
}

#[test]
fn launcher_locales() {
    for code in UI_LANGUAGES {
        assert_eq!(ui_language(code), Some(code));
    }
    assert_eq!(ui_language("zh-Hans-CN"), Some("zh"));
    assert_eq!(ui_language("PT_br"), Some("pt"));
    assert_eq!(ui_language("ar-SA"), Some("ar"));
    assert_eq!(ui_language(""), None);
    assert_eq!(ui_language("unknown"), None);
}

fn windows_lang() -> &'static str {
    use windows::Win32::System::Registry::HKEY_CURRENT_USER;
    gpu::reg_string(HKEY_CURRENT_USER, r"Control Panel\International", "LocaleName")
        .as_deref()
        .and_then(ui_language)
        .unwrap_or("en")
}

#[tauri::command]
async fn boot(again: bool) -> Answer<Boot> {
    off(move || boot_now(again)).await
}

/// Keeps the settings the window changed; unknown options and switches are left out.
#[tauri::command]
async fn save_config(app: AppHandle, mut config: Config) -> Answer<Config> {
    let handle = app.clone();
    let kept = off(move || {
        let home = Home::find()?;
        let old = Config::load(&home);
        config.options.retain(|k, v| options::known(k, v));
        config.experiments.retain(|k, v| engine::experiment_ok(k, v));
        if !config.lang.is_empty() && !UI_LANGUAGES.contains(&config.lang.as_str()) {
            config.lang = old.lang.clone();
        }
        if !home::THEMES.contains(&config.theme.as_str()) {
            config.theme.clear();
        }
        if config.channel != "experimental" {
            config.channel = "stable".into();
        }
        // The MFG Unlocker has its own two commands (`tools::mfg`).
        config.mfg_unlocker = old.mfg_unlocker.clone();
        // So has Hyperdrive (`hyper_on`, `hyper_off`).
        config.hyperdrive = old.hyperdrive;
        config.discord.clean();
        config.save(&home)?;
        // For a game that is open too; the next start writes it again.
        let _ = discord::settle(&home, &config.discord);
        if config.odin != old.odin {
            dress_shortcuts(&handle, &home, config.odin);
        }
        Ok(config)
    })
    .await?;
    startup::show_icon(&app, kept.odin);
    Ok(kept)
}

/// A picture of the Discord card for the window; empty: the game's icon at Discord.
#[tauri::command]
async fn discord_picture(url: String) -> Answer<String> {
    discord::picture(&url).await
}

/// Puts a picture of the player's (base64) on a public host; its address.
#[tauri::command]
async fn discord_upload(picture: String) -> Answer<String> {
    discord::upload(&picture).await
}

#[tauri::command]
async fn set_game(path: String) -> Answer<String> {
    off(move || {
        let home = Home::find()?;
        let dir = home::game_folder_in(Path::new(&path)).ok_or("no_game")?;
        let mut cfg = Config::load(&home);
        cfg.game_dir = dir.display().to_string();
        cfg.save(&home)?;
        Ok(cfg.game_dir)
    })
    .await
}

#[tauri::command]
async fn get_checks() -> Answer<Vec<checks::Check>> {
    off(|| {
        let home = Home::find()?;
        let cfg = Config::load(&home);
        let pc = pc(true);
        let chosen = engine::chosen(&home, &cfg);
        let start = engine::plan(&home, &cfg, &pc, &Extra::default()).ok();
        let exe = chosen.as_ref().map(|c| home.versions().join(&c.tag).join(home::ENGINE_EXE));
        Ok(checks::checks(&checks::Facts {
            driver_profile: exe.filter(|_| pc.features.verdict == "ok").and_then(|e| profile_set(&e)),
            pc: &pc,
            running: engine::running_game(),
            game_dir: &cfg.game_dir,
            engine: chosen.as_ref(),
            prepared: start.as_ref().filter(|s| s.dialect != Dialect::Toml).map(engine::prepared),
            free_disk_gb: gpu::free_gb(&home.chosen_cache(&cfg)),
            nvidia_missing: chosen.as_ref().map_or(0, |c| nvfiles::state(&home.versions().join(&c.tag)).missing.len()),
        }))
    })
    .await
}

// ---- play ----

/// Puts a start together with NVIDIA's files in their place first: a version that has none of the files yet
/// gets those another one has, whatever way it was installed. An engine with
/// `scuba.toml` finds that file there, with the earlier choices the first time (`carry.rs`).
pub(crate) fn planned(home: &Home, cfg: &Config, pc: &gpu::Pc, extra: &Extra) -> Answer<engine::Start> {
    if let Some(version) = engine::chosen(home, cfg) {
        let root = home.versions().join(&version.tag);
        nvfiles::share(home, &root);
        if dialect::of(&version) == Dialect::Toml {
            // Without its model DLSS 5 stays off, as the settings page says: no reason not to play.
            let _ = nvfiles::place_model(&root);
            carry::settle(home, cfg)?;
            // Without its card the engine shows the game's own.
            let _ = discord::settle(home, &cfg.discord);
        }
    }
    // Our running game holds these files, and no start goes on beside it.
    if engine::running_game() != "scuba" {
        if let Ok(_busy) = engine::Busy::take() {
            if let Some(version) = engine::chosen(home, cfg) {
                mods::settle(&home.versions().join(&version.tag));
                modlist::before(home, &version.tag, extra.safe || extra.clean);
            }
            // A color fix that cannot be put in is no reason not to play.
            let _ = scuba::settle_fix(home, cfg.dlss5_fix);
        }
    }
    engine::plan(home, cfg, pc, extra)
}

/// One whole run: start, wait, read and note. Used by the window, the command line and the
/// benchmarks alike.
fn card_ok(pc: &Pc) -> Answer<()> {
    match pc.features.verdict {
        "ok" => Ok(()),
        "no_nvidia" => Err("no_nvidia".into()),
        _ => Err("gpu_old".into()),
    }
}

pub(crate) fn run_once(home: &Home, cfg: &Config, extra: &Extra, say: &dyn Fn(Progress)) -> Answer<sessions::Session> {
    let pc = pc(true);
    card_ok(&pc)?;
    let start = planned(home, cfg, &pc, extra)?;
    let began = std::time::SystemTime::now();
    let ended = engine::play(home, cfg, &pc, &start, say)?;
    let session = sessions::record(home, &start, &ended, &pc, &extra.label)?;
    modlist::after(home, &start.tag, &ended.log, &session.outcome, began, extra.safe || extra.clean);
    Ok(session)
}

/// One start of the player's: with Hyperdrive when that is on (it leaves no session of ours), else with Scuba's engine.
/// The saved games of both are made the same first; `keep` is whose go on where both have new ones.
pub(crate) fn run_game(home: &Home, cfg: &Config, extra: &Extra, keep: Option<hyper::Side>, say: &dyn Fn(Progress)) -> Answer<Option<sessions::Session>> {
    if cfg.hyperdrive {
        return hyper::play(home, cfg, extra, keep, say).map(|()| None);
    }
    {
        let _busy = engine::Busy::take()?;
        if engine::running_game() == "scuba" {
            return Err("running".into());
        }
        hyper::settle(home, keep, false)?;
    }
    run_once(home, cfg, extra, say).map(Some)
}

/// Plays the next run of a benchmark plan and notes it.
pub(crate) fn run_bench(home: &Home, cfg: &Config, id: u64, say: &dyn Fn(Progress)) -> Answer<sessions::Session> {
    let mut plan = bench::load(home, id)?;
    let run = bench::next(&plan).ok_or("bench_done")?;
    // A plan made before its sides were fixed to a build is fixed now, before its run.
    if bench::pin(home, cfg, &mut plan)? {
        bench::save(home, &plan)?;
    }
    let extra = bench::extra(home, &plan, run);
    let mut cfg = cfg.clone();
    // The numbers come from the frame times file.
    cfg.measure = true;
    // Exactly the build the side was fixed to: `engine::plan` refuses another.
    cfg.selected = plan.variants[plan.runs[run].side].tag.clone();
    let session = run_once(home, &cfg, &extra, say);
    if let Some(own) = extra.cache.as_ref().and_then(|c| c.parent()).filter(|p| p.parent() == Some(home.bench().as_path())) {
        let _ = std::fs::remove_dir_all(own);
    }
    let session = session?;
    bench::finish(home, &mut plan, run, &session);
    bench::save(home, &plan)?;
    Ok(session)
}

fn start_thread(app: AppHandle, work: impl FnOnce(&dyn Fn(Progress)) -> Answer<Option<sessions::Session>> + Send + 'static) {
    std::thread::spawn(move || {
        let say = |p: Progress| {
            if p.state == "running" {
                if let (Ok(home), Some(w)) = (Home::find(), app.get_webview_window("main")) {
                    if Config::load(&home).close_to_game {
                        let _ = w.minimize();
                    }
                }
            }
            let _ = app.emit("engine", p);
        };
        let end = match work(&say) {
            Ok(Some(s)) => {
                let _ = app.emit("session", &s);
                Progress { state: "ended", message: s.outcome, ..Progress::default() }
            }
            Ok(None) => Progress { state: "ended", ..Progress::default() },
            Err(e) if e == "cancelled" => Progress { state: "cancelled", ..Progress::default() },
            Err(e) => Progress { state: "failed", message: e, ..Progress::default() },
        };
        say(end);
    });
}

/// Whether a start would first run the shader preparation (`--play` without a console asks).
pub(crate) fn needs_preparation(home: &Home, cfg: &Config, extra: &Extra) -> Answer<bool> {
    let pc = pc(true);
    card_ok(&pc)?;
    Ok(!engine::prepared(&engine::plan(home, cfg, &pc, extra)?))
}

/// Why a `--play` without a console opened the window: "prepare_first", or what stopped the start.
static QUICK: Mutex<Option<String>> = Mutex::new(None);

/// `None`: the window opens and says why (`cli.rs`).
pub(crate) fn quick_window<T>(why: String) -> Option<T> {
    *held(&QUICK) = Some(why);
    None
}

/// Once: why a start from a desktop shortcut or Steam opened the window.
#[tauri::command]
fn quick_reason() -> Option<String> {
    held(&QUICK).take()
}

fn desktop(app: &AppHandle) -> Answer<PathBuf> {
    app.path().desktop_dir().map_err(|_| "no_desktop".into())
}

/// The desktop's shortcuts to this launcher as Odin mode has them. One that Windows does not let change stays as it
/// is: the next start of the launcher tries again.
fn dress_shortcuts(app: &AppHandle, home: &Home, odin: bool) {
    let _ = desktop(app).and_then(|desktop| shortcut::dress(&desktop, &launcher_exe()?, &home.root.join("odin.ico"), odin));
}

fn launcher_exe() -> Answer<PathBuf> {
    std::env::current_exe().map_err(|_| "no_launcher".into())
}

#[derive(Serialize)]
struct ShortcutDone {
    /// "created", "there", "removed" or "absent".
    state: &'static str,
    name: String,
}

/// The name of the desktop shortcut that starts this launcher with `--play`, if there is one.
#[tauri::command]
async fn shortcut_look(app: AppHandle) -> Answer<Option<String>> {
    off(move || Ok(shortcut::look(&desktop(&app)?, &launcher_exe()?))).await
}

#[tauri::command]
async fn shortcut_make(app: AppHandle) -> Answer<ShortcutDone> {
    off(move || {
        let (made, name) = shortcut::make(&desktop(&app)?, &launcher_exe()?)?;
        if let Ok(home) = Home::find() {
            dress_shortcuts(&app, &home, Config::load(&home).odin);
        }
        Ok(ShortcutDone { state: if made { "created" } else { "there" }, name })
    })
    .await
}

#[tauri::command]
async fn shortcut_remove(app: AppHandle) -> Answer<ShortcutDone> {
    off(move || shortcut::remove(&desktop(&app)?, &launcher_exe()?).map(|gone| ShortcutDone { state: if gone.is_some() { "removed" } else { "absent" }, name: gone.unwrap_or_default() })).await
}

/// `safe`: once with gentle settings; `clean`: once without mods.
#[tauri::command]
fn play(app: AppHandle, safe: bool, clean: bool, keep: Option<hyper::Side>) -> Answer<()> {
    let home = Home::find()?;
    if engine::busy() {
        return Err("busy".into());
    }
    start_thread(app, move |say| run_game(&home, &agree::settled(&home), &Extra { safe, clean, ..Extra::default() }, keep, say));
    Ok(())
}

/// The last settings the engine played well with, in place of the present ones.
#[tauri::command]
async fn stable_restore() -> Answer<()> {
    off(|| {
        let home = Home::find()?;
        if engine::busy() || !engine::running_game().is_empty() {
            return Err("running".into());
        }
        let mut cfg = Config::load(&home);
        if engine::chosen(&home, &cfg).is_some_and(|c| dialect::of(&c) == Dialect::Toml) {
            return settings::back_to_stable(&home);
        }
        agree::back_to_stable(&home, &mut cfg)
    })
    .await
}

#[tauri::command]
fn prepare(app: AppHandle) -> Answer<()> {
    let home = Home::find()?;
    if engine::busy() {
        return Err("busy".into());
    }
    start_thread(app, move |say| {
        let start = planned(&home, &agree::settled(&home), &pc(true), &Extra::default())?;
        engine::prepare(&home, &start, say).map(|()| None)
    });
    Ok(())
}

#[tauri::command]
fn cancel_prepare() {
    engine::cancel();
}

// ---- the settings of an engine with `scuba.toml` ----

/// The home and the player's own settings, when the engine chosen has its settings in `scuba.toml`: with
/// another one the file is not made yet, and what is chosen for that engine meanwhile still comes along.
fn toml_home() -> Answer<(Home, Config, PathBuf)> {
    let home = Home::find()?;
    let cfg = Config::load(&home);
    let version = engine::chosen(&home, &cfg).ok_or("no_engine")?;
    if dialect::of(&version) != Dialect::Toml {
        return Err("settings_other_engine".into());
    }
    let root = home.versions().join(version.tag);
    Ok((home, cfg, root))
}

pub(crate) fn settings_now() -> Answer<settings::View> {
    let (home, cfg, root) = toml_home()?;
    carry::settle(&home, &cfg)?;
    let doc = carry::document(&home, &cfg)?;
    let pc = pc(false);
    let effective = settings::effective(&root, &doc, &pc, unlocker::set(&cfg.mfg_unlocker));
    Ok(settings::view(&home, &doc, &effective, &pc))
}

/// Does one thing to the settings file and answers what the pages show after it.
pub(crate) fn settings_do(f: impl FnOnce(&Home) -> Answer<()>) -> Answer<settings::View> {
    let (home, cfg, _) = toml_home()?;
    carry::settle(&home, &cfg)?;
    f(&home)?;
    settings_now()
}

/// Every option with its words, default, value and when it applies, and the state of the file.
#[tauri::command]
async fn settings_view() -> Answer<settings::View> {
    off(settings_now).await
}

/// New words for options (without one: back to the default).
#[tauri::command]
async fn settings_change(changes: Vec<settings::Change>) -> Answer<settings::View> {
    off(move || settings_do(|home| settings::change(home, &changes))).await
}

/// Options back to their default: `ids`, or with `every` all of them.
#[tauri::command]
async fn settings_reset(ids: Vec<String>, every: bool) -> Answer<settings::View> {
    off(move || settings_do(|home| settings::reset(home, &ids, every))).await
}

/// Takes back the last change made here; what F10 changed since stays.
#[tauri::command]
async fn settings_undo() -> Answer<settings::View> {
    off(|| settings_do(settings::undo)).await
}

/// The window has shown what F10 changed.
#[tauri::command]
async fn settings_seen() -> Answer<settings::View> {
    off(|| settings_do(settings::seen)).await
}

/// A variable that wins over the options (`[overrides]`): set, emptied ("") or taken out (none).
#[tauri::command]
async fn settings_variable(name: String, value: Option<String>) -> Answer<settings::View> {
    off(move || settings_do(|home| settings::set_variable(home, &name, value.as_deref()))).await
}

#[tauri::command]
async fn preset_apply(name: String) -> Answer<settings::View> {
    off(move || settings_do(|home| settings::apply(home, &name))).await
}

/// Writes the present options as the preset file `path`.
#[tauri::command]
async fn preset_export(name: String, path: String) -> Answer<()> {
    off(move || settings::export(&toml_home()?.0, &name, Path::new(&path))).await
}

/// Takes a preset file into the player's list; it is not applied.
#[tauri::command]
async fn preset_import(path: String) -> Answer<settings::ImportedPreset> {
    off(move || settings::import(&toml_home()?.0, Path::new(&path))).await
}

/// Keeps the present options in the player's list under a name.
#[tauri::command]
async fn preset_save(name: String) -> Answer<settings::ImportedPreset> {
    off(move || {
        let (home, cfg, _) = toml_home()?;
        carry::settle(&home, &cfg)?;
        settings::save_preset(&home, &name)
    })
    .await
}

#[tauri::command]
async fn preset_forget(name: String) -> Answer<settings::View> {
    off(move || settings_do(|home| settings::forget_preset(home, &name))).await
}

// ---- benchmarks ----

#[derive(Serialize)]
struct BenchView {
    plan: bench::Plan,
    next: Option<usize>,
    results: Vec<bench::Verdict>,
}

fn bench_view(plan: bench::Plan) -> BenchView {
    BenchView { next: bench::next(&plan), results: bench::results(&plan), plan }
}

#[tauri::command]
async fn bench_list() -> Answer<Vec<BenchView>> {
    off(|| Ok(bench::list(&Home::find()?).into_iter().map(bench_view).collect())).await
}

#[tauri::command]
async fn bench_new(plan: bench::Plan, rounds: usize) -> Answer<BenchView> {
    off(move || {
        let home = Home::find()?;
        let mut p = bench::make(plan, rounds)?;
        bench::pin(&home, &Config::load(&home), &mut p)?;
        bench::save(&home, &p)?;
        Ok(bench_view(p))
    })
    .await
}

#[tauri::command]
async fn bench_again(id: u64, run: usize) -> Answer<()> {
    off(move || {
        let home = Home::find()?;
        let mut p = bench::load(&home, id)?;
        bench::again(&mut p, run);
        bench::save(&home, &p)
    })
    .await
}

#[tauri::command]
async fn bench_remove(id: u64) -> Answer<()> {
    off(move || bench::remove(&Home::find()?, id)).await
}

#[tauri::command]
fn bench_run(app: AppHandle, id: u64) -> Answer<()> {
    let home = Home::find()?;
    if engine::busy() {
        return Err("busy".into());
    }
    start_thread(app, move |say| run_bench(&home, &agree::settled(&home), id, say).map(Some));
    Ok(())
}

// ---- sessions, diagnostics, reports ----

#[derive(Serialize)]
struct SessionView {
    #[serde(flatten)]
    session: sessions::Session,
    advice: Vec<&'static str>,
    vram_state: &'static str,
}

fn session_view(s: sessions::Session) -> SessionView {
    let m = &s.summary;
    let guard = s.settings.get("vram_profile").is_none_or(|p| p != "engine");
    let advice = vram::advice(m.vram_peak_mb, m.vram_budget_mb, m.shared_peak_mb, m.device_lost, m.streamline_errors, guard);
    let vram_state = vram::state(m.vram_peak_mb, m.vram_budget_mb);
    SessionView { advice, vram_state, session: s }
}

/// Newest first.
#[tauri::command]
async fn session_list() -> Answer<Vec<SessionView>> {
    off(|| Ok(sessions::load(&Home::find()?).into_iter().rev().map(session_view).collect())).await
}

#[tauri::command]
async fn session_curve(id: u64) -> Answer<Vec<f64>> {
    off(move || {
        let home = Home::find()?;
        let s = sessions::load(&home).into_iter().find(|s| s.id == id).ok_or("no_session")?;
        if s.log.contains(['\\', '/']) {
            return Err("no_session".into());
        }
        let text = std::fs::read_to_string(home.logs().join(format!("{}.frames.txt", s.log))).map_err(|_| "no_frames")?;
        let (_, blocks) = frametimes::parse(&text);
        Ok(frametimes::curve(&frametimes::stretch(&blocks, 0.0, 0.0), 600))
    })
    .await
}

#[tauri::command]
async fn session_compare(a: u64, b: u64) -> Answer<sessions::Comparison> {
    off(move || {
        let all = sessions::load(&Home::find()?);
        let of = |id| all.iter().find(|s| s.id == id).ok_or("no_session");
        Ok(sessions::compare(of(a)?, of(b)?))
    })
    .await
}

#[tauri::command]
async fn session_forget(ids: Vec<u64>) -> Answer<()> {
    off(move || sessions::forget(&Home::find()?, &ids)).await
}

#[tauri::command]
async fn report_text(id: Option<u64>) -> Answer<String> {
    off(move || {
        let home = Home::find()?;
        let cfg = Config::load(&home);
        let all = sessions::load(&home);
        let s = id.map_or(all.last(), |id| all.iter().find(|s| s.id == id));
        Ok(report::text(VERSION, &pc(false), s, &report::secrets(&home, &cfg.game_dir)))
    })
    .await
}

#[derive(Serialize)]
struct ReportMade {
    path: String,
    dump: &'static str,
}

pub(crate) fn make_report(home: &Home, dump: bool) -> Answer<(PathBuf, report::DumpState)> {
    let cfg = Config::load(home);
    let pc = pc(false);
    let secrets = report::secrets(home, &cfg.game_dir);
    let title = storage::title_dir(&home.root);
    let mut shown = cfg.clone();
    (shown.game_dir, shown.backups_dir) = Default::default();
    let parts = report::Parts {
        summary: report::text(VERSION, &pc, sessions::load(home).last(), &secrets),
        pc: serde_json::to_string_pretty(&pc).map_err(|e| e.to_string())?,
        config: serde_json::to_string_pretty(&shown).map_err(|e| e.to_string())?,
        logs_dir: home.logs(),
        files: [("scuba.toml", settings::path(home)), ("settings-brought.json", home.launcher().join("settings-brought.json")), ("engine/first-build.json", home.logs().join("first-build.json")), ("engine/stalls.log", home.data().join("stalls.log")), ("settings.ini", title.join("settings.ini")), ("settings.stable.ini", title.join("settings.stable.ini")), ("engine/crashes.log", title.join("crashes.log")), ("mods/ViceHook.log", home.mods().join("ViceHook.log")), ("mods/vise.log", home.versions().join(&cfg.selected).join("vise.log")), ("mods/modlist.json", modlist::store_file(home)), ("sessions.json", home.launcher().join("sessions.json"))]
            .map(|(name, path)| (name.to_string(), path))
            .into_iter()
            .chain(agree::benchmarks(home, 4))
            .collect(),
        dump: dump.then(|| title.join("crash.dmp")),
    };
    report::write_with_dump(&home.reports(), &parts, &secrets, home::now())
}

#[tauri::command]
async fn report_make(dump: bool) -> Answer<ReportMade> {
    off(move || make_report(&Home::find()?, dump).map(|(p, d)| ReportMade { path: p.display().to_string(), dump: d.code() })).await
}

#[derive(Serialize)]
struct LogTail {
    name: String,
    lines: Vec<String>,
}

/// The errors and warnings at the end of the newest run's log, without folders or names.
#[tauri::command]
async fn log_problems() -> Answer<Option<LogTail>> {
    off(|| {
        let home = Home::find()?;
        let newest = std::fs::read_dir(home.logs())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.file_name().into_string().ok()?)))
            .filter(|(_, n)| n.ends_with("-runtime.log"))
            .max();
        let Some((_, name)) = newest else { return Ok(None) };
        let secrets = report::secrets(&home, &Config::load(&home).game_dir);
        let text = report::end_of(&home.logs().join(&name)).unwrap_or_default();
        let found: Vec<&str> = text.lines().filter(|l| l.contains("ERROR") || l.contains("WARN") || l.contains("panick")).collect();
        let lines = found[found.len().saturating_sub(60)..].iter().map(|l| redact::sanitize(l, &secrets)).collect();
        Ok(Some(LogTail { name, lines }))
    })
    .await
}

// ---- versions and updates ----

#[derive(Serialize)]
struct UpdateView {
    manifest: update::Manifest,
    launcher_newer: bool,
    engine_newer: bool,
    engine_tag: Option<String>,
    /// By tag, the engines of which it is known whether they go on with the player's shaders.
    shaders: std::collections::BTreeMap<String, bool>,
}

/// Newer than this one, and not one the player went back from.
fn launcher_offered(version: &str, cfg: &Config) -> bool {
    engine::version_key(version) > engine::version_key(VERSION) && !goback::skipped(version, &cfg.skipped_launcher)
}

#[tauri::command]
async fn update_check() -> Answer<UpdateView> {
    let _operation = UPDATE_ACTION.try_lock().map_err(|_| "busy")?;
    *held(&MANIFEST) = None;
    let home = Home::find()?;
    let cfg = Config::load(&home);
    let manifest = update::fetch(&home, &cfg.channel).await?;
    let launcher_newer = manifest.launcher.as_ref().is_some_and(|r| launcher_offered(&r.version, &cfg));
    let chosen = engine::chosen(&home, &cfg);
    let engine_tag = update::offered(&manifest, chosen.as_ref(), update::own_engine().as_ref()).filter(|r| chosen.is_none() || !goback::skipped(&r.version, &cfg.skipped_engine)).map(|r| r.tag.clone());
    let cache = cachesize::toml_cache_in(&home.root);
    let shaders = manifest.engines.iter().filter(|_| chosen.is_some()).filter_map(|r| Some((r.tag.clone(), update::keeps_shaders(r, &cache)?))).collect();
    *held(&MANIFEST) = Some(manifest.clone());
    Ok(UpdateView { manifest, launcher_newer, engine_newer: engine_tag.is_some(), engine_tag, shaders })
}

#[tauri::command]
async fn runtime_bytes(tag: String) -> Answer<u64> {
    off(move || {
        let home = Home::find()?;
        let release = component::checked_manifest(&home).ok()
            .and_then(|m| m.engines.into_iter().find(|r| r.tag == tag))
            .or_else(|| update::own_engine().filter(|r| r.tag == tag))
            .ok_or("no_release")?;
        Ok(update::runtime_bytes(&home, &release))
    }).await
}

#[derive(Serialize, Clone)]
struct Down {
    what: String,
    done: u64,
    total: u64,
}

/// The progress callback of a download: at most about ten messages a second.
fn teller(app: AppHandle, what: String) -> impl Fn(u64, u64) + Sync {
    let last = Mutex::new(std::time::Instant::now());
    move |done, total| {
        let mut last = held(&last);
        if done >= total || last.elapsed().as_millis() > 100 {
            *last = std::time::Instant::now();
            let _ = app.emit("download", Down { what: what.clone(), done, total });
        }
    }
}

#[tauri::command]
async fn engine_install(app: AppHandle, tag: String) -> Answer<engine::Installed> {
    install_component(Home::find()?, Some(tag.clone()), false, &teller(app, tag)).await
}

#[tauri::command]
async fn engine_update(app: AppHandle, tag: String) -> Answer<()> {
    install_component(Home::find()?, Some(tag.clone()), true, &teller(app.clone(), tag)).await?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn engine_download(app: AppHandle) -> Answer<engine::Installed> {
    let tag = update::own_engine().map(|r| r.tag).unwrap_or_default();
    get_own_engine(&Home::find()?, &teller(app, format!("Scuba {tag}"))).await
}

async fn get_own_engine(home: &Home, say: &(dyn Fn(u64, u64) + Sync)) -> Answer<engine::Installed> {
    install_component(home.clone(), None, false, say).await
}

async fn install_component(home: Home, tag: Option<String>, restart: bool,
    say: &(dyn Fn(u64, u64) + Sync)) -> Answer<engine::Installed> {
    let _operation = UPDATE_ACTION.try_lock().map_err(|_| "busy")?;
    let _guard = component::reserve(&home)?;
    let cfg = Config::load(&home);
    let current = engine::chosen(&home, &cfg);
    let previous = current.as_ref().map(|i| i.tag.clone()).unwrap_or_else(|| cfg.selected.clone());
    let (release, manifest) = if let Some(tag) = tag {
        let m = component::checked_manifest(&home)?;
        let r = if restart {
            update::recommended(&m, current.as_ref()).filter(|r| r.tag == tag)
        } else {
            m.engines.iter().find(|r| r.tag == tag)
        }.cloned().ok_or("no_release")?;
        (r, Some(m))
    } else {
        let r = update::own_engine()
            .filter(|r| component::offer_pinned(r, &engine::installed(&home)))
            .ok_or("no_release")?;
        (r, None)
    };
    if !release.min_launcher.is_empty() && engine::version_key(&release.min_launcher) > engine::version_key(VERSION) {
        return Err("launcher_old".into());
    }
    let h = home.clone();
    let r = release.clone();
    let installed = off(move || component::matching_install(&h, &r)).await?;
    let file = if installed.is_none() {
        Some(update::engine_package(&home, &release, say).await?)
    } else {
        None
    };
    off(move || {
        let _hold_until_restarted = _guard;
        component::idle()?;
        let current = Config::load(&home);
        if current.selected != cfg.selected { return Err("manifest_changed".into()); }
        if let Some(m) = &manifest { update::current(&home, m, &current.channel)?; }
        let i = match installed {
            Some(i) => i,
            None => {
                let package = file.ok_or("no_release")?;
                let source = if manifest.is_some() { "signed" } else { "official" };
                let i = update::install_package(&home, &package, &release, source)?;
                package.cleanup();
                i
            }
        };
        component::check_install(&home, &i)?;
        component::idle()?;
        if restart {
            component::select_and_restart(&home, &previous, &i.tag, || component::restart_same(&home))?;
        } else {
            select_in(&home, &i.tag)?;
        }
        Ok(i)
    }).await
}

fn select_in(home: &Home, tag: &str) -> Answer<()> {
    if !engine::installed(home).iter().any(|i| i.tag == tag) {
        return Err("tag".into());
    }
    let mut cfg = Config::load(home);
    cfg.selected = tag.into();
    cfg.save(home)
}

/// Chooses the version to play; going back to an earlier one is the same thing.
#[tauri::command]
async fn engine_select(tag: String) -> Answer<()> {
    off(move || {
        let home = Home::find()?;
        let _guard = component::reserve(&home)?;
        select_in(&home, &tag)
    }).await
}

#[tauri::command]
async fn engine_add_local(path: String) -> Answer<engine::Installed> {
    off(move || {
        let home = Home::find()?;
        let _guard = component::reserve(&home)?;
        let i = update::install_local(&home, Path::new(&path))?;
        nvfiles::share(&home, &home.versions().join(&i.tag));
        select_in(&home, &i.tag)?;
        Ok(i)
    })
    .await
}

#[tauri::command]
async fn engine_remove(tag: String) -> Answer<()> {
    off(move || {
        let home = Home::find()?;
        let _guard = component::reserve(&home)?;
        update::remove_engine(&home, &tag)
    })
    .await
}

/// Everything that is newer, with one press: the engine first, then this program, which opens again by itself.
#[tauri::command]
async fn update_all(app: AppHandle) -> Answer<()> {
    let home = Home::find()?;
    let m = component::checked_manifest(&home)?;
    let cfg = Config::load(&home);
    let chosen = engine::chosen(&home, &cfg);
    let launcher = m.launcher.clone().filter(|r| launcher_offered(&r.version, &cfg));
    if launcher.is_some() {
        // Before the engine changes: this is what one goes back to.
        keep_this(home.clone()).await?;
    }
    if let Some(tag) = update::offered(&m, chosen.as_ref(), None).filter(|r| chosen.is_none() || !goback::skipped(&r.version, &cfg.skipped_engine)).map(|r| r.tag.clone()) {
        install_component(home.clone(), Some(tag.clone()), false, &teller(app.clone(), "Scuba Engine".into())).await?;
    }
    let Some(r) = launcher else { return Ok(()) };
    let _operation = UPDATE_ACTION.try_lock().map_err(|_| "busy")?;
    let guard = component::reserve(&home)?;
    let file = update::download(&home, &r, &teller(app.clone(), "Scuba".into())).await?;
    off(move || {
        let _guard = guard;
        update::current(&home, &m, &Config::load(&home).channel)?;
        component::replace_launcher(&home, &r, &file)
    }).await?;
    app.exit(0);
    Ok(())
}

async fn keep_this(home: Home) -> Answer<()> {
    off(move || goback::keep(&home, &std::env::current_exe().map_err(|e| e.to_string())?, VERSION)).await
}

/// The earlier launchers kept on this PC.
#[tauri::command]
async fn launcher_earlier() -> Answer<Vec<goback::Earlier>> {
    off(|| Ok(goback::list(&Home::find()?, VERSION))).await
}

/// Goes to one of them; this program closes and that one opens.
#[tauri::command]
async fn launcher_go(app: AppHandle, version: String, settings: bool) -> Answer<()> {
    let _operation = UPDATE_ACTION.try_lock().map_err(|_| "busy")?;
    off(move || {
        let home = Home::find()?;
        let _guard = component::reserve(&home)?;
        let program = std::env::current_exe().map_err(|e| e.to_string())?;
        goback::go(&home, &program, VERSION, &version, settings, |r, file| component::replace_launcher(&home, r, file))
    }).await?;
    app.exit(0);
    Ok(())
}

/// What was gone back from is offered again.
#[tauri::command]
async fn update_unskip() -> Answer<()> {
    off(|| {
        let home = Home::find()?;
        let mut cfg = Config::load(&home);
        (cfg.skipped_launcher, cfg.skipped_engine) = (String::new(), String::new());
        cfg.save(&home)
    }).await
}

/// A new program put in the `Update` folder beside this one's: its version, "" for none.
#[tauri::command]
async fn update_waiting() -> Answer<String> {
    off(|| Ok(waiting()?.map(|r| r.version).unwrap_or_default())).await
}

fn waiting() -> Answer<Option<update::Release>> {
    let cfg = Config::load(&Home::find()?);
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(program.parent().and_then(Path::parent).and_then(|root| component::waiting_in(&root.join("Update"))).filter(|r| launcher_offered(&r.version, &cfg)))
}

#[tauri::command]
async fn update_from_folder(app: AppHandle) -> Answer<()> {
    let _operation = UPDATE_ACTION.try_lock().map_err(|_| "busy")?;
    off(|| {
        let home = Home::find()?;
        let _guard = component::reserve(&home)?;
        let r = waiting()?.ok_or("no_release")?;
        let file = PathBuf::from(&r.url);
        goback::keep(&home, &std::env::current_exe().map_err(|e| e.to_string())?, VERSION)?;
        component::replace_launcher(&home, &r, &file)
    }).await?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn cancel_download() {
    update::cancel();
}

// ---- Scuba's own ----

#[tauri::command]
async fn scuba_state() -> Answer<scuba::State> {
    off(|| {
        let home = Home::find()?;
        Ok(scuba::state(&home, &Config::load(&home)))
    }).await
}

#[tauri::command]
async fn scuba_fix(on: bool) -> Answer<()> {
    off(move || {
        let _busy = engine::Busy::take()?;
        if !engine::running_game().is_empty() {
            return Err("busy".into());
        }
        let home = Home::find()?;
        scuba::settle_fix(&home, on)?;
        let mut cfg = Config::load(&home);
        cfg.dlss5_fix = on;
        cfg.save(&home)
    }).await
}

#[tauri::command]
async fn scuba_live(on: bool) -> Answer<()> {
    off(move || {
        let home = Home::find()?;
        let mut cfg = Config::load(&home);
        cfg.live_switches = on;
        cfg.save(&home)
    }).await
}

#[tauri::command]
async fn scuba_bring_settings() -> Answer<()> {
    off(|| {
        let _busy = engine::Busy::take()?;
        if !engine::running_game().is_empty() {
            return Err("running".into());
        }
        scuba::bring_settings(&Home::find()?)
    }).await
}

#[tauri::command]
async fn scuba_bring(app: AppHandle, shaders: bool) -> Answer<()> {
    let _operation = UPDATE_ACTION.try_lock().map_err(|_| "busy")?;
    off(move || {
        let _busy = engine::Busy::take()?;
        if !engine::running_game().is_empty() {
            return Err("busy".into());
        }
        let say = teller(app, "Scuba".into());
        scuba::bring(&Home::find()?, shaders, &say)
    }).await
}

// ---- NVIDIA's files and driver profile ----

#[tauri::command]
async fn nvidia_files_add(path: String) -> Answer<nvfiles::State> {
    off(move || {
        let home = Home::find()?;
        let version = engine::chosen(&home, &Config::load(&home)).ok_or("no_engine")?;
        let from = PathBuf::from(path);
        let from = if from.is_dir() { nvfiles::From::Folders(vec![from.clone(), from.join("bin").join("x64")]) } else { nvfiles::From::Zip(from) };
        nvfiles::put(&home.versions().join(version.tag), &from)
    })
    .await
}

/// Downloads NVIDIA's own package from NVIDIA's page and takes the files the engine needs; the DLSS 5 model, which is not
/// in it, from another launcher on this PC if one has it.
#[tauri::command]
async fn nvidia_files_get(app: AppHandle) -> Answer<nvfiles::State> {
    let _operation = UPDATE_ACTION.try_lock().map_err(|_| "busy")?;
    let home = Home::find()?;
    let _guard = component::reserve(&home)?;
    let version = home.versions().join(engine::chosen(&home, &Config::load(&home)).ok_or("no_engine")?.tag);
    if !nvfiles::state(&version).missing.is_empty() {
        let (url, size, sha256) = nvfiles::SDK;
        let package = update::Release { version: "2.14.16".into(), url: url.into(), size, sha256: sha256.into(), ..Default::default() };
        let file = update::download(&home, &package, &teller(app, "DLSS files".into())).await?;
        let to = version.clone();
        off(move || {
            nvfiles::put(&to, &nvfiles::From::Zip(file.clone()))?;
            let _ = std::fs::remove_file(file);
            Ok(())
        }).await?;
    }
    off(move || {
        let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
        let among: Vec<PathBuf> = [var("LOCALAPPDATA"), var("APPDATA")].into_iter().flatten().collect();
        nvfiles::find_model(&version, &among);
        Ok(nvfiles::state(&version))
    }).await
}

/// The engine's own command as administrator: the shader heap in the driver's profile for the engine's
/// program alone. Only when the player presses the button; Windows asks them.
#[tauri::command]
async fn driver_profile() -> Answer<()> {
    off(|| {
        let home = Home::find()?;
        let version = engine::chosen(&home, &Config::load(&home)).ok_or("no_engine")?;
        let args = engine::driver_profile_args(dialect::of(&version));
        elevated(&home.versions().join(version.tag).join(home::ENGINE_EXE), args)
    })
    .await
}

fn elevated(exe: &Path, args: &str) -> Answer<()> {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    let (file, args) = (HSTRING::from(exe.as_os_str()), HSTRING::from(args));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        ..Default::default()
    };
    // SAFETY: the strings live through the call; the process handle is ours and closed here.
    unsafe {
        ShellExecuteExW(&mut info).map_err(|_| "cancelled")?;
        if info.hProcess.is_invalid() {
            return Err("cancelled".into());
        }
        WaitForSingleObject(info.hProcess, 60_000);
        let mut code = 1;
        let read = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        read.map_err(|e| e.to_string())?;
        match code {
            0 => Ok(()),
            3 => Err("profile_not_here".into()),
            c => Err(format!("profile_failed:{c}")),
        }
    }
}

// ---- saved games ----

fn closed() -> Answer<saves::Places> {
    if engine::busy() || engine::running_game() == "scuba" {
        return Err("running".into());
    }
    Ok(saves::places(&Home::find()?.root))
}

#[tauri::command]
async fn saves_list() -> Answer<saves::Saves> {
    off(|| Ok(saves::list(&saves::places(&Home::find()?.root)))).await
}

/// Every saved game on this PC, of this launcher and the others.
#[tauri::command]
async fn saves_found() -> Answer<savefind::Search> {
    off(|| {
        let home = Home::find()?;
        Ok(savefind::search(&home.root, &Config::load(&home).game_dir))
    })
    .await
}

/// One change of the saved games: each keeps a copy of them first.
#[tauri::command]
async fn saves_do(what: String, id: String) -> Answer<()> {
    off(move || {
        let p = closed()?;
        let before = hyper::there(&p);
        let done = match what.as_str() {
            "keep" => saves::keep(&p, &id, false).and_then(|k| k.map(drop).ok_or_else(|| "no_saves".into())),
            "delete_slot" => saves::delete_slot(&p, &id),
            "start_over" => saves::start_over(&p),
            "restore" => saves::restore(&p, &id),
            "delete_copy" => saves::delete_copy(&p, &id),
            "import" => saves::import(&p, Path::new(&id)).map(drop),
            "take" => {
                let home = Home::find()?;
                savefind::take(&p, &savefind::search(&home.root, &Config::load(&home).game_dir), &id)
            }
            _ => Err("unknown".into()),
        };
        done.and_then(|()| hyper::noted(&Home::find()?, &before))
    })
    .await
}

// ---- storage ----

#[tauri::command]
async fn storage_state(measure: bool) -> Answer<storage::StorageState> {
    off(move || {
        let home = Home::find()?;
        Ok(storage::state(&home.root, &backups_dir(&Config::load(&home)), measure))
    })
    .await
}

#[tauri::command]
async fn storage_do(what: String, path: String) -> Answer<String> {
    off(move || {
        closed()?;
        let home = Home::find()?;
        let backups = backups_dir(&Config::load(&home));
        let shown = |p: Option<PathBuf>| p.map(|p| p.display().to_string()).unwrap_or_default();
        match what.as_str() {
            "backup" => storage::backup(&home.root, &backups, "").map(shown),
            "restore" => storage::restore(&home.root, Path::new(&path), &backups).map(shown),
            "purge_driver" => storage::purge(&home.root, &home::local_app_data()?, true).map(|n| n.to_string()),
            _ => Err("unknown".into()),
        }
    })
    .await
}

// ---- music ----

#[tauri::command]
fn music_song() -> Answer<Option<music::Song>> {
    Ok(music::song(&Home::find()?))
}

#[tauri::command]
async fn music_choose(path: String) -> Answer<music::Song> {
    off(move || music::choose(&Home::find()?, Path::new(&path))).await
}

/// The song as bytes, not as text: some megabytes.
#[tauri::command]
async fn music_bytes() -> Answer<tauri::ipc::Response> {
    off(|| music::bytes(&Home::find()?)).await.map(tauri::ipc::Response::new)
}

#[tauri::command]
fn music_from(second: u32) -> Answer<()> {
    music::start_at(&Home::find()?, second)
}

#[tauri::command]
fn music_remove() -> Answer<()> {
    music::remove(&Home::find()?)
}

/// Whether the game runs, whoever started it: a shortcut's start is another program's, and says nothing to this window.
#[tauri::command]
async fn game_on() -> Answer<bool> {
    off(|| Ok(engine::running_game() == "scuba")).await
}

// ---- outside ----

/// An address the launcher may open: NVIDIA's Streamline SDK release page. It is pinned here, never taken from the
/// manifest.
fn link(which: &str) -> Option<String> {
    match which {
        "streamline" => Some(nvfiles::SDK_PAGE.into()),
        _ => None,
    }
}

#[test]
fn links_are_fixed_https_addresses() {
    assert_eq!(link("streamline").as_deref(), Some("https://github.com/NVIDIA-RTX/Streamline/releases/tag/v2.14.16"));
    for which in ["", "Streamline", "https://example.com", "file:///C:/Windows"] {
        assert_eq!(link(which), None, "{which}");
    }
}

#[test]
fn the_windows_manifest_is_one_tauri_can_embed() {
    let m = include_str!("../windows-app-manifest.xml");
    for needed in [r#"level="asInvoker""#, "{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}", r#"name="Microsoft.Windows.Common-Controls""#, "<dpiAwareness"] {
        assert!(m.contains(needed), "{needed}");
    }
    // tauri-winres writes each line in quotes after a space: no XML declaration, no ' or \.
    assert!(!m.trim_start().starts_with("<?xml") && !m.contains(['\'', '\\']));
    // The text of an element on one line, or it gets spaces.
    assert!(m.lines().filter(|l| l.contains("<dpiAware")).all(|l| l.contains("</dpiAware")));
}

/// What the build script gave the resource compiler, which links it into the program: tauri-winres'
/// `resource.rc`, with each line of the manifest above in quotes. A build script of another commit,
/// taken from a target folder that another checkout shares, writes Tauri's own manifest there instead,
/// and this fails.
#[cfg(windows)]
#[test]
fn the_program_is_built_with_that_manifest() {
    let rc = include_str!(concat!(env!("OUT_DIR"), "/resource.rc"));
    for line in include_str!("../windows-app-manifest.xml").lines().map(str::trim).filter(|l| !l.is_empty()) {
        assert!(rc.contains(&format!("\" {} \"", line.replace('"', "\"\""))), "{line}");
    }
}

#[tauri::command]
fn open_link(which: String) -> Answer<()> {
    tauri_plugin_opener::open_url(link(&which).ok_or("no_link")?, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_optiscaler(tag: String, current: String, next: String) -> Answer<()> {
    let _operation = UPDATE_ACTION.try_lock().map_err(|_| "busy")?;
    if engine::busy() || !engine::running_game().is_empty() {
        return Err("busy".into());
    }
    let home = Home::find()?;
    let chosen = engine::chosen(&home, &Config::load(&home)).ok_or("opti_changed")?;
    if chosen.tag != tag || !engine::tag_ok(&tag) {
        return Err("opti_changed".into());
    }
    optiscaler::set(&home.versions().join(&chosen.tag), &current, &next)
}

#[tauri::command]
async fn mods_list() -> Answer<modlist::View> {
    off(|| Ok(modlist::view(&Home::find()?))).await
}

/// Downloads a mod and what it needs, sets them up and turns them on.
#[tauri::command]
async fn mod_on(app: AppHandle, id: String, again: Option<bool>) -> Answer<modlist::View> {
    let _operation = UPDATE_ACTION.try_lock().map_err(|_| "busy")?;
    let home = Home::find()?;
    update::uncancel();
    let last = Mutex::new(std::time::Instant::now());
    let say = |what: &str, done: u64, total: u64| {
        let mut last = held(&last);
        if done >= total || last.elapsed().as_millis() > 100 {
            *last = std::time::Instant::now();
            let _ = app.emit("download", Down { what: what.into(), done, total });
        }
    };
    if again == Some(true) { modlist::again(&home, &id, &say).await? } else { modlist::turn_on(&home, &id, &say).await? }
    off(move || Ok(modlist::view(&home))).await
}

#[tauri::command]
async fn mod_off(id: String, forget: bool) -> Answer<modlist::View> {
    let _operation = UPDATE_ACTION.try_lock().map_err(|_| "busy")?;
    off(move || {
        let home = Home::find()?;
        if forget { modlist::remove(&home, &id)? } else { modlist::turn_off(&home, &id)? }
        Ok(modlist::view(&home))
    }).await
}

/// Turns Hyperdrive on; the first time its package is downloaded and unpacked.
#[tauri::command]
async fn hyper_on(app: AppHandle) -> Answer<()> {
    let _operation = UPDATE_ACTION.try_lock().map_err(|_| "busy")?;
    closed()?;
    let home = Home::find()?;
    update::uncancel();
    hyper::get(&home, &teller(app, "Scuba Hyperdrive".into())).await?;
    // A mod that cannot be had is no reason not to turn it on: the Mods page says which.
    let _ = modlist::hyper_ready(&home, &|_, _, _| {}).await;
    off(move || hyper_set(&home, true)).await
}

/// Back to Scuba's own engine; `remove` takes Hyperdrive's program files away too.
#[tauri::command]
async fn hyper_off(remove: bool) -> Answer<()> {
    let _operation = UPDATE_ACTION.try_lock().map_err(|_| "busy")?;
    off(move || {
        closed()?;
        let home = Home::find()?;
        hyper_set(&home, false)?;
        if remove { hyper::remove(&home) } else { Ok(()) }
    })
    .await
}

fn hyper_set(home: &Home, on: bool) -> Answer<()> {
    let mut cfg = Config::load(home);
    cfg.hyperdrive = on;
    cfg.save(home)
}

/// The saved games that went on in both engines, to choose between.
#[tauri::command]
async fn hyper_both() -> Answer<Vec<hyper::Two>> {
    off(|| hyper::both(&Home::find()?)).await
}

/// The player's own download of a mod that this program may not fetch.
#[tauri::command]
async fn mod_add(id: String, path: String) -> Answer<modlist::View> {
    let _operation = UPDATE_ACTION.try_lock().map_err(|_| "busy")?;
    off(move || {
        let home = Home::find()?;
        modlist::add_file(&home, &id, std::path::Path::new(&path))?;
        Ok(modlist::view(&home))
    }).await
}

#[tauri::command]
fn mod_page(id: String) -> Answer<()> {
    tauri_plugin_opener::open_url(modlist::page(&id)?, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_folder(which: String) -> Answer<()> {
    let home = Home::find()?;
    let dir = match which.as_str() {
        "home" => home.root.clone(),
        "logs" => home.logs(),
        "reports" => home.reports(),
        "cache" => home.chosen_cache(&Config::load(&home)),
        "screenshots" => home.screenshots(&Config::load(&home)),
        "saves" => saves::places(&home.root).saves,
        "save_copies" => saves::places(&home.root).library,
        "versions" => home.versions(),
        "hyper_logs" => hyper::logs(&home),
        "mods" => home.mods(),
        "radio_music" => modlist::radio_music(&home).ok_or("unknown")?,
        "backups" => backups_dir(&Config::load(&home)),
        _ => return Err("unknown".into()),
    };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    tauri_plugin_opener::open_path(dir, None::<&str>).map_err(|e| e.to_string())
}

/// The window drew its first page: this version works, the one before may go.
#[tauri::command]
async fn ready(window: tauri::WebviewWindow, failed: Option<bool>) {
    if !startup::ready(&window, failed.unwrap_or(false)).await {
        return;
    }
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        if let Ok(home) = Home::find() {
            selfupdate::mark_started(&home.launcher(), VERSION);
        }
        selfupdate::clean();
    });
}

pub fn run() {
    if let Some(code) = tools::elevate::worker(&std::env::args().skip(1).collect::<Vec<_>>()) {
        std::process::exit(code);
    }
    if let Some(code) = cli::run(std::env::args().skip(1).collect()) {
        std::process::exit(code);
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(startup::setup)
        .on_window_event(startup::window_event)
        .invoke_handler(tauri::generate_handler![
            boot,
            set_optiscaler,
            mods_list,
            hyper_on,
            hyper_off,
            hyper_both,
            mod_on,
            mod_off,
            mod_add,
            mod_page,
            save_config,
            discord_picture,
            discord_upload,
            set_game,
            get_checks,
            play,
            stable_restore,
            prepare,
            cancel_prepare,
            settings_view,
            settings_change,
            settings_reset,
            settings_undo,
            settings_seen,
            settings_variable,
            preset_apply,
            preset_export,
            preset_import,
            preset_save,
            preset_forget,
            bench_list,
            bench_new,
            bench_again,
            bench_remove,
            bench_run,
            session_list,
            session_curve,
            session_compare,
            session_forget,
            report_text,
            report_make,
            log_problems,
            runtime_bytes,
            update_check,
            update_all,
            update_waiting,
            update_unskip,
            launcher_earlier,
            launcher_go,
            update_from_folder,
            engine_install,
            engine_update,
            engine_select,
            engine_add_local,
            engine_remove,
            cancel_download,
            engine_download,
            nvidia_files_add,
            nvidia_files_get,
            driver_profile,
            saves_list,
            saves_found,
            saves_do,
            storage_state,
            storage_do,
            music_song,
            music_choose,
            music_bytes,
            music_from,
            music_remove,
            game_on,
            scuba_state,
            scuba_fix,
            scuba_live,
            scuba_bring,
            scuba_bring_settings,
            open_link,
            open_folder,
            quick_reason,
            shortcut_look,
            shortcut_make,
            shortcut_remove,
            tools::large_pages_state,
            tools::large_pages_allow,
            tools::pagefile_state,
            tools::pagefile_fix,
            tools::pc_notices,
            tools::open_windows_page,
            tools::achievements_list,
            tools::achievements_import,
            tools::achievements_reset,
            tools::shader_cache_state,
            tools::shader_cache_clear,
            tools::shader_cache_move,
            tools::snapshots_list,
            tools::snapshot_make,
            tools::snapshot_restore,
            tools::snapshot_remove,
            tools::settings_file_show,
            tools::mfg_state,
            tools::mfg_install,
            tools::mfg_download,
            tools::mfg_remove,
            ready
        ])
        .run(tauri::generate_context!())
        .expect("the launcher window");
}
