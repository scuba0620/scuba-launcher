//! Optional FSR 4.1.1b INT8. The engine is the only process which loads FSR.
//! The launcher's job is to pin the three files and scope the path to one child.
use crate::{dialect::Dialect, engine::Start, home::Home};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

pub const ENV: &str = "SUSPECT_FSR_PATH";
pub const MODEL: &str = "0dd77d9c78d1ef9bc330cf4697ab3ffe24bc1aa7850e4130263dc922107fbd75";
const FILES: [(&str, &str); 3] = [
    ("fsr-int8", "amd_fidelityfx_upscaler_dx12.dll"),
    ("fsr", "amd_fidelityfx_loader_dx12.dll"),
    ("fsr", "amd_fidelityfx_framegeneration_dx12.dll"),
];

struct Pins<'a> {
    model_size: u64,
    hashes: [&'a str; 3],
}

const OFFICIAL_PAIR_AND_INT8: Pins = Pins {
    model_size: 34_013_696,
    hashes: [
        MODEL,
        "e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb",
        "e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6",
    ],
};

fn plain(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE: u32 = 0x400;
        if meta.file_attributes() & REPARSE != 0 { return false; }
    }
    !meta.is_symlink()
}

fn directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && plain(&m))
}

fn read_only(path: &Path, size: Option<u64>) -> Option<File> {
    let m = fs::symlink_metadata(path).ok()?;
    if !plain(&m) || !m.is_file() || !(1..=256 << 20).contains(&m.len())
        || size.is_some_and(|n| n != m.len())
    {
        return None;
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Hold the installed copy open for reading. Deny writes and deletion
        // until preparation and the game have both exited.
        options.share_mode(1); // FILE_SHARE_READ
    }
    let file = options.open(path).ok()?;
    let actual = file.metadata().ok()?;
    (actual.is_file() && plain(&actual) && actual.len() == m.len()).then_some(file)
}

fn pinned(file: &mut File, expected: &str) -> bool {
    let mut sha = Sha256::new();
    io::copy(file, &mut sha).is_ok() && hex::encode(sha.finalize()) == expected
}

impl Pins<'_> {
    fn source(&self, root: &Path, i: usize) -> Option<File> {
        let (subdir, name) = FILES[i];
        let folder = root.join(subdir);
        if !directory(root) || !directory(&folder) { return None; }
        read_only(&folder.join(name), (i == 0).then_some(self.model_size))
    }

    fn available(&self, root: &Path) -> bool {
        (0..FILES.len()).all(|i| self.source(root, i).is_some_and(|mut f| pinned(&mut f, self.hashes[i])))
    }

    fn stage(&self, home: &Home, root: &Path) -> Option<Session> {
        use std::time::{SystemTime, UNIX_EPOCH};
        let base = home.launcher();
        if !base.is_absolute() || !directory(&home.root) { return None; }
        fs::create_dir_all(&base).ok()?;
        if !directory(&base) { return None; }
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_nanos();
        let folder = base.join(format!("fsr-int8-{}-{nonce}", std::process::id()));
        fs::create_dir(&folder).ok()?;
        let mut session = Session { folder, locks: Vec::new(), created: 0 };
        for (i, &(_, name)) in FILES.iter().enumerate() {
            let mut input = self.source(root, i)?;
            if !directory(&session.folder) { return None; }
            let target = session.folder.join(name);
            let mut output = OpenOptions::new().create_new(true).write(true).open(&target).ok()?;
            session.created += 1;
            io::copy(&mut input, &mut output).ok()?;
            drop(output);
            // Hash the actual copies. Never rely on a previous settings screen check.
            let mut lock = read_only(&target, (i == 0).then_some(self.model_size))?;
            if !pinned(&mut lock, self.hashes[i]) { return None; }
            session.locks.push(lock);
        }
        let count = fs::read_dir(&session.folder).ok()?.count();
        (count == FILES.len()).then_some(session)
    }
}

pub struct Session {
    folder: PathBuf,
    locks: Vec<File>,
    created: usize,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.locks.clear();
        if !directory(&self.folder) { return; }
        for &(_, name) in &FILES[..self.created] {
            let _ = fs::remove_file(self.folder.join(name));
        }
        // Never recursively delete an unknown file or directory.
        let _ = fs::remove_dir(&self.folder);
    }
}

pub fn available(root: &Path) -> bool {
    OFFICIAL_PAIR_AND_INT8.available(root)
}

