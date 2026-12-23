// SPDX-License-Identifier: GPL-3.0-or-later
//! The Storage page: where the game keeps its caches, saved games and settings, how much each
//! takes, and the few safe things the player can do with them.
//!
//! Places (all below `%LOCALAPPDATA%\ScubaPrivate2`, this edition's own):
//! - `scuba-cache` (`SCUBA_CACHE_DIR`): the translated shaders, the pipelines and their list, the
//!   decoded DirectStorage store (`dstorage`) and the launcher's "prepared" marks; the engines after
//!   2.0.0-beta have theirs in `scuba-cache-2`;
//! - `data\7952987A` (`SCUBA_DATA_DIR`): the saved games (`saves`), the title's persistent local
//!   storage (`storage`) and the game menu's `settings.ini`, all side by side.
//!//! A cache may be deleted (the game makes it again; the next start prepares again). Saved games
//! are never deleted: a backup is a `.zip` of `saves` and `storage`, and a restore first zips
//! what is there now, then moves it aside (`launcher\restore-previous\<time>`) before putting the
//! backup's copy in its place.

use serde::Serialize;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The title's folder of the runtime's data.
pub const TITLE: &str = "7952987A";
/// The file a backup carries to say what it is.
const MANIFEST: &str = "scuba-engine-backup.json";
/// Folders of the title's data a backup holds (the F1 settings and the crash dumps stay out).
const BACKED_UP: [&str; 2] = ["saves", "storage"];

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Place {
    pub id: &'static str,
    pub path: String,
    pub exists: bool,
    /// Measured only when asked (`None` until then).
    pub bytes: Option<u64>,
    pub files: Option<u64>,
    /// Seconds since 1970 of the newest file (0 when unknown or empty).
    pub modified: u64,
    /// The folders directly inside, each with its size (caches only, when measured).
    pub parts: Vec<(String, u64)>,
}

#[derive(Serialize, Clone, Debug)]
pub struct StorageState {
    pub caches: Vec<Place>,
    pub saves: Place,
    pub settings: Place,
    /// The settings of the engines after 2.0.0-beta.
    pub settings_toml: Place,
    pub backups: String,
}

fn seconds(t: std::time::SystemTime) -> u64 {
    t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn plain_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
}

/// Bytes, files and the newest change below `path`; links are not followed.
pub fn measure(path: &Path) -> (u64, u64, u64) {
    let (mut bytes, mut files, mut newest) = (0, 0, 0);
    let mut todo = vec![path.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() && !kind.is_symlink() {
                todo.push(e.path());
            } else if let Ok(m) = e.metadata() {
                bytes += m.len();
                files += 1;
                newest = newest.max(m.modified().map_or(0, seconds));
            }
        }
    }
    (bytes, files, newest)
}

/// The cache folders, by id.
pub fn cache_dirs(private: &Path) -> Vec<(&'static str, PathBuf)> {
    vec![
        ("engine", crate::cachesize::engine_cache_in(private)),
        ("engine2", crate::cachesize::toml_cache_in(private)),
    ]
}

pub fn title_dir(private: &Path) -> PathBuf {
    private.join("data").join(TITLE)
}

fn place(id: &'static str, path: &Path, measure_it: bool, parts: bool) -> Place {
    let exists = path.exists();
    let mut p = Place { id, path: path.display().to_string(), exists, bytes: None, files: None, modified: 0, parts: Vec::new() };
    if measure_it && exists {
        if path.is_file() {
            let m = std::fs::metadata(path).ok();
            p.bytes = Some(m.as_ref().map_or(0, |m| m.len()));
            p.files = Some(1);
            p.modified = m.and_then(|m| m.modified().ok()).map_or(0, seconds);
        } else {
            let (b, f, n) = measure(path);
            (p.bytes, p.files, p.modified) = (Some(b), Some(f), n);
            if parts {
                let mut list: Vec<(String, u64)> = std::fs::read_dir(path)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .filter(|e| plain_dir(&e.path()))
                    .map(|e| (e.file_name().to_string_lossy().into_owned(), measure(&e.path()).0))
                    .collect();
                list.sort_by(|a, b| b.1.cmp(&a.1));
                p.parts = list;
            }
        }
    }
    p
}

