//! Same offline installer and compatibility checks for both Windows applications.
//! Inputs are pinned by generate.py. Only specific files from the verified ZIP are embedded.
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    io::Write,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
struct Item {
    name: &'static str,
    bytes: &'static [u8],
    old: &'static str,
    optional: bool,
}
include!("files.rs");

const MARK: &str = "community/VISE-0.9.5.txt";
const PROXY: &str = "xinput1_4.dll";
const PARK: &str = "community/vise.disabled";
const MANIFEST: &str = ".vise-install-manifest.json";
const CORE: &str = "vise_core.dll";
/// The files of VISE 0.9.5 that are not as its author publishes them (vise/suspect.patch: the menu with VIctory
/// Suspect's name and colours, and the keyboard and mouse plugin with a shorter list of the programs it waits in),
/// each with the SHA-256 of the author's, which earlier launchers brought. Whoever has those is taken to ours.
const AS_PUBLISHED: &[(&str, &str)] = &[
    ("plugins/locales/tr.json", "f26c5aa76f4f836be8aaac5981c09c09e890d9f94932d85b3afe2e7ff8ab7d0e"),
    ("plugins/vise-menu.asi", "cb90dbb7a1a1024f2a272a438ee47724c69a8c0bdd02232ac2f0e2aa177065d1"),
    ("plugins/vise-mnk.asi", "b45ef93c2c2754de6541d54e57cf0b695a7512d3fb28c8f06024af8e5818c755"),
    ("scripts/lib/ui_kit.luau", "5ea4133d67aa6427e3c9309983f0eae29a711769ecbb0125c58e7f6a26ee11f6"),
];
fn invalid(name: &str) -> io::Error {
    io::Error::other(format!("VISE conflict: {name}"))
}
fn read(root: &Path, rel: &str) -> io::Result<Option<Vec<u8>>> {
    let mut p = root.to_owned();
    let mut parts = Path::new(rel).iter().peekable();
    while let Some(c) = parts.next() {
        p.push(c);
        let meta = match fs::symlink_metadata(&p) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            m => m?,
        };
        if meta.file_attributes() & 0x400 != 0 || (parts.peek().is_some() && !meta.is_dir()) {
            return Err(invalid(rel));
        }
        if parts.peek().is_none() && (!meta.is_file() || meta.len() > 64 * 1024 * 1024) {
            return Err(invalid(rel));
        }
    }
    fs::read(p).map(Some)
}
fn item(name: &str) -> &'static Item {
    FILES.iter().find(|f| f.name == name).expect("known file")
}
fn matches_file(root: &Path, rel: &str) -> bool {
    read(root, rel).is_ok_and(|b| b.as_deref() == Some(item(rel).bytes))
}
pub fn ready(root: &Path) -> bool {
    [
        MARK,
        PROXY,
        CORE,
        "plugins/vise-luau.asi",
        "plugins/vise-vfs.asi",
        "plugins/vise-menu.asi",
    ]
    .iter()
    .all(|rel| matches_file(root, rel))
        && matches!(read(root, PARK), Ok(None))
        && !is_as_published(root, "plugins/vise-mnk.asi")
}
/// The author's file is there, in place of ours: `install` has it to change.
fn is_as_published(root: &Path, rel: &str) -> bool {
    read(root, rel).is_ok_and(|b| b.is_some_and(|b| b != item(rel).bytes && as_published(rel, &b)))
}
fn sha256(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn from_old(f: &Item, data: &[u8]) -> bool {
    !f.old.is_empty() && sha256(data) == f.old
}
fn as_published(name: &str, data: &[u8]) -> bool {
    AS_PUBLISHED
        .iter()
        .any(|(n, sha)| *n == name && sha256(data) == *sha)
}
pub fn lock(root: &Path) -> io::Result<fs::File> {
    if !root.is_absolute()
        || fs::symlink_metadata(root)?.file_attributes() & 0x400 != 0
        || !fs::symlink_metadata(root.join("victory-suspect.exe"))
            .is_ok_and(|m| m.is_file() && m.file_attributes() & 0x400 == 0)
    {
        return Err(invalid("engine"));
    }
    let path = root.join(".suspect-vise.lock");
    if let Ok(m) = fs::symlink_metadata(&path) {
        if !m.is_file() || m.file_attributes() & 0x400 != 0 {
            return Err(invalid("lock"));
        }
    }
    let f = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    f.try_lock().map_err(|_| io::Error::other("VISE is busy"))?;
    Ok(f)
}
pub fn install(root: &Path) -> io::Result<()> {
    let _lock = lock(root)?;
    apply(root, None)
}

fn apply(root: &Path, fail_at: Option<usize>) -> io::Result<()> {
    if root.join("vise").try_exists()? || root.join("xinput1_4.dll.off").try_exists()? {
        return Err(invalid("other loader"));
    }
    let old = read(root, CORE)?.is_some_and(|b| from_old(item(CORE), &b));
    let mut changes: Vec<(&str, Option<Vec<u8>>, Option<&[u8]>)> = vec![];
    if let Some(m) = read(root, MANIFEST)? {
        let json: serde_json::Value =
            serde_json::from_slice(m.strip_prefix(&[239, 187, 191]).unwrap_or(&m))
                .map_err(|_| invalid(MANIFEST))?;
        let bundle = json["bundle_name"].as_str().unwrap_or_default();
        if old && bundle == "VISE-Runner-Bundle-0.9.0-windows-x64" {
            if json["backed_up_existing_xinput"] == true
                || json["backed_up_existing_vicehook"] == true
            {
                return Err(invalid(MANIFEST));
            }
            changes.push((MANIFEST, Some(m), None));
        } else if bundle != "VISE-Runner-Bundle-0.9.5-windows-x64" {
            return Err(invalid(MANIFEST));
        }
    }
    if let Some(b) = read(root, PARK)? {
        if b != item(PROXY).bytes || read(root, PROXY)?.is_some() || !matches_file(root, MARK) {
            return Err(invalid(PARK));
        }
        changes.push((PARK, Some(b), None));
    }
    for f in FILES {
        let existing = read(root, f.name)?;
        if let Some(ref b) = existing {
            // Preserve all user settings, even if the old installer generated the INI.
            if f.name == "vise.ini" || b == f.bytes {
                continue;
            }
            if !(old && from_old(f, b)) && !as_published(f.name, b) {
                return Err(invalid(f.name));
            }
        } else if f.optional {
            continue;
        }
        changes.push((f.name, existing, Some(f.bytes)));
    }
    if changes.is_empty() {
        return Ok(());
    }
    // Backups stay outside plugins, scripts and mods. None of the paths come from a manifest.
    let parent = root.join("community");
    fs::create_dir_all(&parent)?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let backup = parent.join(format!("backup-before-095-{nonce}"));
    fs::create_dir(&backup)?;
    let mut applied = Vec::<(PathBuf, Option<PathBuf>, bool)>::new();
    let result = (|| -> io::Result<()> {
        let mut log = fs::File::create_new(backup.join("changes.txt"))?;
        for (name, prev, new) in &changes {
            writeln!(
                log,
                "{} {}",
                if prev.is_none() {
                    "new"
                } else if new.is_none() {
                    "parked"
                } else {
                    "replaced"
                },
                name
            )?;
        }
        log.sync_all()?;
        for (i, (name, prev, new)) in changes.iter().enumerate() {
            if fail_at == Some(i) {
                return Err(invalid("test rollback"));
            }
            if &read(root, name)? != prev {
                return Err(invalid(name));
            }
            let dst = root.join(name);
            fs::create_dir_all(dst.parent().unwrap())?;
            let saved = if prev.is_some() {
                let path = backup.join(name);
                fs::create_dir_all(path.parent().unwrap())?;
                fs::rename(&dst, &path)?;
                Some(path)
            } else {
                None
            };
            applied.push((dst.clone(), saved, false));
            if let Some(bytes) = new {
                let mut file = fs::File::create_new(&dst)?;
                applied.last_mut().unwrap().2 = true;
                file.write_all(bytes)?;
                file.sync_all()?;
            }
        }
        if !ready(root) {
            return Err(invalid("verification"));
        }
        Ok(())
    })();
    if let Err(e) = result {
        let mut failed = false;
        for (dst, saved, created) in applied.into_iter().rev() {
            if created && fs::remove_file(&dst).is_err() {
                failed = true;
                continue;
            }
            if let Some(s) = saved {
                if dst.exists() || fs::rename(s, dst).is_err() {
                    failed = true
                }
            }
        }
        if failed {
            return Err(io::Error::other(
                "Restore VISE from community/backup-before-095",
            ));
        }
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "vise095-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&p).unwrap();
        fs::write(p.join("victory-suspect.exe"), "test").unwrap();
        p
    }
    #[test]
    fn clean_reuse_resume_and_lock() {
        let p = fixture();
        let guard = lock(&p).unwrap();
        assert!(install(&p).is_err());
        drop(guard);
        install(&p).unwrap();
        assert!(ready(&p));
        fs::write(p.join("vise.ini"), "my settings").unwrap();
        install(&p).unwrap();
        fs::rename(p.join(PROXY), p.join(PARK)).unwrap();
        assert!(!ready(&p));
        install(&p).unwrap();
        assert!(ready(&p));
        assert_eq!(fs::read(p.join("vise.ini")).unwrap(), b"my settings");
        fs::remove_dir_all(p).unwrap();
    }
    /// The changed files are named by the installer's own list, and their hashes are not those of ours.
    #[test]
    fn the_menu_as_its_author_publishes_it_is_taken_to_ours() {
        for (name, sha) in AS_PUBLISHED {
            assert_ne!(
                sha256(item(name).bytes),
                *sha,
                "{name} is as published: it does not belong in the list"
            );
        }
        let p = fixture();
        install(&p).unwrap();
        // The keyboard and mouse plugin is only changed where it already is, and a player's own is left alone.
        let mnk = p.join("plugins/vise-mnk.asi");
        assert!(!mnk.exists());
        fs::write(&mnk, "somebody's").unwrap();
        assert!(ready(&p) && install(&p).is_err());
        assert_eq!(fs::read(&mnk).unwrap(), b"somebody's");
        fs::write(&mnk, item("plugins/vise-mnk.asi").bytes).unwrap();
        assert!(ready(&p));
        install(&p).unwrap();
        // The author's file itself is not in the repository any more: another one in its place stays a conflict.
        fs::write(p.join("plugins/vise-menu.asi"), "somebody's").unwrap();
        assert!(!ready(&p));
        assert!(install(&p).is_err());
        assert_eq!(
            fs::read(p.join("plugins/vise-menu.asi")).unwrap(),
            b"somebody's"
        );
        assert!(!as_published("plugins/vise-menu.asi", b"somebody's"));
        fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn preserve_unknown_and_rollback() {
        let p = fixture();
        fs::write(p.join(PROXY), "other").unwrap();
        assert!(install(&p).is_err());
        assert!(!p.join(CORE).exists());
        assert_eq!(fs::read(p.join(PROXY)).unwrap(), b"other");
        fs::remove_file(p.join(PROXY)).unwrap();
        assert!(apply(&p, Some(12)).is_err());
        assert!(FILES.iter().all(|f| !p.join(f.name).exists()));
        fs::remove_dir_all(p).unwrap();
    }
}
