// SPDX-License-Identifier: GPL-3.0-or-later
//! Scuba Private's own folders and the launcher's settings file.
//!
//! Everything is below one folder: the one `home.txt` beside the program names (`..\Data`: a folder relative to the
//! program's), else `%LOCALAPPDATA%\ScubaPrivate2`. Nothing of another edition is read or written here.
//!
//! `SCUBA_PRIVATE_HOME=<absolute folder>` moves everything (tests and benchmark runs with
//! separate data).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FOLDER: &str = "ScubaPrivate2";
/// Beside the program: where its folders are.
const PLACE: &str = "home.txt";
pub const ENGINE_EXE: &str = "scuba-engine.exe";
/// The same engine built for AMD's Zen 5 alone, beside the other in the packages that have it.
pub const ENGINE_ZEN5: &str = "scuba-engine-znver5.exe";
pub const GAME_EXE: &str = "game_scarlett_master.exe";
pub const CACHE_FOLDER: &str = "scuba-cache";
/// The engines after 2.0.0-beta (`cachesize.rs`).
pub const TOML_CACHE_FOLDER: &str = "scuba-cache-2";

#[derive(Clone, Debug)]
pub struct Home {
    pub root: PathBuf,
}

impl Home {
    pub fn find() -> Result<Home, String> {
        if let Some(asked) = std::env::var_os("SCUBA_PRIVATE_HOME").filter(|v| !v.is_empty()) {
            let root = PathBuf::from(asked);
            if !root.is_absolute() {
                return Err("SCUBA_PRIVATE_HOME must be an absolute folder".into());
            }
            return Ok(Home { root });
        }
        if let Some(root) = std::env::current_exe().ok().and_then(|exe| placed(exe.parent()?)) {
            return Ok(Home { root });
        }
        Ok(Home { root: local_app_data()?.join(FOLDER) })
    }

    pub fn launcher(&self) -> PathBuf {
        self.root.join("launcher")
    }
    pub fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }
    pub fn data(&self) -> PathBuf {
        self.root.join("data")
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn downloads(&self) -> PathBuf {
        self.root.join("downloads")
    }
    pub fn bench(&self) -> PathBuf {
        self.root.join("bench")
    }
    pub fn reports(&self) -> PathBuf {
        self.root.join("reports")
    }
    /// The player's own mods (`mods.rs`).
    pub fn mods(&self) -> PathBuf {
        self.root.join("mods")
    }
    /// The engine's cache: the folder the player chose, else our own.
    pub fn cache(&self) -> PathBuf {
        crate::cachesize::engine_cache_in(&self.root)
    }
    /// The cache of the engine chosen ([`crate::engine::chosen`]).
    pub fn chosen_cache(&self, cfg: &Config) -> PathBuf {
        let toml = crate::engine::chosen(self, cfg).is_some_and(|i| crate::dialect::of(&i) == crate::dialect::Dialect::Toml);
        if toml { crate::cachesize::toml_cache_in(&self.root) } else { self.cache() }
    }
    /// Where the pictures of the engine chosen are: those up to 2.0.0-beta keep the photo mode's in their data
    /// folder and are told of no other (`toml_start.rs` names this one to the rest).
    pub fn screenshots(&self, cfg: &Config) -> PathBuf {
        let former = crate::engine::chosen(self, cfg).is_some_and(|i| crate::dialect::of(&i) != crate::dialect::Dialect::Toml);
        if former { self.data().join("screenshots") } else { self.root.join("screenshots") }
    }
    pub fn config_file(&self) -> PathBuf {
        self.launcher().join("config.json")
    }
}

/// The folder `home.txt` in the program's folder names, without the `..` of a relative one.
fn placed(program: &Path) -> Option<PathBuf> {
    use std::path::Component;
    let text = std::fs::read_to_string(program.join(PLACE)).ok()?;
    let named = text.trim_start_matches('\u{feff}').trim();
    if named.is_empty() {
        return None;
    }
    let mut root = PathBuf::new();
    for part in program.join(named).components() {
        match part {
            Component::ParentDir => drop(root.pop()),
            Component::CurDir => {}
            part => root.push(part),
        }
    }
    root.is_absolute().then_some(root)
}

pub fn local_app_data() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|p| p.is_absolute()).ok_or_else(|| "LOCALAPPDATA is not set".into())
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Writes a whole file or leaves the old one: a temporary file beside it, then a rename.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = path.parent().ok_or("no folder")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let part = path.with_extension(format!("{}-{}.part", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let done = std::fs::File::create(&part)
        .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&part, path));
    if let Err(e) = done {
        let _ = std::fs::remove_file(&part);
        return Err(format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy()));
    }
    Ok(())
}

