//! Install the signed engine and the independently pinned runtime in a staging
//! directory. Never load a DLL to inspect it.
use super::*;
use std::fs;
use std::io::Read;

const FILES: [&str; 5] = [
    "D3D12/D3D12Core.dll",
    "SDL3.dll",
    "fsr/amd_fidelityfx_loader_dx12.dll",
    "fsr/amd_fidelityfx_upscaler_dx12.dll",
    "fsr/amd_fidelityfx_framegeneration_dx12.dll",
];
const MAX_DLL: u64 = 256 << 20;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Runtime {
    pub url: String,
    pub size: u64,
    pub sha256: String,
    pub files: BTreeMap<String, String>,
}

impl Runtime {
    pub(super) fn valid(&self, r: &Release, base: &str) -> bool {
        if self.files.len() != FILES.len()
            || !FILES.iter().all(|f| self.files.get(*f).is_some_and(|s| hex64(s)))
            || !hex64(&self.sha256)
            || self.sha256.eq_ignore_ascii_case(&r.sha256)
            || !(1..=DOWNLOAD_MOST).contains(&self.size)
            || !own_address(&self.url, base)
        {
            return false;
        }
        let Some((tag, file)) = self.url[base.len()..].split_once('/') else { return false };
        if !engine::tag_ok(tag) || tag.ends_with('.') || file.contains('/') {
            return false;
        }
        let version = r.version.strip_prefix('v').unwrap_or(&r.version);
        file == format!("VIctory-Suspect-Runtime-{version}.zip")
            || file == format!("VIctory-Suspect-Runtime-{}.zip", self.sha256[..16].to_ascii_lowercase())
    }

    fn verifies(&self, dir: &Path) -> bool {
        real_directory(dir)
            && real_directory(&dir.join("D3D12"))
            && real_directory(&dir.join("fsr"))
            && FILES.iter().all(|name| {
                let file = dir.join(name);
                self.files.get(*name).is_some_and(|pin| {
                    fs::symlink_metadata(&file).is_ok_and(|m| ordinary(&m) && m.is_file() && (1..=MAX_DLL).contains(&m.len()))
                        && sha256_file(&file).is_ok_and(|hash| hash.eq_ignore_ascii_case(pin))
                })
            })
    }

    // Only installed engines are candidates. Never scan arbitrary user folders.
    fn local(&self, home: &Home) -> Option<PathBuf> {
        engine::installed(home).into_iter().map(|i| home.versions().join(i.tag))
            .find(|dir| self.verifies(dir))
    }
}

fn ordinary(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE: u32 = 0x400;
        if meta.file_attributes() & REPARSE != 0 { return false; }
    }
    !meta.is_symlink()
}

fn real_directory(dir: &Path) -> bool {
    fs::symlink_metadata(dir).is_ok_and(|m| ordinary(&m) && m.is_dir())
}

fn verified(path: &Path, size: u64, hash: &str) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| ordinary(&m) && m.is_file() && m.len() == size)
        && sha256_file(path).is_ok_and(|v| v.eq_ignore_ascii_case(hash))
}

pub(crate) fn runtime_bytes(home: &Home, release: &Release) -> u64 {
    let Some(rt) = &release.runtime else { return 0 };
    let cached = home.downloads().join(format!("{}.bin", rt.sha256.to_ascii_lowercase()));
    if rt.local(home).is_some() || verified(&cached, rt.size, &rt.sha256) { 0 } else { rt.size }
}

pub(crate) fn runtime_installed(r: &Release, dir: &Path) -> bool {
    r.runtime.as_ref().is_none_or(|rt| rt.verifies(dir))
}

enum Source {
    Local(PathBuf),
    Archive(PathBuf),
}

pub(crate) struct Package {
    engine: PathBuf,
    runtime: Option<Source>,
}

impl Package {
    pub(crate) fn cleanup(self) {
        let _ = fs::remove_file(self.engine);
        if let Some(Source::Archive(zip)) = self.runtime {
            let _ = fs::remove_file(zip);
        }
    }
}

