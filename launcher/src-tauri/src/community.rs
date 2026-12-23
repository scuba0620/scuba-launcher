//! Optional, user-installed mods in the selected runner. No arbitrary paths from the UI.
pub(crate) mod packages;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub state: &'static str,
    pub loader: &'static str,
    pub enabled: bool,
    pub can_toggle: bool,
}
#[derive(Serialize, Debug)]
pub struct Overview {
    pub radio: Status,
    pub emotes: Status,
    pub setup: bool,
    pub vise_on: bool,
    pub shared: bool,
    pub vehicles: bool,
    /// VISE's licence texts are there, in `community`.
    pub licences: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Radio,
    Emotes,
}
struct Target {
    kind: Kind,
    host: PathBuf,
    vise: bool,
}
struct Pair {
    on: PathBuf,
    off: PathBuf,
}
fn pair(dir: &Path, name: &str) -> Pair {
    Pair {
        on: dir.join(name),
        off: dir.join("disabled").join(name),
    }
}
fn plain(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & 0x400 == 0
}
fn directory(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && plain(&m))
}
fn file(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && m.len() > 0 && plain(&m))
}
fn exists(p: &Path) -> bool {
    match fs::symlink_metadata(p) {
        Ok(_) => true,
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    }
}
fn optional_dir(path: &Path) -> bool {
    !exists(path) || directory(path)
}

impl Target {
    fn entries(&self) -> Vec<Pair> {
        match self.kind {
            Kind::Emotes => vec![
                pair(&self.host.join("plugins"), "vi-emotes-pose.asi"),
                pair(&self.host.join("scripts"), "vi_emotes.luau"),
            ],
            Kind::Radio if self.vise => {
                vec![pair(&self.host.join("plugins"), "SpotifyRadioVise.asi")]
            }
            Kind::Radio => vec![pair(&self.host.join("mods"), "zSpotifyRadioTrial.dll")],
        }
    }
    fn loader(&self) -> &'static str {
        if self.vise {
            "VISE"
        } else {
            "ViceHook"
        }
    }
    fn dependencies(&self, root: &Path) -> &'static str {
        if self.vise {
            if !file(&self.host.join("vise_core.dll"))
                || (self.host == root && !file(&root.join(PROXY)) && !parked(root))
            {
                return "vise";
            }
        } else if !file(&self.host.join("mods/ViceHook.dll")) {
            return "vice";
        }
        match self.kind {
            Kind::Radio => {
                let folder = self.host.join(if self.vise { "plugins" } else { "mods" });
                if ![
                    "SpotifySpatialAudio.exe",
                    "SpotifyRadioMetadata.exe",
                    "SpotifyRadio.ini",
                ]
                .iter()
                .all(|n| file(&folder.join(n)))
                {
                    return "parts";
                }
            }
            Kind::Emotes => {
                if !file(&self.host.join("plugins/vise-luau.asi")) {
                    return "luau";
                }
                let scripts = self.host.join("scripts");
                if !directory(&scripts.join("lib"))
                    || !["rdr", "queue", "wpn", "list"]
                        .iter()
                        .all(|n| file(&scripts.join(format!("lib/vi_emotes_{n}.luau"))))
                    || !directory(&scripts.join("vi_emotes"))
                    || !directory(&scripts.join("vi_emotes/poses"))
                    || !directory(&scripts.join("vi_emotes/ui"))
                    || !directory(&scripts.join("vi_emotes/rdr"))
                    || !directory(&self.host.join("vi_emotes/ui/fn/fonts"))
                    || !fs::read_dir(scripts.join("vi_emotes/poses")).is_ok_and(|mut items| {
                        items.any(|entry| {
                            entry.is_ok_and(|e| {
                                e.path()
                                    .extension()
                                    .is_some_and(|x| x.eq_ignore_ascii_case("vian"))
                                    && file(&e.path())
                            })
                        })
                    })
                {
                    return "parts";
                }
            }
        }
        "ready"
    }
}