/// How the card's memory is managed (see `vram.rs`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct VramChoice {
    /// "auto" (by this card's budget), "engine" (nothing is sent) or "custom".
    pub profile: String,
    pub guard: bool,
    /// Share of the budget the layer stays under; 0: the engine's own.
    pub target_pct: u32,
    pub kept_mips_mb: u32,
    pub stream_budget_mb: u32,
    pub card_budget_mb: u32,
    pub inflate_cache_mb: u32,
}

impl Default for VramChoice {
    fn default() -> Self {
        Self { profile: "auto".into(), guard: true, target_pct: 0, kept_mips_mb: 0, stream_budget_mb: 0, card_budget_mb: 0, inflate_cache_mb: 0 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    /// "", "en" or "es" (empty: Windows' language).
    pub lang: String,
    pub game_dir: String,
    /// The engine version to play.
    pub selected: String,
    /// "stable" or "experimental": which signed channel the update check reads.
    pub channel: String,
    /// The console picture profile; empty: the in-game menu's.
    pub picture: String,
    /// The game menu options chosen for a start (`options.rs`); a missing key is "as in the game menu".
    pub options: BTreeMap<String, String>,
    pub vram: VramChoice,
    /// Experimental engine switches the player turned on (`engine.rs` EXPERIMENTS).
    pub experiments: BTreeMap<String, String>,
    /// The player's own MFG Unlocker DLL (`unlocker.rs`), set only through `tools::mfg`;
    /// empty: none.
    pub mfg_unlocker: String,
    /// User opt-in only. Never inferred from the GPU, a preset or a previous engine.
    pub fsr4xyz_enabled: bool,
    pub skip_intro: bool,
    /// The menu in the game (`mods.rs`): on for every player (the owner's choice), who can turn it
    /// off on the Mods page.
    pub mod_menu: bool,
    /// Scuba Private's DLSS 5 color fix (`scuba.rs`).
    pub dlss5_fix: bool,
    /// DLSS 5 and frame generation are made ready at each start, so that the game's menu switches them (`scuba.rs`).
    pub live_switches: bool,
    /// The last engine built from `engine/` that was chosen by itself: it is chosen once, not again at each start.
    pub built_engine: String,
    /// The last round of new defaults this file was given ([`DEFAULTS_ROUND`]). Missing from a
    /// saved file means 0, not the new file's round.
    #[serde(default)]
    pub defaults_round: u32,
    /// Every time between presents to a file of its own: percentiles and lows.
    pub measure: bool,
    /// DRED on every start (normally only after a GPU hang).
    pub dred: bool,
    pub backups_dir: String,
    pub check_updates: bool,
    pub close_to_game: bool,
    /// The versions whose saved games were copied before their first start, and news already seen.
    pub news_seen: String,
    /// What the player went back from (`goback.rs`): it is not offered again, the next version is.
    pub skipped_launcher: String,
    pub skipped_engine: String,
    /// What a later version keeps here and this one does not know: handed back as it was.
    #[serde(flatten)]
    pub later: BTreeMap<String, serde_json::Value>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            lang: String::new(),
            game_dir: String::new(),
            selected: String::new(),
            channel: "stable".into(),
            picture: String::new(),
            options: BTreeMap::new(),
            vram: VramChoice::default(),
            experiments: BTreeMap::new(),
            mfg_unlocker: String::new(),
            fsr4xyz_enabled: false,
            skip_intro: true,
            mod_menu: true,
            dlss5_fix: true,
            live_switches: true,
            built_engine: String::new(),
            defaults_round: DEFAULTS_ROUND,
            measure: true,
            dred: false,
            backups_dir: String::new(),
            check_updates: true,
            close_to_game: false,
            news_seen: String::new(),
            skipped_launcher: String::new(),
            skipped_engine: String::new(),
            later: BTreeMap::new(),
        }
    }
}

impl Config {
    /// The saved settings; a file that cannot be read is set aside, never overwritten.
    pub fn load(home: &Home) -> Config {
        let file = home.config_file();
        let Ok(text) = std::fs::read_to_string(&file) else { return Config::default() };
        match serde_json::from_str::<Config>(text.trim_start_matches('\u{feff}')) {
            Ok(mut c) => {
                c.picture = crate::options::picture_name(&c.picture).to_string();
                let round = c.defaults_round;
                new_defaults(home, &mut c);
                // A file of an earlier launcher is written back at once, renamed switches included
                // (round 2), so it says what this launcher starts with.
                if c.defaults_round != round {
                    let _ = c.save(home);
                }
                c
            }
            Err(_) => {
                let _ = std::fs::rename(&file, file.with_extension(format!("broken-{}.json", now())));
                Config::default()
            }
        }
    }