/// The saved games' place: `saves` and `storage` together, under the title's data folder.
fn saves_place(private: &Path, measure_it: bool) -> Place {
    let title = title_dir(private);
    let mut p = place("saves", &title.join("saves"), measure_it, false);
    if measure_it {
        let (b, f, n) = measure(&title.join("storage"));
        p.bytes = Some(p.bytes.unwrap_or(0) + b);
        p.files = Some(p.files.unwrap_or(0) + f);
        // The newest change of the saves themselves (the storage is touched at every start).
        if p.modified == 0 {
            p.modified = n;
        }
    }
    p
}

/// Everything the page shows; sizes only when `measure_it` (slow with many shader files: call it
/// off the UI thread).
pub fn state(private: &Path, backups: &Path, measure_it: bool) -> StorageState {
    StorageState {
        caches: cache_dirs(private).into_iter().map(|(id, path)| place(id, &path, measure_it, true)).collect(),
        saves: saves_place(private, measure_it),
        settings: place("settings", &title_dir(private).join("settings.ini"), measure_it, false),
        settings_toml: place("settings_toml", &private.join("data").join(crate::dialect::TOML), measure_it, false),
        backups: backups.display().to_string(),
    }
}

/// Deletes the cache `id` (the game must be closed: the caller checks). Only one of the known
/// folders, only a real folder (not a link) and only below `private`; the bytes freed.
pub fn delete_cache(private: &Path, id: &str) -> Result<u64, String> {
    let (_, path) = cache_dirs(private).into_iter().find(|(i, _)| *i == id).ok_or("unknown cache")?;
    // The engines' caches may sit where the player chose: then only their own two folders.
    let chosen = crate::cachesize::custom_cache(private).is_some_and(|c| c == path || c.with_file_name(crate::home::TOML_CACHE_FOLDER) == path);
    if !chosen && (!path.starts_with(private) || path == private) {
        return Err("that folder is not one of the game's caches".into());
    }
    if !path.exists() {
        return Ok(0);
    }
    if !plain_dir(&path) {
        return Err("that cache is a link to another folder: delete it by hand".into());
    }
    let (bytes, _, _) = measure(&path);
    std::fs::remove_dir_all(&path).map_err(|e| format!("could not delete everything (a file may be in use): {e}"))?;
    Ok(bytes)
}

/// The graphics driver's own shader caches, shared with every other game.
const DRIVER_CACHES: [[&str; 2]; 3] = [["NVIDIA", "DXCache"], ["NVIDIA", "GLCache"], ["D3DSCache", ""]];

/// Deletes every cache of the game, and with `driver` the driver's shader caches below `local`
/// (files in use are left): the bytes freed.
pub fn purge(private: &Path, local: &Path, driver: bool) -> Result<u64, String> {
    let mut freed = 0;
    // One cache that cannot go (a file in use, a link) does not keep the others.
    let mut failed = None;
    for (id, _) in cache_dirs(private) {
        match delete_cache(private, id) {
            Ok(n) => freed += n,
            Err(e) => failed = Some(e),
        }
    }
    // The usual folders too, left behind when the cache was moved.
    for name in [crate::home::CACHE_FOLDER, crate::home::TOML_CACHE_FOLDER] {
        let usual = private.join(name);
        if plain_dir(&usual) {
            let (bytes, _, _) = measure(&usual);
            match std::fs::remove_dir_all(&usual) {
                Ok(()) => freed += bytes,
                Err(e) => failed = Some(e.to_string()),
            }
        }
    }
    if driver {
        for [a, b] in DRIVER_CACHES {
            let root = if b.is_empty() { local.join(a) } else { local.join(a).join(b) };
            if plain_dir(&root) {
                freed += empty(&root);
            }
        }
    }
    match failed {
        Some(e) => Err(e),
        None => Ok(freed),
    }
}

fn empty(dir: &Path) -> u64 {
    let mut freed = 0;
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() && !kind.is_symlink() {
            freed += empty(&e.path());
            let _ = std::fs::remove_dir(e.path());
        } else if kind.is_file() {
            let size = e.metadata().map_or(0, |m| m.len());
            if std::fs::remove_file(e.path()).is_ok() {
                freed += size;
            }
        }
    }
    freed
}