fn inspect(root: &Path, kind: Kind) -> (Status, Vec<Pair>) {
    let invalid = |state| {
        (
            Status {
                state,
                ..Status::default()
            },
            vec![],
        )
    };
    if !directory(root) {
        return invalid("missing");
    }
    let mut found = None;
    for (host, vise) in [
        (root.to_owned(), true),
        (root.join("vise"), true),
        (root.to_owned(), false),
    ] {
        if !vise && kind == Kind::Emotes {
            continue;
        }
        if !optional_dir(&host) {
            return invalid("conflict");
        }
        if !directory(&host) {
            continue;
        }
        let target = Target { kind, host, vise };
        let items = target.entries();
        let mut active = 0;
        let mut inactive = 0;
        for item in &items {
            if !optional_dir(item.on.parent().unwrap()) || !optional_dir(item.off.parent().unwrap())
            {
                return invalid("conflict");
            }
            if exists(&item.on) {
                if !file(&item.on) || exists(&item.off) {
                    return invalid("conflict");
                }
                active += 1;
            } else if exists(&item.off) {
                if !file(&item.off) {
                    return invalid("conflict");
                }
                inactive += 1;
            }
        }
        if active + inactive == 0 {
            continue;
        }
        if found.is_some() {
            return invalid("conflict");
        }
        let state = if active + inactive != items.len() {
            "parts"
        } else if active > 0 && inactive > 0 {
            "mixed"
        } else {
            target.dependencies(root)
        };
        let enabled = active != 0;
        found = Some((
            Status {
                state,
                loader: target.loader(),
                enabled,
                can_toggle: enabled || state == "ready",
            },
            items,
        ));
    }
    found.unwrap_or_else(|| invalid("missing"))
}

pub fn overview(root: &Path) -> Overview {
    Overview {
        setup: directory(&root.join("community")) && file(&root.join(SETUP)),
        vise_on: vise_on(root),
        shared: crate::shared_vise::ready(root),
        vehicles: has_vehicles(root),
        licences: managed(root),
        radio: inspect(root, Kind::Radio).0,
        emotes: inspect(root, Kind::Emotes).0,
    }
}

const SETUP: &str = "community/SUSPECT-SpotifyRadioSetup-2.0.1.exe";
const SETUP_SHA: &str = "276861e6b08d74280bb5cd5405c5316af8b01f5f622d5eca5a63012848286e4d";
const PROXY: &str = "xinput1_4.dll";
const PARKED: &str = "community/vise.disabled";
fn managed(root: &Path) -> bool {
    directory(&root.join("community")) && file(&root.join("community/VISE-0.9.5.txt"))
}
fn proxy_matches(p: &Path) -> bool {
    file(p)
        && crate::update::sha256_file(p).as_deref()
            == Ok("ccc77abc8a6218f569892cdd03187a24827c39c20e79e6403f654e48fbc9dfdd")
}
/// VISE loads with this engine: its loader is in place.
pub fn vise_on(root: &Path) -> bool {
    managed(root) && proxy_matches(&root.join(PROXY))
}
fn parked(root: &Path) -> bool {
    managed(root) && !exists(&root.join(PROXY)) && proxy_matches(&root.join(PARKED))
}
fn stage_vise(root: &Path, moves: &mut Vec<(PathBuf, PathBuf)>) -> Result<(), String> {
    if !managed(root) {
        return Ok(());
    }
    if !file(&root.join("vise_core.dll")) {
        return Err("mod_changed".into());
    }
    if parked(root) {
        moves.push((root.join(PARKED), root.join(PROXY)));
    } else if !proxy_matches(&root.join(PROXY)) || exists(&root.join(PARKED)) {
        return Err("mod_changed".into());
    }
    Ok(())
}
fn has_vehicles(root:&Path)->bool {
    for name in ["mods/stream/vehicles", "mods/stream/rvr_generated"] {
        let p=root.join(name);
        if exists(&p) && (!directory(&p) || fs::read_dir(p).map_or(true, |mut it| it.next().is_some())) {
            return true;
        }
    }
    false
}
pub fn sleep_vise(root: &Path) -> Result<(), String> {
    let view = overview(root);
    if view.vehicles { return Err("vise_cars".into()); }
    if !view.vise_on
        || [view.radio, view.emotes]
            .iter()
            .any(|m| m.enabled || !matches!(m.state, "ready" | "missing"))
    {
        return Err("mod_changed".into());
    }
    move_one(&root.join(PROXY), &root.join(PARKED))
}
fn setup_path(root: &Path) -> Result<PathBuf, String> {
    let exe = root.join(SETUP);
    if !managed(root) || !file(&exe) || crate::update::sha256_file(&exe).as_deref() != Ok(SETUP_SHA)
    {
        return Err("download_wrong".into());
    }
    Ok(exe)
}
pub fn open_setup(root: &Path) -> Result<(), String> {
    let exe = setup_path(root)?;
    let mut moves = vec![];
    stage_vise(root, &mut moves)?;
    commit(&moves, move_one)?;
    if std::process::Command::new(&exe)
        .current_dir(root)
        .spawn()
        .is_err()
    {
        if !moves.is_empty() {
            sleep_vise(root).map_err(|_| "mod_partial")?;
        }
        return Err("mod_write".into());
    }
    Ok(())
}