    pub fn save(&self, home: &Home) -> Result<(), String> {
        write_atomic(&home.config_file(), serde_json::to_string_pretty(self).map_err(|e| e.to_string())?.as_bytes())
    }

    pub fn game_ok(&self) -> bool {
        game_folder_ok(Path::new(&self.game_dir))
    }
}

/// Rounds of new defaults given once to a saved file of an earlier launcher:
/// 1 (v1.0.1): the mod menu on, which v1.0.0 wrote down as off for everyone.
/// 2 (v1.1): the engine switches the player chose, under their new names (`SCUBA_*`), with
/// the values chosen.
/// 3 (v2.0.0): the switch was about another menu until now. Off stays off, except for a player
/// who has VISE's in an engine: it would go with the first start.
pub const DEFAULTS_ROUND: u32 = 3;

/// The new defaults a saved file has not had yet, each round once: a player who turns the mod
/// menu off afterwards keeps it off.
fn new_defaults(home: &Home, c: &mut Config) {
    if c.defaults_round < 1 {
        c.mod_menu = true;
    }
    if c.defaults_round < 2 {
        c.experiments = std::mem::take(&mut c.experiments)
            .into_iter()
            .map(|(k, v)| (crate::engine::current_name(&k), v))
            .collect();
    }
    if c.defaults_round < 3 && !c.mod_menu {
        c.mod_menu = crate::engine::installed(home).iter().any(|i| crate::community::vise_on(&home.versions().join(&i.tag)));
    }
    c.defaults_round = c.defaults_round.max(DEFAULTS_ROUND);
}

pub fn game_folder_ok(dir: &Path) -> bool {
    dir.is_absolute() && dir.join(GAME_EXE).is_file()
}

/// The folder with the game's program: the one picked or one directly inside it.
pub fn game_folder_in(picked: &Path) -> Option<PathBuf> {
    if game_folder_ok(picked) {
        return Some(picked.to_path_buf());
    }
    std::fs::read_dir(picked).ok()?.flatten().map(|e| e.path()).find(|p| game_folder_ok(p))
}

#[cfg(test)]
pub(crate) mod scratch {
    use super::*;

