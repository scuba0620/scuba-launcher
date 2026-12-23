// Side-by-side component updates. The webview supplies only a release tag,
// never a download address, launch command or executable path.
use super::{dialect, engine, home, nvfiles, selfupdate, update, Answer, Config, Home, VERSION};
use std::path::Path;
use std::time::Duration;

pub(super) fn idle() -> Answer<()> {
    if !engine::running_game().is_empty() { return Err("running".into()); }
    Ok(())
}

// The game and preparation share the same reservation. A second launcher
// process must not touch the same pending download, settings or backup.
pub(super) fn reserve(home: &Home) -> Answer<(engine::Busy, std::fs::File)> {
    use std::os::windows::fs::OpenOptionsExt;
    let guard = engine::Busy::take()?;
    idle()?;
    std::fs::create_dir_all(home.launcher()).map_err(|e| e.to_string())?;
    let file = std::fs::OpenOptions::new().create(true).write(true).truncate(false)
        .share_mode(0).open(home.launcher().join("component-update.lock"))
        .map_err(|e| if e.kind() == std::io::ErrorKind::PermissionDenied || e.raw_os_error() == Some(32) {
            "busy".to_string()
        } else { e.to_string() })?;
    Ok((guard, file))
}

pub(super) fn offer_pinned(release: &update::Release, installed: &[engine::Installed]) -> bool {
    !installed.iter().any(|i| {
        // Different versions may contain the same executable but newer assets.
        i.tag.eq_ignore_ascii_case(&release.tag)
            || engine::version_key(&i.version) >= engine::version_key(&release.version)
            || dialect::of(i) == dialect::Dialect::Toml && !dialect::later(&release.version)
    })
}

pub(super) fn checked_manifest(home: &Home) -> Answer<update::Manifest> {
    let m = super::held(&super::MANIFEST).clone().ok_or("no_release")?;
    update::current(home, &m, &Config::load(home).channel)?;
    Ok(m)
}

pub(super) fn matching_install(home: &Home, release: &update::Release) -> Answer<Option<engine::Installed>> {
    let Some(i) = engine::installed(home).into_iter().find(|i| i.tag.eq_ignore_ascii_case(&release.tag))
        else { return Ok(None) };
    let exe = home.versions().join(&i.tag).join(home::ENGINE_EXE);
    if !update::sha256_file(&exe)?.eq_ignore_ascii_case(&release.exe_sha256) {
        return Err("version_there".into());
    }
    if !update::runtime_installed(release, &home.versions().join(&i.tag)) {
        return Err("download_wrong".into());
    }
    Ok(Some(i))
}

pub(super) fn check_install(home: &Home, i: &engine::Installed) -> Answer<()> {
    let path = home.versions().join(&i.tag);
    if !engine::missing(&path).is_empty() {
        return Err("engine_missing".into());
    }
    // Only the pinned NVIDIA runtime and optional model are imported. The
    // normal importer checks both byte length and SHA-256 for each source.
    nvfiles::share(home, &path);
    Ok(())
}

pub(super) fn select_and_restart(
    home: &Home,
    previous: &str,
    tag: &str,
    restart: impl FnOnce() -> Answer<()>,
) -> Answer<()> {
    super::select_in(home, tag)?;
    if let Err(why) = restart() {
        let mut cfg = Config::load(home);
        if cfg.selected == tag {
            cfg.selected = previous.into();
            cfg.save(home).map_err(|e| format!("{why}. Could not restore the previous selection ({e})."))?;
        }
        return Err(why);
    }
    Ok(())
}

pub(super) fn restart_same(home: &Home) -> Answer<()> {
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    selfupdate::watch_ready(&home.launcher(), VERSION, Duration::from_secs(30),
        || std::process::Command::new(program).spawn())
}

/// A program in `dir` with its version and SHA-256 beside it (`update.json`, by `scripts/release.ps1`): a release whose
/// address is the file.
pub(super) fn waiting_in(dir: &Path) -> Option<update::Release> {
    let mut r: update::Release = serde_json::from_slice(&std::fs::read(dir.join("update.json")).ok()?).ok()?;
    let file = dir.join("Scuba-Private-Launcher.exe");
    if std::fs::metadata(&file).ok()?.len() != r.size {
        return None;
    }
    r.url = file.display().to_string();
    Some(r)
}