// MoveFileW fails if the destination comes into existence between checks.
fn move_one(from: &Path, to: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::MoveFileW;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let (a, b) = (wide(from), wide(to));
    // SAFETY: both absolute paths are nul-terminated for the duration of this call.
    unsafe { MoveFileW(PCWSTR(a.as_ptr()), PCWSTR(b.as_ptr())) }.map_err(|_| "mod_write".into())
}
fn commit(
    moves: &[(PathBuf, PathBuf)],
    mut mv: impl FnMut(&Path, &Path) -> Result<(), String>,
) -> Result<(), String> {
    for (i, (a, b)) in moves.iter().enumerate() {
        if let Err(err) = mv(a, b) {
            for (prev, next) in moves[..i].iter().rev() {
                if mv(next, prev).is_err() {
                    return Err("mod_partial".into());
                }
            }
            return Err(err);
        }
    }
    Ok(())
}
pub fn set(root: &Path, which: &str, loader: &str, enable: bool) -> Result<(), String> {
    let kind = match which {
        "radio" => Kind::Radio,
        "emotes" => Kind::Emotes,
        _ => return Err("mod_changed".into()),
    };
    let (status, items) = inspect(root, kind);
    if !status.can_toggle || status.loader != loader || status.enabled == enable {
        return Err("mod_changed".into());
    }
    let mut moves = vec![];
    for p in items {
        let (from, to) = if enable { (p.off, p.on) } else { (p.on, p.off) };
        if !exists(&from) && !enable {
            continue;
        }
        if !file(&from) || exists(&to) {
            return Err("mod_changed".into());
        }
        let dir = to.parent().unwrap();
        if !enable && !exists(dir) {
            fs::create_dir(dir).map_err(|_| "mod_write")?;
        }
        if !directory(dir) {
            return Err("mod_changed".into());
        }
        moves.push((from, to));
    }
    if moves.is_empty() {
        return Err("mod_changed".into());
    }
    if enable && loader == "VISE" && items_in_root(root, &moves) {
        stage_vise(root, &mut moves)?;
    }
    commit(&moves, move_one)
}
fn items_in_root(root: &Path, moves: &[(PathBuf, PathBuf)]) -> bool {
    moves
        .iter()
        .any(|(_, to)| to.parent() == Some(root.join("plugins").as_path()))
}