/// `Scuba Saves 2026-12-08 21-30-05.zip`, or with `prefix` ("before restore").
pub fn backup_name(prefix: &str, now: std::time::SystemTime) -> String {
    let (y, mo, d, h, mi, s) = civil(seconds(now) as i64 + local_offset_s());
    let head = if prefix.is_empty() { "Scuba Saves".to_string() } else { format!("Scuba Saves ({prefix})") };
    format!("{head} {y:04}-{mo:02}-{d:02} {h:02}-{mi:02}-{s:02}.zip")
}

/// `20261208-213005`, local time: the start of a log's name.
pub fn stamp(now: std::time::SystemTime) -> String {
    let (y, mo, d, h, mi, s) = civil(seconds(now) as i64 + local_offset_s());
    format!("{y:04}{mo:02}{d:02}-{h:02}{mi:02}{s:02}")
}

/// The local time's offset from UTC in seconds (Windows' own clock settings; 0 when unknown).
fn local_offset_s() -> i64 {
    use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    let mut tz = TIME_ZONE_INFORMATION::default();
    // SAFETY: the structure is ours and lives through the call.
    let r = unsafe { GetTimeZoneInformation(&mut tz) };
    let bias = match r {
        2 => tz.Bias + tz.DaylightBias,
        0xFFFF_FFFF => return 0,
        _ => tz.Bias + tz.StandardBias,
    };
    -(bias as i64) * 60
}

/// Year, month, day, hour, minute, second of `secs` since 1970 (proleptic Gregorian).
fn civil(secs: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d, (rem / 3600) as u32, (rem % 3600 / 60) as u32, (rem % 60) as u32)
}