/// The engine package in `dir`, where a player who got launcher and engine in one folder has
/// it: under its name in the release, and only the very file the release names (size and
/// SHA-256). A copy of it takes the download's place; the player's file stays.
fn take_beside(home: &Home, dir: &Path, r: &Release) -> Option<PathBuf> {
    let file = dir.join(r.url.rsplit('/').next()?);
    let done = home.downloads().join(format!("{}.bin", r.sha256.to_ascii_lowercase()));
    if verified(&done, r.size, &r.sha256) { return Some(done); }
    if !verified(&file, r.size, &r.sha256) { return None; }
    fs::create_dir_all(home.downloads()).ok()?;
    let part = done.with_extension("beside");
    let copied = fs::copy(&file, &part).and_then(|_| fs::rename(&part, &done));
    if copied.is_err() { let _ = fs::remove_file(&part); }
    copied.ok().map(|()| done)
}

/// GitHub's "not found" for an engine: the launcher may be out before its release is.
fn unpublished(e: String) -> String {
    if e == "server:404" { "engine_unpublished".into() } else { e }
}

pub(crate) async fn engine_package(
    home: &Home, r: &Release, say: &(dyn Fn(u64, u64) + Sync),
) -> Result<Package, String> {
    if !release_address(r, RELEASES, true) {
        return Err("manifest_wrong".into());
    }
    CANCEL.store(false, Ordering::SeqCst);
    // (what it leaves in the downloads folder, `download_blob` finds there and checks again)
    let (h, release) = (home.clone(), r.clone());
    tokio::task::spawn_blocking(move || {
        let here = std::env::current_exe().ok()?.parent()?.to_path_buf();
        take_beside(&h, &here, &release)
    }).await.map_err(|e| e.to_string())?;
    let local = if let Some(rt) = r.runtime.clone() {
        let h = home.clone();
        tokio::task::spawn_blocking(move || rt.local(&h)).await.map_err(|e| e.to_string())?
    } else { None };
    let need = r.runtime.as_ref().filter(|_| local.is_none());
    let total = r.size + need.map_or(0, |rt| rt.size);
    let engine = download_blob(home, r, &|done, _| say(done, total)).await.map_err(unpublished)?;
    let runtime = if let Some(rt) = need {
        let runtime = Release {
            url: rt.url.clone(), size: rt.size, sha256: rt.sha256.clone(), ..Default::default()
        };
        let zip = download_blob(home, &runtime, &|done, _| say(r.size + done, total)).await?;
        Some(Source::Archive(zip))
    } else {
        local.map(Source::Local)
    };
    if CANCEL.swap(false, Ordering::SeqCst) { return Err("cancelled".into()); }
    Ok(Package { engine, runtime })
}

fn copy_dll(input: impl Read, dir: &Path, name: &str) -> Result<(), String> {
    let path = dir.join(name);
    let parent = path.parent().ok_or("download_wrong")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    if !real_directory(parent) { return Err("download_wrong".into()); }
    let mut out = fs::OpenOptions::new().create_new(true).write(true).open(path).map_err(|e| e.to_string())?;
    let n = std::io::copy(&mut input.take(MAX_DLL + 1), &mut out).map_err(|e| e.to_string())?;
    if !(1..=MAX_DLL).contains(&n) { return Err("download_wrong".into()); }
    out.sync_all().map_err(|e| e.to_string())
}

fn complete(dir: &Path, source: &Source, rt: &Runtime) -> Result<(), String> {
    match source {
        Source::Local(from) => {
            for name in FILES {
                let input = fs::File::open(from.join(name)).map_err(|e| e.to_string())?;
                copy_dll(input, dir, name)?;
            }
        }
        Source::Archive(path) => {
            if !verified(path, rt.size, &rt.sha256) { return Err("download_wrong".into()); }
            let mut z = zip::ZipArchive::new(fs::File::open(path).map_err(|e| e.to_string())?)
                .map_err(|_| "bad_zip")?;
            if z.len() > FILES.len() + 2 { return Err("download_wrong".into()); }
            let mut found = [false; FILES.len()];
            for i in 0..z.len() {
                let entry = z.by_index(i).map_err(|_| "bad_zip")?;
                if entry.is_symlink() { return Err("bad_zip".into()); }
                if entry.is_dir() && matches!(entry.name(), "D3D12/" | "fsr/") { continue; }
                let index = FILES.iter().position(|&n| n == entry.name()).ok_or("download_wrong")?;
                if found[index] || !(1..=MAX_DLL).contains(&entry.size()) { return Err("download_wrong".into()); }
                found[index] = true;
                copy_dll(entry, dir, FILES[index])?;
            }
            if found.contains(&false) { return Err("engine_missing".into()); }
        }
    }
    // Verify the actual staged copies, including those from a previous installation.
    if !rt.verifies(dir) { return Err("download_wrong".into()); }
    Ok(())
}