fn with_pins(home: &Home, plan: &Start, pins: &Pins<'_>) -> (Start, Option<Session>) {
    let mut selected = plan.clone();
    if plan.fsr4xyz && plan.dialect != Dialect::Former {
        if let Some(session) = pins.stage(home, &plan.root) {
            if let Some(path) = session.folder.to_str() {
                selected.env.insert(ENV.into(), path.to_owned());
                return (selected, Some(session));
            }
        }
    }
    selected.fsr4xyz = false;
    // A later engine finds its own `fsr` folder: the variable is only for the other one.
    if plan.dialect != Dialect::Toml {
        selected.env.insert(ENV.into(), plan.root.join("fsr").display().to_string());
    }
    (selected, None)
}

pub fn activate(home: &Home, plan: &Start) -> (Start, Option<Session>) {
    with_pins(home, plan, &OFFICIAL_PAIR_AND_INT8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{engine::prepare_key, home::{Config, scratch::Scratch}};

    fn fixture(home: &Home) -> (Start, [String; 3]) {
        let root = home.versions().join("v1.2.0");
        let hashes = FILES.map(|(folder, name)| {
            fs::create_dir_all(root.join(folder)).unwrap();
            fs::write(root.join(folder).join(name), name).unwrap();
            hex::encode(Sha256::digest(name.as_bytes()))
        });
        fs::write(root.join("fsr").join(FILES[0].1), b"original").unwrap();
        let mut start = Start { root, ..Start::default() };
        start.env.insert(ENV.into(), start.root.join("fsr").display().to_string());
        start.env.insert("SUSPECT_DLSS_PATH".into(), "unchanged".into());
        (start, hashes)
    }

    fn fixture_pins(h: &[String; 3]) -> Pins<'_> {
        Pins { model_size: FILES[0].1.len() as u64, hashes: [&h[0], &h[1], &h[2]] }
    }

    #[test]
    fn opt_in_uses_an_isolated_verified_session_and_its_own_preparation_key() {
        let s = Scratch::new("fsr-int8-opt-in");
        let (mut original, hashes) = fixture(&s.0);
        let pins = fixture_pins(&hashes);
        assert!(pins.available(&original.root));
        assert!(!available(&original.root));
        assert!(!Config::default().fsr4xyz_enabled);
        let (normal, none) = with_pins(&s.0, &original, &pins);
        assert!(none.is_none());
        assert_eq!(normal.env, original.env);
        original.fsr4xyz = true;
        let (active, guard) = with_pins(&s.0, &original, &pins);
        let folder = PathBuf::from(&active.env[ENV]);
        assert!(guard.is_some() && active.fsr4xyz && folder != original.root.join("fsr"));
        assert_ne!(prepare_key(&normal), prepare_key(&active));
        assert_eq!(prepare_key(&original), prepare_key(&active));
        assert_eq!(active.settings, original.settings);
        assert_eq!(active.env["SUSPECT_DLSS_PATH"], "unchanged");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 3);
        for (_, name) in FILES { assert_eq!(fs::read(folder.join(name)).unwrap(), name.as_bytes()); }
        #[cfg(windows)]
        assert!(fs::write(folder.join(FILES[0].1), b"bad").is_err());
        drop(guard);
        assert!(!folder.exists());
        assert_eq!(fs::read(original.root.join("fsr").join(FILES[0].1)).unwrap(), b"original");
    }

    #[test]
    fn changed_or_missing_modules_revert_to_the_original_path_without_partial_files() {
        for (i, (folder, name)) in FILES.iter().enumerate() {
            let s = Scratch::new(&format!("fsr-int8-corrupt-{i}"));
            let (mut plan, hashes) = fixture(&s.0);
            let pins = fixture_pins(&hashes);
            plan.fsr4xyz = true;
            let file = plan.root.join(folder).join(name);
            assert!(pins.available(&plan.root));
            for missing in [false, true] {
                if missing { fs::remove_file(&file).unwrap(); }
                else { fs::write(&file, vec![b'X'; name.len()]).unwrap(); }
                assert!(!pins.available(&plan.root));
                let (active, guard) = with_pins(&s.0, &plan, &pins);
                assert!(guard.is_none() && !active.fsr4xyz);
                assert_eq!(active.env, plan.env);
                assert_eq!(fs::read_dir(s.0.launcher()).unwrap().count(), 0);
            }
        }
    }
}