fn add_tree<W: Write + std::io::Seek>(zip: &mut zip::ZipWriter<W>, root: &Path, name: &str) -> Result<(), String> {
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut todo = vec![(root.to_path_buf(), name.to_string())];
    while let Some((dir, prefix)) = todo.pop() {
        zip.add_directory(format!("{prefix}/"), options).map_err(|e| e.to_string())?;
        let mut entries: Vec<_> = std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let kind = e.file_type().map_err(|e| e.to_string())?;
            let child = format!("{prefix}/{}", e.file_name().to_string_lossy());
            if kind.is_symlink() {
                continue;
            } else if kind.is_dir() {
                todo.push((e.path(), child));
            } else {
                zip.start_file(child, options).map_err(|e| e.to_string())?;
                let mut f = std::fs::File::open(e.path()).map_err(|e| e.to_string())?;
                std::io::copy(&mut f, zip).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

/// Zips the title's `saves` and `storage` into `folder` (made when missing); the file's path.
/// `None` when there are no saved games yet.
pub fn backup(private: &Path, folder: &Path, prefix: &str) -> Result<Option<PathBuf>, String> {
    let title = title_dir(private);
    if !plain_dir(&title.join("saves")) {
        return Ok(None);
    }
    std::fs::create_dir_all(folder).map_err(|e| format!("cannot make the backup folder: {e}"))?;
    let mut target = folder.join(backup_name(prefix, std::time::SystemTime::now()));
    let mut n = 2;
    while target.exists() {
        target = folder.join(backup_name(prefix, std::time::SystemTime::now()).replace(".zip", &format!(" ({n}).zip")));
        n += 1;
    }
    let part = target.with_extension("zip.part");
    let write = || -> Result<(), String> {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&part).map_err(|e| e.to_string())?);
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file(MANIFEST, options).map_err(|e| e.to_string())?;
        let created = seconds(std::time::SystemTime::now());
        let manifest = serde_json::json!({ "title": TITLE, "created": created, "launcher": env!("CARGO_PKG_VERSION"), "folders": BACKED_UP });
        zip.write_all(manifest.to_string().as_bytes()).map_err(|e| e.to_string())?;
        for name in BACKED_UP {
            let dir = title.join(name);
            if plain_dir(&dir) {
                add_tree(&mut zip, &dir, name)?;
            }
        }
        zip.finish().map_err(|e| e.to_string())?;
        Ok(())
    };
    if let Err(e) = write() {
        let _ = std::fs::remove_file(&part);
        return Err(format!("the backup could not be written: {e}"));
    }
    std::fs::rename(&part, &target).map_err(|e| e.to_string())?;
    Ok(Some(target))
}

/// Puts the backup `zip` in place of the current saved games. The game must be closed (the caller
/// checks). Before anything changes the current ones are zipped into `auto_folder` and then moved
/// to `launcher\restore-previous\<time>`: nothing is deleted. The automatic backup's path.
pub fn restore(private: &Path, zip: &Path, auto_folder: &Path) -> Result<Option<PathBuf>, String> {
    let title = title_dir(private);
    let previous = private.join("launcher").join("restore-previous");
    let mut stamp = seconds(std::time::SystemTime::now());
    while previous.join(stamp.to_string()).exists() || title.join(format!(".restore-{stamp}")).exists() {
        stamp += 1;
    }
    let staging = title.join(format!(".restore-{stamp}"));
    let _ = std::fs::remove_dir_all(&staging);
    let unpacked = crate::saves::unzip(zip, &staging);
    let check = unpacked.and_then(|()| {
        let saves = staging.join("saves");
        if !plain_dir(&saves) {
            return Err("that file is not a backup of saved games made by the launcher (no saves folder inside)".to_string());
        }
        let mut found = Vec::new();
        crate::saves::find_containers(&saves, 0, &mut found);
        if found.is_empty() {
            return Err("that backup holds no saved game of this game".to_string());
        }
        Ok(())
    });
    if let Err(e) = check {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    // 1. A copy of what is there now, before anything changes.
    let auto = match backup(private, auto_folder, "before restore") {
        Ok(a) => a,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(e);
        }
    };
    // 2. Move the current folders aside (kept), then the backup's in their place.
    let aside = previous.join(stamp.to_string());
    std::fs::create_dir_all(&aside).map_err(|e| e.to_string())?;
    let mut moved: Vec<&str> = Vec::new();
    let mut placed: Vec<&str> = Vec::new();
    let result = (|| -> Result<(), String> {
        for name in BACKED_UP {
            if !staging.join(name).exists() {
                continue;
            }
            if title.join(name).exists() {
                std::fs::rename(title.join(name), aside.join(name)).map_err(|e| format!("could not move the current {name} aside: {e}"))?;
                moved.push(name);
            }
            std::fs::rename(staging.join(name), title.join(name)).map_err(|e| format!("could not put the backup's {name} in place: {e}"))?;
            placed.push(name);
        }
        Ok(())
    })();
    if let Err(e) = result {
        // Undo: the backup's folders out, the player's own back.
        for name in placed {
            let _ = std::fs::rename(title.join(name), staging.join(name));
        }
        for name in moved {
            let _ = std::fs::rename(aside.join(name), title.join(name));
        }
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(&staging);
    Ok(auto)
}

/// The Documents folder (Windows' own setting, OneDrive included), else the profile's.
pub fn documents() -> Option<PathBuf> {
    use windows::Win32::System::Registry::HKEY_CURRENT_USER;
    crate::gpu::reg_string(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders", "Personal")
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .or_else(|| std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("Documents")))
}

/// The folder of this name, or the one of up to 2.1.3 where it is there already: its backups stay in the list.
fn backups_in(documents: &Path) -> PathBuf {
    let before = documents.join("Scuba Private Backups");
    if before.is_dir() { before } else { documents.join("Scuba Backups") }
}

pub fn default_backups() -> Option<PathBuf> {
    documents().map(|d| backups_in(&d))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("scuba-engine-storage-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_backups_folder_of_the_earlier_name_goes_on_being_used() {
        let dir = scratch("backups-name");
        assert_eq!(backups_in(&dir), dir.join("Scuba Backups"));
        std::fs::create_dir_all(dir.join("Scuba Private Backups")).unwrap();
        assert_eq!(backups_in(&dir), dir.join("Scuba Private Backups"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn put(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn game(private: &Path, story: &str) {
        let c = title_dir(private).join("saves").join("0009000000000001").join("00000000-0000-0000-0000-00007952987a");
        put(&c.join("SARC0015~f3ad35e1a05a7da0").join("data"), story);
        put(&c.join("Player~0a1b").join("data"), "profile");
        put(&title_dir(private).join("storage").join("settings").join("settings.xml"), "<s/>");
        put(&title_dir(private).join("settings.ini"), "[f1]");
    }

    fn story(private: &Path) -> String {
        let c = title_dir(private).join("saves").join("0009000000000001").join("00000000-0000-0000-0000-00007952987a");
        std::fs::read_to_string(c.join("SARC0015~f3ad35e1a05a7da0").join("data")).unwrap()
    }

    #[test]
    fn should_name_backups_by_the_date() {
        let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_796_752_945);
        let n = backup_name("", t);
        assert!(n.starts_with("Scuba Saves 2026-12-0"), "{n}");
        assert!(n.ends_with(".zip"));
        assert_eq!(civil(0), (1970, 1, 1, 0, 0, 0));
        assert_eq!(civil(951_782_400), (2000, 2, 29, 0, 0, 0));
        assert!(backup_name("before restore", t).starts_with("Scuba Saves (before restore) "));
    }

    #[test]
    fn should_back_up_and_restore_keeping_the_current_saves() {
        let private = scratch("roundtrip");
        let backups = private.join("backups");
        game(&private, "old story");
        let zip = backup(&private, &backups, "").unwrap().unwrap();
        assert!(zip.is_file());
        // The player goes on playing, then restores the backup.
        game(&private, "new story");
        let auto = restore(&private, &zip, &backups).unwrap().unwrap();
        assert_eq!(story(&private), "old story");
        assert!(auto.is_file(), "the current saves were zipped first");
        // The newer saves are kept aside, never deleted.
        let aside = private.join("launcher").join("restore-previous");
        let kept = std::fs::read_dir(&aside).unwrap().next().unwrap().unwrap().path();
        assert!(kept.join("saves").is_dir() && kept.join("storage").is_dir());
        // The F1 settings are not part of it.
        assert_eq!(std::fs::read_to_string(title_dir(&private).join("settings.ini")).unwrap(), "[f1]");
        // And the automatic backup restores the newer story.
        restore(&private, &auto, &backups).unwrap();
        assert_eq!(story(&private), "new story");
        let _ = std::fs::remove_dir_all(&private);
    }

    #[test]
    fn should_refuse_a_zip_that_is_not_a_backup_and_change_nothing() {
        let private = scratch("refuse");
        game(&private, "mine");
        let bad = private.join("bad.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&bad).unwrap());
        w.start_file("readme.txt", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"hello").unwrap();
        w.finish().unwrap();
        assert!(restore(&private, &bad, &private.join("backups")).is_err());
        assert_eq!(story(&private), "mine");
        assert!(!private.join("backups").exists(), "nothing written before the check");
        let _ = std::fs::remove_dir_all(&private);
    }

    #[test]
    fn should_delete_only_the_known_caches() {
        let private = scratch("caches");
        put(&private.join("scuba-cache").join("pipelines").join("created-pipelines.bin"), "xx");
        put(&private.join("scuba-cache").join("launcher-prepared.json"), "{}");
        game(&private, "s");
        assert!(delete_cache(&private, "data").is_err());
        assert!(delete_cache(&private, "../x").is_err());
        assert_eq!(delete_cache(&private, "engine").unwrap(), 4);
        assert!(!private.join("scuba-cache").exists());
        assert_eq!(delete_cache(&private, "engine").unwrap(), 0);
        // The later engines' cache is another one, wherever the player keeps them.
        let drive = private.join("other drive");
        std::fs::create_dir_all(&drive).unwrap();
        crate::cachesize::choose_cache(&private, Some(&drive)).unwrap();
        put(&drive.join("scuba-cache").join("a.bin"), "xx");
        put(&drive.join("scuba-cache-2").join("a.bin"), "xxx");
        assert_eq!(delete_cache(&private, "engine2").unwrap(), 3);
        assert!(drive.join("scuba-cache").join("a.bin").is_file() && !drive.join("scuba-cache-2").exists());
        assert_eq!(story(&private), "s");
        let _ = std::fs::remove_dir_all(&private);
    }

    #[test]
    fn should_measure_saves_and_caches_only_when_asked() {
        let private = scratch("state");
        game(&private, "abc");
        put(&private.join("scuba-cache").join("dstorage").join("data.bin"), "12345");
        let quick = state(&private, &private.join("b"), false);
        assert!(quick.saves.exists && quick.saves.bytes.is_none());
        let full = state(&private, &private.join("b"), true);
        assert_eq!(full.saves.bytes, Some(3 + 7 + 4));
        assert_eq!(full.caches[0].bytes, Some(5));
        assert_eq!(full.caches[0].parts, vec![("dstorage".to_string(), 5)]);
        assert!(full.settings.exists && full.settings.bytes == Some(4));
        let _ = std::fs::remove_dir_all(&private);
    }
}