pub(crate) fn install_package(home: &Home, package: &Package, r: &Release, source: &str) -> Result<Installed, String> {
    if !engine::tag_ok(&r.tag) || !verified(&package.engine, r.size, &r.sha256) {
        return Err("download_wrong".into());
    }
    let Some(rt) = r.runtime.as_ref() else {
        return install_engine(home, &package.engine, &r.tag, &r.version, &r.exe_sha256, source);
    };
    let runtime = package.runtime.as_ref().ok_or("engine_missing")?;
    let versions = home.versions();
    let dir = versions.join(&r.tag);
    if dir.try_exists().map_err(|e| e.to_string())? { return Err("version_there".into()); }
    fs::create_dir_all(&versions).map_err(|e| e.to_string())?;
    let stage = versions.join(format!(".component-{}-{}", std::process::id(), home::now()));
    fs::create_dir(&stage).map_err(|e| e.to_string())?;
    let result: Result<Installed, String> = (|| {
        unpack(&package.engine, &stage)?;
        complete(&stage, runtime, rt)?;
        let mut i = finish_install(&stage, &r.tag, &r.version, &r.exe_sha256, source)?;
        i.missing = engine::missing(&stage);
        if !i.missing.is_empty() { return Err("engine_missing".into()); }
        fs::rename(&stage, &dir).map_err(|e| e.to_string())?;
        Ok(i)
    })();
    if result.is_err() { let _ = fs::remove_dir_all(&stage); }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;
    use std::io::{Cursor, Write};

    fn hash(bytes: &[u8]) -> String {
        hex::encode(Sha256::digest(bytes))
    }

    fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in entries {
            writer.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    fn fixture(home: &Home) -> (Release, Package) {
        let core = zip_of(&[
            (ENGINE_EXE, b"engine"),
            ("shader-replace/fixture", b"shader"),
            ("vcruntime140.dll", b"test"),
            ("vcruntime140_1.dll", b"test"),
            ("msvcp140.dll", b"test"),
            ("LICENSE", b"license"),
        ]);
        let entries = FILES.map(|name| (name, name.as_bytes()));
        let libs = zip_of(&entries);
        let rt = Runtime {
            url: format!("{RELEASES}v1.2.0/VIctory-Suspect-Runtime-1.2.0.zip"),
            size: libs.len() as u64,
            sha256: hash(&libs),
            files: entries.iter().map(|(n,v)| (n.to_string(), hash(v))).collect(),
        };
        let r = Release {
            tag: "v1.2.0".into(),
            version: "1.2.0".into(),
            url: format!("{RELEASES}v1.2.0/VIctory-Suspect-Engine-1.2.0.zip"),
            size: core.len() as u64, sha256: hash(&core), exe_sha256: hash(b"engine"),
            runtime: Some(rt), ..Default::default()
        };
        let engine = home.root.join("core.zip");
        let archive = home.root.join("runtime.zip");
        fs::write(&engine, core).unwrap();
        fs::write(&archive, libs).unwrap();
        (r, Package { engine, runtime: Some(Source::Archive(archive)) })
    }

    #[test]
    fn the_package_beside_the_launcher_takes_the_downloads_place_and_stays() {
        let s = Scratch::new("beside");
        let h = &s.0;
        let (r, package) = fixture(h);
        let here = h.root.join("from-the-zip");
        fs::create_dir_all(&here).unwrap();
        assert_eq!(take_beside(h, &here, &r), None);
        // Another file under that name is not used.
        let file = here.join("VIctory-Suspect-Engine-1.2.0.zip");
        fs::write(&file, vec![0; r.size as usize]).unwrap();
        assert_eq!(take_beside(h, &here, &r), None);
        assert!(!h.downloads().join(format!("{}.bin", r.sha256)).exists());
        fs::copy(&package.engine, &file).unwrap();
        let done = take_beside(h, &here, &r).unwrap();
        assert_eq!(done, h.downloads().join(format!("{}.bin", r.sha256)));
        assert!(verified(&done, r.size, &r.sha256));
        assert!(file.is_file());
        // Installed and cleaned up: the player's file is still there.
        let runtime = package.runtime;
        let package = Package { engine: done.clone(), runtime };
        install_package(h, &package, &r, "official").unwrap();
        package.cleanup();
        assert!(!done.exists() && file.is_file());
    }

    #[test]
    fn an_engine_that_is_not_on_github_yet_says_so() {
        assert_eq!(unpublished("server:404".into()), "engine_unpublished");
        for other in ["server:500", "offline", "cancelled"] { assert_eq!(unpublished(other.into()), other); }
    }

    #[test]
    fn only_exactly_the_five_pinned_libraries_are_allowed() {
        let s = Scratch::new("compact-allowlist");
        let (r, _) = fixture(&s.0);
        assert!(release_address(&r, RELEASES, true));
        for change in 0..5 {
            let mut bad = r.clone();
            let rt = bad.runtime.as_mut().unwrap();
            match change {
                0 => { rt.files.remove(FILES[0]); }
                1 => { rt.files.insert("../unsafe.dll".into(), hash(b"bad")); }
                2 => { rt.files.insert(FILES[1].into(), "wrong".into()); }
                3 => { rt.url = "https://example.invalid/runtime.zip".into(); }
                _ => { rt.url = r.url.clone(); }
            }
            assert!(!release_address(&bad, RELEASES, true));
        }
    }

    #[test]
    fn fresh_then_reused_runtime_keeps_the_old_version_independent() {
        let s = Scratch::new("compact-reuse");
        let h = &s.0;
        let (mut r, mut package) = fixture(h);
        let bytes = r.runtime.as_ref().unwrap().size;
        assert_eq!(runtime_bytes(h, &r), bytes);
        install_package(h, &package, &r, "official").unwrap();
        let original = h.versions().join(&r.tag);
        assert!(runtime_installed(&r, &original));
        assert_eq!(fs::read(original.join("LICENSE")).unwrap(), b"license");
        assert_eq!(runtime_bytes(h, &r), 0);
        r.tag = "v1.2.1".into();
        package.runtime = Some(Source::Local(original.clone()));
        install_package(h, &package, &r, "official").unwrap();
        let second = h.versions().join(&r.tag);
        fs::write(second.join(FILES[2]), b"changed").unwrap();
        assert!(runtime_installed(&r, &original));
        assert!(!runtime_installed(&r, &second));
        assert!(crate::component::matching_install(h, &r).is_err());
        assert!(install_package(h, &package, &r, "official").is_err());
        assert_eq!(fs::read(second.join(FILES[2])).unwrap(), b"changed");
        // A DLL changed between the lookup and the copy. Never activate it.
        fs::write(original.join(FILES[3]), b"changed").unwrap();
        assert_eq!(runtime_bytes(h, &r), bytes);
        r.tag = "v1.2.2".into();
        assert!(install_package(h, &package, &r, "official").is_err());
        assert_eq!(fs::read_dir(h.versions()).unwrap().count(), 2);
    }

    #[test]
    fn activation_requires_a_valid_runtime_and_engine() {
        for case in 0..5 {
            let s = Scratch::new(&format!("compact-reject-{case}"));
            let (mut r, package) = fixture(&s.0);
            let rt = r.runtime.as_mut().unwrap();
            let Some(Source::Archive(path)) = &package.runtime else { panic!() };
            match case {
                0 => { rt.files.insert(FILES[1].into(), hash(b"wrong")); }
                1 => { rt.sha256 = hash(b"wrong"); }
                2 => { r.exe_sha256 = hash(b"wrong"); }
                3 => { r.sha256 = hash(b"wrong"); }
                _ => {
                    let mut entries = FILES.map(|name| (name, name.as_bytes())).to_vec();
                    entries.push(("../unsafe.dll", b"bad"));
                    let libs = zip_of(&entries);
                    rt.sha256 = hash(&libs);
                    rt.size = libs.len() as u64;
                    fs::write(path, libs).unwrap();
                }
            }
            assert!(install_package(&s.0, &package, &r, "official").is_err());
            assert!(!s.0.versions().exists() || fs::read_dir(s.0.versions()).unwrap().count() == 0);
        }
    }

    fn compare_full(full: &Path, installed: &Path) -> usize {
        let mut zip = zip::ZipArchive::new(fs::File::open(full).unwrap()).unwrap();
        let mut checked = 0;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).unwrap();
            if entry.is_dir() { continue; }
            let target = installed.join(entry.enclosed_name().unwrap());
            assert!(target.is_file(), "missing item {i} from full build");
            let mut digest = Sha256::new();
            std::io::copy(&mut entry, &mut digest).unwrap();
            let got = sha256_file(&target).unwrap();
            assert!(got == hex::encode(digest.finalize()), "different item {i} from full build");
            checked += 1;
        }
        assert!(checked > FILES.len());
        checked
    }

    #[test]
    #[ignore = "Requires VS_TEST_PACKAGE_DIR and VS_TEST_FULL_ZIP, runs entirely offline"]
    fn signed_release_from_cache() {
        let channel = PathBuf::from(std::env::var_os("VS_TEST_PACKAGE_DIR").unwrap());
        let full = PathBuf::from(std::env::var_os("VS_TEST_FULL_ZIP").unwrap());
        let m = verify(
            &fs::read(channel.join("stable.json")).unwrap(),
            &fs::read_to_string(channel.join("stable.json.sig")).unwrap(),
            &keys(KEYS), "stable", home::now(), 0, RELEASES
        ).unwrap();
        let release = m.engines.first().unwrap();
        let embedded = own_engine().expect("signed engine bootstrap");
        assert_eq!(release.tag, "v1.2.0");
        assert!(embedded.tag == release.tag && embedded.url == release.url
            && embedded.version == release.version && embedded.size == release.size
            && embedded.sha256 == release.sha256 && embedded.exe_sha256 == release.exe_sha256
            && embedded.runtime == release.runtime);
        let rt = release.runtime.as_ref().unwrap();
        let s = Scratch::new("compact-real-offline");
        let h = &s.0;
        fs::create_dir_all(h.downloads()).unwrap();
        let seed = |url: &str, size: u64, pin: &str| {
            let path = h.downloads().join(format!("{}.bin", pin.to_ascii_lowercase()));
            fs::copy(channel.join(url.rsplit('/').next().unwrap()), &path).unwrap();
            assert!(verified(&path, size, pin));
        };
        let installed = h.versions().join(&release.tag);
        let previous = h.versions().join("v0.0.1-test");
        for reuse in [false, true] {
            seed(&release.url, release.size, &release.sha256);
            if reuse {
                fs::rename(&installed, &previous).unwrap();
                assert_eq!(runtime_bytes(h, release), 0);
            } else {
                assert_eq!(runtime_bytes(h, release), rt.size);
                seed(&rt.url, rt.size, &rt.sha256);
                assert_eq!(runtime_bytes(h, release), 0);
            }
            let p = tauri::async_runtime::block_on(engine_package(h, release, &|_, _| {})).unwrap();
            assert_eq!(matches!(&p.runtime, Some(Source::Local(_))), reuse);
            install_package(h, &p, release, "official").unwrap();
            p.cleanup();
            assert!(runtime_installed(release, &installed));
            assert!(crate::fsr4xyz::available(&installed));
            let plan = engine::Start { root: installed.clone(), fsr4xyz: true, ..Default::default() };
            let (active, session) = crate::fsr4xyz::activate(h, &plan);
            assert!(session.is_some() && active.fsr4xyz);
            let dir = PathBuf::from(&active.env[crate::fsr4xyz::ENV]);
            assert!(dir.is_dir() && dir != installed.join("fsr"));
            drop(session);
            assert!(!dir.exists());
            assert_eq!(fs::read_dir(h.downloads()).unwrap().count(), 0);
            let count = compare_full(&full, &installed);
            if reuse { assert!(runtime_installed(release, &previous)); }
            println!("reuse={reuse} files={count} engine={} runtime={}", release.size, if reuse { 0 } else { rt.size });
        }
    }
}