pub(super) fn replace_launcher(home: &Home, r: &update::Release, file: &Path) -> Answer<()> {
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let new = selfupdate::new_of(&program);
    // Left by an update that was cut: with it there, none after it would ever go on.
    let _ = std::fs::remove_file(&new);
    let mut source = std::fs::File::open(file).map_err(|e| e.to_string())?;
    let mut target = std::fs::OpenOptions::new().write(true).create_new(true)
        .open(&new).map_err(|e| e.to_string())?;
    let copy = std::io::copy(&mut source, &mut target)
        .and_then(|n| target.sync_all().map(|()| n)).map_err(|e| e.to_string());
    drop(target);
    drop(source);
    let staged = (|| {
        if copy? != r.size || !update::sha256_file(&new)?.eq_ignore_ascii_case(&r.sha256) {
            return Err("download_wrong".into());
        }
        idle()?;
        selfupdate::swap(&program, &new)
    })();
    if let Err(e) = staged {
        let _ = std::fs::remove_file(new);
        return Err(e);
    }
    let _ = std::fs::remove_file(file);
    selfupdate::start_and_watch(&program, &home.launcher(), &r.version, Duration::from_secs(30),
        || std::process::Command::new(&program).spawn())
}

#[cfg(test)]
mod tests {
    use super::*;
    use home::scratch::Scratch;

    fn stub(home: &Home, tag: &str) {
        let dir = home.versions().join(tag);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(home::ENGINE_EXE), tag).unwrap();
    }

    #[test]
    fn a_program_in_the_update_folder_counts_when_it_is_whole() {
        let s = Scratch::new("component-waiting");
        let dir = s.0.root.join("Update");
        assert!(waiting_in(&dir).is_none());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("update.json"), r#"{"version":"9.0.0","tag":"v9.0.0","url":"","size":3,"sha256":"x"}"#).unwrap();
        assert!(waiting_in(&dir).is_none());
        std::fs::write(dir.join("Scuba-Private-Launcher.exe"), "ab").unwrap();
        assert!(waiting_in(&dir).is_none(), "still being copied");
        std::fs::write(dir.join("Scuba-Private-Launcher.exe"), "abc").unwrap();
        assert_eq!(waiting_in(&dir).unwrap().version, "9.0.0");
    }

    #[test]
    fn embedded_engine_does_not_depend_on_the_menu_and_never_downgrades() {
        let r = update::Release { version: "1.1.0".into(), tag: "v1.1.0".into(),
            exe_sha256: "ab".repeat(32), ..Default::default() };
        assert!(offer_pinned(&r, &[]));
        for v in ["1.1.0", "1.2.0-beta", "1.2.0"] {
            let i = engine::Installed { tag: format!("v{v}"), version: v.into(), ..Default::default() };
            assert!(!offer_pinned(&r, &[i]));
        }
    }

    #[test]
    fn stable_with_new_assets_can_replace_a_beta_with_the_same_program() {
        let r = update::Release { version: "1.2.0".into(), tag: "v1.2.0".into(),
            exe_sha256: "ab".repeat(32), ..Default::default() };
        let old = engine::Installed { tag: "v1.2.0-beta.9".into(), version: "1.2.0-beta.9".into(),
            exe_sha256: r.exe_sha256.clone(), ..Default::default() };
        assert!(offer_pinned(&r, &[old]));
    }

    #[test]
    fn already_installed_checks_the_actual_executable() {
        let s = Scratch::new("component-resume");
        let mut r = update::Release { tag: "v1.2.0".into(), ..Default::default() };
        assert!(matching_install(&s.0, &r).unwrap().is_none());
        stub(&s.0, &r.tag);
        r.exe_sha256 = update::sha256_file(&s.0.versions().join(&r.tag).join(home::ENGINE_EXE)).unwrap();
        assert!(matching_install(&s.0, &r).unwrap().is_some());
        r.exe_sha256 = "11".repeat(32);
        assert_eq!(matching_install(&s.0, &r).unwrap_err(), "version_there");
    }

    #[test]
    fn engine_restart_keeps_settings_and_restores_selection_on_failure() {
        let s = Scratch::new("component-select");
        stub(&s.0, "v1.1.0");
        stub(&s.0, "v1.2.0");
        let mut cfg = Config::load(&s.0);
        cfg.lang = "es".into();
        cfg.selected = "v1.1.0".into();
        cfg.later.insert("fixture".into(), serde_json::json!([1, 2, 3]));
        cfg.save(&s.0).unwrap();
        let initial = Config::load(&s.0);
        let after = || Config::load(&s.0);
        let failed = select_and_restart(&s.0, "v1.1.0", "v1.2.0", || {
            assert_eq!(after().selected, "v1.2.0");
            Err("simulated failure".into())
        });
        assert!(failed.is_err());
        assert_eq!(after(), initial);
        select_and_restart(&s.0, "v1.1.0", "v1.2.0", || Ok(())).unwrap();
        assert_eq!(after(), Config { selected: "v1.2.0".into(), ..initial });
        assert_eq!(engine::installed(&s.0).len(), 2);
    }
}