    /// A home of its own for a test, deleted at the end.
    pub struct Scratch(pub Home);
    impl Scratch {
        pub fn new(name: &str) -> Scratch {
            let root = std::env::temp_dir().join(format!("scuba-engine-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            Scratch(Home { root })
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0.root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folders_can_be_beside_the_program() {
        let s = scratch::Scratch::new("home-placed");
        let program = s.0.root.join("Scuba Private");
        std::fs::create_dir_all(&program).unwrap();
        assert_eq!(placed(&program), None);
        std::fs::write(program.join(PLACE), "\u{feff}..\\Data\r\n").unwrap();
        assert_eq!(placed(&program), Some(s.0.root.join("Data")));
        std::fs::write(program.join(PLACE), " \r\n").unwrap();
        assert_eq!(placed(&program), None);
    }

    #[test]
    fn should_keep_settings_and_set_a_broken_file_aside() {
        let s = scratch::Scratch::new("config");
        let mut c = Config::load(&s.0);
        assert_eq!(c, Config::default());
        c.options.insert("upscaler".into(), "dlss".into());
        c.vram.profile = "custom".into();
        c.save(&s.0).unwrap();
        assert_eq!(Config::load(&s.0), c);
        std::fs::write(s.0.config_file(), r#"{"lang": "es", "of_a_later_version": {"a": 1}}"#).unwrap();
        let later = Config::load(&s.0);
        later.save(&s.0).unwrap();
        assert!(later.lang == "es" && std::fs::read_to_string(s.0.config_file()).unwrap().contains("of_a_later_version"));
        std::fs::write(s.0.config_file(), "{ not json").unwrap();
        assert_eq!(Config::load(&s.0), Config::default());
        let kept = std::fs::read_dir(s.0.launcher()).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("broken"));
        assert!(kept, "the unreadable file is kept aside");
    }

    #[test]
    fn should_turn_the_mod_menu_on_once_for_a_file_of_an_earlier_launcher() {
        let s = scratch::Scratch::new("defaults");
        assert!(Config::default().mod_menu, "a new player has the menu on");
        std::fs::create_dir_all(s.0.launcher()).unwrap();
        std::fs::write(s.0.config_file(), r#"{"selected": "v1.0.0", "mod_menu": false}"#).unwrap();
        let mut c = Config::load(&s.0);
        assert_eq!((c.mod_menu, c.defaults_round, c.selected.as_str()), (true, DEFAULTS_ROUND, "v1.0.0"));
        c.mod_menu = false;
        c.save(&s.0).unwrap();
        assert!(!Config::load(&s.0).mod_menu, "turned off after the round: it stays off");
        std::fs::write(s.0.config_file(), r#"{"mod_menu": false, "defaults_round": 7}"#).unwrap();
        let later = Config::load(&s.0);
        assert_eq!((later.mod_menu, later.defaults_round), (false, 7), "a later launcher's round is kept");
    }

    #[test]
    fn a_player_with_vise_keeps_its_menu_whatever_the_earlier_switch_said() {
        let s = scratch::Scratch::new("defaults-vise");
        let version = s.0.versions().join("v2.0.0");
        for dir in [&version, &s.0.launcher()] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(version.join(ENGINE_EXE), "x").unwrap();
        let earlier = || {
            std::fs::write(s.0.config_file(), r#"{"mod_menu": false, "defaults_round": 2}"#).unwrap();
            Config::load(&s.0)
        };
        assert_eq!((earlier().mod_menu, earlier().defaults_round), (false, DEFAULTS_ROUND), "off stays off");
        crate::shared_vise::install(&version).unwrap();
        let mut c = earlier();
        assert!(c.mod_menu);
        c.mod_menu = false;
        c.save(&s.0).unwrap();
        assert!(!Config::load(&s.0).mod_menu, "once");
    }

    #[test]
    fn should_rename_the_saved_switches_once_and_keep_their_values() {
        let s = scratch::Scratch::new("renamed");
        std::fs::create_dir_all(s.0.launcher()).unwrap();
        // A v1.0.1 file (round 1) with the switches its owner chose.
        let file = r#"{"defaults_round": 1, "experiments": {"OLDER_DSTORAGE_WORKERS": "4", "OLDER_NV_HOLD_FREED_VIEWS": "1"}}"#;
        std::fs::write(s.0.config_file(), file).unwrap();
        let c = Config::load(&s.0);
        let want: BTreeMap<String, String> = [("SCUBA_DSTORAGE_WORKERS", "4"), ("SCUBA_NV_HOLD_FREED_VIEWS", "1")]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        assert_eq!((c.experiments.clone(), c.defaults_round), (want.clone(), DEFAULTS_ROUND));
        let saved: Config = serde_json::from_str(&std::fs::read_to_string(s.0.config_file()).unwrap()).unwrap();
        assert_eq!((saved.experiments, saved.defaults_round), (want.clone(), DEFAULTS_ROUND), "written back at once");
        c.save(&s.0).unwrap();
        assert_eq!(Config::load(&s.0).experiments, want, "saved under the new names, renamed once");
    }

    #[test]
    fn should_open_the_pictures_where_the_chosen_engine_puts_them() {
        let s = scratch::Scratch::new("screenshots");
        let at = |selected: &str| s.0.screenshots(&Config { selected: selected.into(), ..Config::default() });
        assert_eq!(at(""), s.0.root.join("screenshots"), "no engine yet");
        for tag in ["v2.0.0-beta", "v2.0.0"] {
            let version = s.0.versions().join(tag);
            std::fs::create_dir_all(&version).unwrap();
            std::fs::write(version.join(ENGINE_EXE), "x").unwrap();
        }
        assert_eq!(at("v2.0.0-beta"), s.0.data().join("screenshots"));
        assert_eq!(at("v2.0.0"), s.0.root.join("screenshots"));
    }

    #[test]
    fn should_find_the_game_in_the_picked_folder_or_one_inside() {
        let s = scratch::Scratch::new("game");
        let inside = s.0.root.join("pick").join("build");
        std::fs::create_dir_all(&inside).unwrap();
        assert_eq!(game_folder_in(&s.0.root.join("pick")), None);
        std::fs::write(inside.join(GAME_EXE), "x").unwrap();
        assert_eq!(game_folder_in(&s.0.root.join("pick")), Some(inside.clone()));
        assert_eq!(game_folder_in(&inside), Some(inside));
    }
}