pub fn valid_root(base: &Path, dir: &Path) -> bool {
    directory(base)
        && directory(dir)
        && dir.parent() == Some(base)
        && file(&dir.join(crate::home::ENGINE_EXE))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(test: impl FnOnce(&Path)) {
        let dir = std::env::temp_dir().join(format!(
            "suspect-mod-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        test(&dir);
        assert!(dir.parent() == Some(std::env::temp_dir().as_path()) && directory(&dir));
        fs::remove_dir_all(dir).unwrap();
    }
    fn write(dir: &Path, n: &str) {
        let p = dir.join(n);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, b"fixture").unwrap();
    }
    fn radio(dir: &Path, vice: bool) {
        let d = if vice { "mods" } else { "plugins" };
        for n in [
            "SpotifyRadio.ini",
            "SpotifySpatialAudio.exe",
            "SpotifyRadioMetadata.exe",
        ] {
            write(&dir.join(d), n);
        }
        if vice {
            write(dir, "mods/ViceHook.dll");
            write(dir, "mods/zSpotifyRadioTrial.dll");
        } else {
            write(dir, "plugins/SpotifyRadioVise.asi");
            write(dir, "xinput1_4.dll");
            write(dir, "vise_core.dll");
        }
    }
    fn emotes(dir: &Path) {
        for name in [
            "plugins/vi-emotes-pose.asi",
            "scripts/vi_emotes.luau",
            "plugins/vise-luau.asi",
            "scripts/vi_emotes/poses/one.vian",
            "scripts/vi_emotes/ui/icon",
            "scripts/vi_emotes/rdr/test",
            "vi_emotes/ui/fn/fonts/font",
            "vise_core.dll",
            "xinput1_4.dll",
        ] {
            write(dir, name);
        }
        for n in ["rdr", "queue", "wpn", "list"] {
            write(dir, &format!("scripts/lib/vi_emotes_{n}.luau"));
        }
    }
    #[test]
    fn rejects_fake_setup_and_preserves_foreign_loader() {
        fixture(|root| {
            emotes(root);
            write(root, "community/VISE-0.9.5.txt");
            write(root, SETUP);
            assert!(setup_path(root).is_err());
            set(root, "emotes", "VISE", false).unwrap();
            assert!(set(root, "emotes", "VISE", true).is_err());
            assert!(sleep_vise(root).is_err());
            assert!(file(&root.join(PROXY)));
        });
    }
    #[test]
    #[ignore = "Requires a disposable installation of the private offline bundle"]
    fn offline_roundtrip() {
        let path = PathBuf::from(std::env::var_os("SUSPECT_TEST_BUNDLE").unwrap());
        assert!(path.starts_with(std::env::temp_dir()));
        assert!(path.join("disposable.test").is_file());
        let p = &path;
        assert!(setup_path(p).is_ok() && overview(p).setup && parked(p));
        assert_eq!(overview(p).emotes.state, "ready");
        assert!(!overview(p).emotes.enabled);
        set(p, "emotes", "VISE", true).unwrap();
        assert!(overview(p).vise_on && overview(p).emotes.enabled);
        assert!(sleep_vise(p).is_err());
        set(p, "emotes", "VISE", false).unwrap();
        sleep_vise(p).unwrap();
        assert!(parked(p) && !overview(p).emotes.enabled);
    }
    #[test]
    fn radio_roundtrip_does_not_move_helpers_or_loaders() {
        for vice in [true, false] {
            fixture(|root| {
                assert_eq!(overview(root).radio.state, "missing");
                radio(root, vice);
                let before = overview(root).radio;
                assert_eq!(before.state, "ready");
                set(root, "radio", before.loader, false).unwrap();
                assert!(!overview(root).radio.enabled);
                assert!(file(&root.join(if vice {
                    "mods/ViceHook.dll"
                } else {
                    "vise_core.dll"
                })));
                assert!(file(&root.join(if vice {
                    "mods/SpotifyRadio.ini"
                } else {
                    "plugins/SpotifyRadio.ini"
                })));
                set(root, "radio", before.loader, true).unwrap();
                assert_eq!(overview(root).radio, before);
            })
        }
    }
    #[test]
    fn emote_pair_moves_together_without_touching_radio_or_user_data() {
        fixture(|root| {
            radio(root, false);
            emotes(root);
            let status = overview(root);
            assert_eq!(status.emotes.state, "ready");
            set(root, "emotes", "VISE", false).unwrap();
            assert!(file(&root.join("scripts/disabled/vi_emotes.luau")));
            assert!(file(&root.join("plugins/disabled/vi-emotes-pose.asi")));
            assert!(file(&root.join("scripts/vi_emotes/poses/one.vian")));
            assert_eq!(overview(root).radio, status.radio);
            set(root, "emotes", "VISE", true).unwrap();
            assert_eq!(overview(root).emotes, status.emotes);
        })
    }
    #[test]
    fn incomplete_installation_cannot_activate() {
        fixture(|root| {
            write(root, "plugins/disabled/vi-emotes-pose.asi");
            assert_eq!(overview(root).emotes.state, "parts");
            assert!(set(root, "emotes", "VISE", true).is_err());
            write(root, "scripts/disabled/vi_emotes.luau");
            assert_eq!(overview(root).emotes.state, "vise");
            write(root, "vise_core.dll");
            write(root, "xinput1_4.dll");
            assert_eq!(overview(root).emotes.state, "luau");
            assert!(set(root, "../other", "VISE", true).is_err());
        })
    }
    #[test]
    fn ambiguous_locations_and_stale_state_are_blocked() {
        fixture(|root| {
            radio(root, true);
            assert!(set(root, "radio", "VISE", false).is_err());
            assert!(set(root, "radio", "ViceHook", true).is_err());
            radio(root, false);
            assert_eq!(overview(root).radio.state, "conflict");
            assert!(set(root, "radio", "ViceHook", false).is_err());
        })
    }
    #[test]
    fn collisions_never_overwrite_an_existing_file() {
        fixture(|root| {
            emotes(root);
            write(root, "plugins/disabled/vi-emotes-pose.asi");
            assert_eq!(overview(root).emotes.state, "conflict");
            assert!(set(root, "emotes", "VISE", false).is_err());
            assert!(move_one(
                &root.join("plugins/vi-emotes-pose.asi"),
                &root.join("plugins/disabled/vi-emotes-pose.asi")
            )
            .is_err());
            assert!(file(&root.join("plugins/vi-emotes-pose.asi")));
        })
    }
    #[test]
    fn second_move_failure_restores_first() {
        fixture(|root| {
            write(root, "one");
            write(root, "two");
            let moves = [
                (root.join("one"), root.join("one.off")),
                (root.join("two"), root.join("two.off")),
            ];
            let mut count = 0;
            assert!(commit(&moves, |a, b| {
                count += 1;
                if count == 2 {
                    Err("test".into())
                } else {
                    move_one(a, b)
                }
            })
            .is_err());
            assert!(
                file(&root.join("one"))
                    && file(&root.join("two"))
                    && !exists(&root.join("one.off"))
            );
        })
    }
}
