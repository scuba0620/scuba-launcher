// SPDX-License-Identifier: GPL-3.0-or-later
//! The player's own MFG Unlocker (dashdogy's, MIT licence, unofficial). It comes from a file the player
//! downloaded and chose, a DLL or a ZIP with it, or from [`download`], which gets the one version checked here
//! from its maker's own releases when the player asks. A copy is kept in `launcher\mfg-unlocker`. That copy is the one of the settings (`Config::mfg_unlocker`), whatever engine plays: a
//! start hands its path to the engines up to 2.0.0-beta (`unlocker.rs`) and puts it in the `mfg\` folder of a
//! later one (`toml_start.rs`), where alone that engine sees it. Ported from `mfg_unlocker.rs` and
//! `mods\pe.rs` of the launcher that came with the engine (GPL-3.0-or-later).

use crate::gpu::Arch;
use crate::home::{self, Config, Home};
use crate::settings;
use crate::toml_start::{self, UNLOCKERS as NAMES};
use serde::Serialize;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};

const KEPT: &str = "mfg-unlocker";
const MOST_BYTES: u64 = 64 << 20;
/// The published versions known by their DLL's SHA-256.
const RELEASES: [(&str, &str); 1] = [("ae31d1d40ad47c017e7a61c94b40ee828475ebc544bf4a84711c70b7fa46db7c", "1.7.3")];

/// The version [`download`] gets, from its maker's releases: its ZIP. What is in it must be [`RELEASES`]' DLL.
const ZIP_URL: &str = "https://github.com/dashdogy/MFG-Unlocker/releases/download/v1.7.3/MFGUnlocker-v1.7.3.zip";
const ZIP_BYTES: u64 = 5_365_303;
const ZIP_SHA256: &str = "004a22747fd00aa0ea906b5d9a6f2f7ef35578631b7f3849da73cba811cd1222";

/// Downloads that ZIP into the downloads folder. It is refused unless it is the very file that was checked.
pub async fn download(home: &Home) -> Result<PathBuf, String> {
    let release = crate::update::Release { url: ZIP_URL.into(), size: ZIP_BYTES, sha256: ZIP_SHA256.into(), ..Default::default() };
    let done = crate::update::download(home, &release, &|_, _| ()).await?;
    // `install` goes by the name.
    let zip = done.with_file_name("MFGUnlocker.zip");
    std::fs::rename(&done, &zip).map_err(|e| format!("mfg_write:{e}"))?;
    Ok(zip)
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Dll {
    pub name: String,
    /// "" while it is there; else the code of why it is not used.
    pub why: &'static str,
    pub sha256: String,
    /// The published version it is, or empty: another build.
    pub release: &'static str,
    pub signed: bool,
    pub signer: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct State {
    pub installed: Option<Dll>,
    /// One is in the `mfg\` folder of an installed engine and none is chosen here: its path, which
    /// [`install`] takes.
    pub other: Option<String>,
    /// "needed" (RTX 20 and 30: without it there is no Streamline generation), "extra" (RTX 40: the
    /// engine has its own way) or "no" (RTX 50 does it natively; other cards do not).
    pub use_here: &'static str,
}

/// What an install or a removal did.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Done {
    /// The file taken, or let go.
    pub file: String,
    /// The settings changed with it, by their id, and their new word.
    pub settings: Vec<(String, String)>,
    /// The settings could not be written ("": they were, or there was nothing to write).
    pub settings_failed: String,
}

/// The engines whose `mfg\` folder counts: those with `scuba.toml`.
fn engines(home: &Home) -> Vec<PathBuf> {
    crate::engine::installed(home).iter().filter(|i| crate::dialect::of(i) == crate::dialect::Dialect::Toml).map(|i| home.versions().join(&i.tag)).collect()
}

fn there(root: &Path) -> Option<PathBuf> {
    // As the engine takes them: winmm.dll first.
    NAMES.iter().rev().map(|n| root.join("mfg").join(n)).find(|p| p.is_file())
}

pub fn state(home: &Home, cfg: &Config, card: Arch) -> State {
    let installed = crate::unlocker::look(&cfg.mfg_unlocker).map(|look| Dll {
        name: Path::new(&look.path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        why: look.why,
        release: RELEASES.iter().find(|r| r.0 == look.sha256).map_or("", |r| r.1),
        sha256: look.sha256,
        signed: look.signed,
        signer: look.signer,
    });
    let other = engines(home).iter().find_map(|v| there(v));
    let use_here = match card {
        Arch::Turing | Arch::Ampere => "needed",
        Arch::Ada => "extra",
        _ => "no",
    };
    State { other: other.filter(|_| installed.is_none()).map(|o| o.display().to_string()), installed, use_here }
}

/// Takes the DLL the player chose (or the one inside the ZIP they chose) in place of any other and, for an
/// engine with `scuba.toml` (`later`), turns Streamline's frame generation on. The game must be closed: the
/// caller checks.
pub fn install(home: &Home, cfg: &mut Config, chosen: &Path, later: bool) -> Result<Done, String> {
    let open = |p: &Path| std::fs::File::open(p).ok().filter(|f| f.metadata().is_ok_and(|m| m.is_file())).ok_or("mfg_missing");
    let (n, data) = if chosen.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        from_zip(open(chosen)?)?
    } else {
        let name = chosen.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let n = NAMES.iter().position(|d| d.eq_ignore_ascii_case(name)).ok_or("mfg_name")?;
        let file = open(chosen)?;
        let size = file.metadata().map_err(|e| e.to_string())?.len();
        (n, whole(file, size)?)
    };
    library(&data)?;
    let to = home.launcher().join(KEPT).join(NAMES[n]);
    home::write_atomic(&to, &data).map_err(|e| format!("mfg_write:{e}"))?;
    cfg.mfg_unlocker = to.display().to_string();
    cfg.save(home)?;
    let _ = std::fs::remove_file(to.with_file_name(NAMES[1 - n]));
    let mut done = Done { file: NAMES[n].into(), ..Done::default() };
    if later {
        change(home, &mut done, |word| {
            let mut set = vec![("graphics.fg_backend", "dlss_streamline")];
            if word("graphics.fg_multiplier") == "off" {
                set.push(("graphics.fg_multiplier", "2x"));
            }
            if word("graphics.mfg_unlocker") == "off" {
                set.push(("graphics.mfg_unlocker", "auto"));
            }
            set
        });
    }
    Ok(done)
}

/// Lets it go, from the settings and from every engine it was put in. A file the player put in an engine's
/// folder by hand stays there under another name.
pub fn remove(home: &Home, cfg: &mut Config, card: Arch, later: bool) -> Result<Done, String> {
    let file = Path::new(&cfg.mfg_unlocker).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    cfg.mfg_unlocker = String::new();
    cfg.save(home)?;
    let mut done = Done { file, ..Done::default() };
    for root in engines(home) {
        toml_start::place_unlocker(&root, None).map_err(|e| format!("mfg_write:{e}"))?;
        while let Some(hers) = there(&root) {
            toml_start::set_aside(&hers).map_err(|e| format!("mfg_write:{e}"))?;
            if done.file.is_empty() {
                done.file = hers.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            }
        }
    }
    let _ = std::fs::remove_dir_all(home.launcher().join(KEPT));
    if later {
        change(home, &mut done, |word| {
            // Without it an RTX 20 or 30 has no Streamline generation: asked for by name it would give none at
            // all, while the engine's own choice gives FSR's.
            let alone = matches!(card, Arch::Turing | Arch::Ampere) && word("graphics.fg_backend") == "dlss_streamline";
            if alone { vec![("graphics.fg_backend", "auto")] } else { Vec::new() }
        });
    }
    Ok(done)
}

/// Changes options with it. The file is taken or gone already: settings that cannot be written are said, not an
/// error of the whole.
fn change(home: &Home, done: &mut Done, choose: impl FnOnce(&dyn Fn(&str) -> String) -> Vec<(&'static str, &'static str)>) {
    let wrote = settings::load(&settings::path(home)).and_then(|doc| {
        let word = |id: &str| settings::find(id).map(|d| d.read(&doc)).unwrap_or_default();
        let set: Vec<_> = choose(&word).into_iter().filter(|(id, v)| word(id) != *v).collect();
        let changes: Vec<settings::Change> = set.iter().map(|(id, v)| settings::Change { id: id.to_string(), value: Some(v.to_string()) }).collect();
        settings::change(home, &changes)?;
        Ok(set)
    });
    match wrote {
        Ok(set) => done.settings = set.into_iter().map(|(id, v)| (id.into(), v.into())).collect(),
        Err(e) => done.settings_failed = e,
    }
}

fn whole(from: impl Read, size: u64) -> Result<Vec<u8>, String> {
    if size == 0 || size > MOST_BYTES {
        return Err("mfg_size".into());
    }
    let mut data = Vec::new();
    from.take(size + 1).read_to_end(&mut data).map_err(|e| format!("mfg_zip:{e}"))?;
    if data.len() as u64 != size { Err("mfg_size".into()) } else { Ok(data) }
}

/// A 64-bit Windows library, by its header.
fn library(data: &[u8]) -> Result<(), String> {
    let word = |at: usize| Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?));
    let header = data.get(0x3C..0x40).and_then(|b| Some(u32::from_le_bytes(b.try_into().ok()?) as usize)).filter(|&h| h >= 0x40 && h < data.len());
    let Some(h) = header.filter(|&h| data.starts_with(b"MZ") && data[h..].starts_with(b"PE\0\0")) else { return Err("mfg_not_dll".into()) };
    const X64: u16 = 0x8664;
    const LIBRARY: u16 = 0x2000;
    match (word(h + 4), word(h + 22)) {
        (Some(X64), Some(kind)) if kind & LIBRARY != 0 => Ok(()),
        (Some(X64), _) => Err("mfg_not_dll".into()),
        _ => Err("mfg_not_x64".into()),
    }
}

/// The unlocker's DLL of a ZIP, whatever folder it is in. A ZIP that leaves doubts is refused: a path
/// out of its folder, two files of the same name, or an entry its list hides.
fn from_zip(file: impl Read + Seek) -> Result<(usize, Vec<u8>), String> {
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("mfg_zip:{e}"))?;
    let mut found = [Vec::new(), Vec::new()];
    for i in 0..zip.len() {
        let entry = zip.by_index_raw(i).map_err(|e| format!("mfg_zip:{e}"))?;
        let path = entry.name();
        let steps: Vec<&str> = path.split(['/', '\\']).collect();
        if entry.enclosed_name().is_none() || path.starts_with(['/', '\\']) || path.contains(':') || steps.contains(&"..") {
            return Err("mfg_zip_path".into());
        }
        let leaf = steps.last().copied().unwrap_or_default();
        if let Some(n) = NAMES.iter().position(|d| d.eq_ignore_ascii_case(leaf)).filter(|_| !entry.is_dir()) {
            if entry.is_symlink() {
                return Err("mfg_zip_path".into());
            }
            found[n].push(i);
        }
    }
    let (n, entries) = found.iter().enumerate().find(|(_, f)| !f.is_empty()).ok_or("mfg_name")?;
    if entries.len() > 1 {
        return Err("mfg_zip_many".into());
    }
    let entry = zip.by_index(entries[0]).map_err(|e| format!("mfg_zip:{e}"))?;
    let size = entry.size();
    let data = whole(entry, size)?;
    let (start, count) = (zip.central_directory_start(), zip.len());
    if listed(zip.into_inner(), start).map_err(|e| format!("mfg_zip:{e}"))? != count {
        return Err("mfg_zip_many".into());
    }
    Ok((n, data))
}

/// How many entries the ZIP's own list has: the reader above shows one of those with the same path.
fn listed(mut file: impl Read + Seek, start: u64) -> std::io::Result<usize> {
    file.seek(std::io::SeekFrom::Start(start))?;
    let mut count = 0;
    loop {
        let mut head = [0u8; 46];
        // The list's end is shorter than an entry.
        if file.read_exact(&mut head[..4]).is_err() || &head[..4] != b"PK\x01\x02" {
            return Ok(count);
        }
        file.read_exact(&mut head[4..])?;
        let length = |at: usize| i64::from(u16::from_le_bytes([head[at], head[at + 1]]));
        file.seek(std::io::SeekFrom::Current(length(28) + length(30) + length(32)))?;
        count += 1;
    }
}

/// Its window over the game does not open by itself the first time: `FirstLaunchMenuShown=1` below `[Overlay]`
/// of its own settings, with the rest of the file as it is, byte for byte.
pub fn menu_seen(ini: &Path) -> Result<(), String> {
    const NEW: &str = "[Overlay]\r\nFirstLaunchMenuShown=1\r\n";
    let old = match std::fs::read(ini) {
        Ok(bytes) if !bytes.is_empty() => bytes,
        Ok(_) => return home::write_atomic(ini, NEW.as_bytes()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return home::write_atomic(ini, NEW.as_bytes()),
        Err(e) => return Err(e.to_string()),
    };
    // Any encoding that has ASCII as single bytes is changed as such; UTF-16 as its own units.
    let wide = old.starts_with(b"\xFF\xFE");
    let units: Vec<u16> = if wide { old.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect() } else { old.iter().map(|&b| b.into()).collect() };
    if !wide && (old.contains(&0) || old.starts_with(b"\xFE\xFF")) {
        return Err("encoding".into());
    }
    let new = with_menu_seen(&units);
    if new == units {
        return Ok(());
    }
    let bytes: Vec<u8> = if wide { new.iter().flat_map(|u| u.to_le_bytes()).collect() } else { new.iter().map(|&u| u as u8).collect() };
    home::write_atomic(ini, &bytes)
}

fn with_menu_seen(units: &[u16]) -> Vec<u16> {
    let ascii = |line: &[u16]| line.iter().map(|&u| if u < 128 { u as u8 as char } else { '\u{fffd}' }).collect::<String>();
    let line: Vec<u16> = "FirstLaunchMenuShown=1".encode_utf16().collect();
    let end: Vec<u16> = "\r\n".encode_utf16().collect();
    let mut out: Vec<Vec<u16>> = Vec::new();
    let (mut inside, mut header, mut done) = (false, None, false);
    for l in units.split_inclusive(|&u| u == 10) {
        let text = ascii(l).trim_matches(|c: char| c.is_whitespace() || c == '\u{fffd}').to_string();
        if text.starts_with('[') {
            inside = text.eq_ignore_ascii_case("[Overlay]");
            if inside && header.is_none() {
                header = Some(out.len());
            }
        } else if inside && text.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("FirstLaunchMenuShown")) {
            let ending = l.iter().rposition(|u| !matches!(u, 10 | 13)).map_or(0, |p| p + 1);
            out.push([&line[..], &l[ending..]].concat());
            done = true;
            continue;
        }
        out.push(l.to_vec());
    }
    if !done {
        let ends = |l: &Vec<u16>| l.last() == Some(&10);
        if let Some(h) = header {
            if !ends(&out[h]) {
                out[h].extend(&end);
            }
            out.insert(h + 1, [&line[..], &end[..]].concat());
        } else {
            if out.last().is_some_and(|l| !ends(l)) {
                out.push(end.clone());
            }
            out.push([&"[Overlay]".encode_utf16().collect::<Vec<_>>()[..], &end[..], &line[..], &end[..]].concat());
        }
    }
    out.concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::scratch::Scratch;
    use std::io::{Cursor, Write};

    fn dll(machine: u16, kind: u16, end: &[u8]) -> Vec<u8> {
        let mut d = vec![0u8; 0x80 + 24];
        d[..2].copy_from_slice(b"MZ");
        d[0x3C] = 0x80;
        d[0x80..0x84].copy_from_slice(b"PE\0\0");
        d[0x84..0x86].copy_from_slice(&machine.to_le_bytes());
        d[0x96..0x98].copy_from_slice(&kind.to_le_bytes());
        d.extend(end);
        d
    }
    fn good(end: &str) -> Vec<u8> {
        dll(0x8664, 0x2022, end.as_bytes())
    }
    fn zipped(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in entries {
            z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap().into_inner()
    }
    /// A home with a later engine, and a folder of downloads.
    fn setup(name: &str) -> (Scratch, PathBuf, PathBuf) {
        let s = Scratch::new(name);
        let (root, picked) = (engine(&s.0, "v2.0.0"), s.0.root.join("downloads"));
        std::fs::create_dir_all(&picked).unwrap();
        (s, root, picked)
    }
    fn engine(home: &Home, tag: &str) -> PathBuf {
        let root = home.versions().join(tag);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join(home::ENGINE_EXE), "x").unwrap();
        root
    }
    fn word(home: &Home, id: &str) -> String {
        settings::find(id).unwrap().read(&settings::load(&settings::path(home)).unwrap())
    }
    fn choose(home: &Home, options: &[(&str, &str)]) {
        let changes: Vec<settings::Change> = options.iter().map(|(id, v)| settings::Change { id: id.to_string(), value: Some(v.to_string()) }).collect();
        settings::change(home, &changes).unwrap();
    }
    fn pairs(all: &[(&str, &str)]) -> Vec<(String, String)> {
        all.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    /// One owner: what is chosen here is what every start puts in its engine, and what is let go stays out.
    #[test]
    fn should_keep_one_copy_that_every_start_uses() {
        let (s, root, picked) = setup("mfg-one");
        let (home, mut cfg) = (&s.0, Config::default());
        let (a, b) = (picked.join("mfgunlocker.DLL"), picked.join("WinMM.dll"));
        std::fs::write(&a, good("a")).unwrap();
        std::fs::write(&b, good("b")).unwrap();
        let empty = state(home, &cfg, Arch::Ampere);
        assert_eq!((empty.installed, empty.other, empty.use_here), (None, None, "needed"));
        assert_eq!(install(home, &mut cfg, &a, true).unwrap().file, "MFGUnlocker.dll");
        assert_eq!(Config::load(home).mfg_unlocker, cfg.mfg_unlocker);
        assert_eq!(install(home, &mut cfg, &b, true).unwrap().file, "winmm.dll");
        let kept: Vec<_> = std::fs::read_dir(home.launcher().join(KEPT)).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(kept, ["winmm.dll"], "only one of them");
        let now = state(home, &cfg, Arch::Ada).installed.unwrap();
        assert_eq!((now.name.as_str(), now.why, now.release, now.signed), ("winmm.dll", "", "", false));
        // The copy the player downloaded may go; a start puts ours in the engine, also in one installed later.
        std::fs::remove_file(&b).unwrap();
        let newer = engine(home, "v2.1.0");
        for root in [&root, &newer] {
            toml_start::place_unlocker(root, crate::unlocker::usable(&cfg.mfg_unlocker).ok().as_deref()).unwrap();
            assert_eq!(std::fs::read(root.join("mfg").join("winmm.dll")).unwrap(), good("b"));
        }
        std::fs::write(root.join("winmm.dll"), "another's").unwrap();
        assert_eq!(remove(home, &mut cfg, Arch::Ampere, true).unwrap().file, "winmm.dll");
        assert!(cfg.mfg_unlocker.is_empty() && !root.join("mfg").exists() && !newer.join("mfg").exists() && !home.launcher().join(KEPT).exists());
        assert!(root.join("winmm.dll").is_file() && a.is_file(), "nothing else is touched");
        assert_eq!(remove(home, &mut cfg, Arch::Ampere, true).unwrap(), Done::default());
    }

    #[test]
    fn should_offer_the_one_in_an_engines_folder_and_set_it_aside_on_removal() {
        let (s, root, _) = setup("mfg-other");
        let (home, mut cfg) = (&s.0, Config::default());
        std::fs::create_dir_all(root.join("mfg")).unwrap();
        std::fs::write(root.join("mfg").join("winmm.dll"), good("b")).unwrap();
        let other = state(home, &cfg, Arch::Turing).other.unwrap();
        install(home, &mut cfg, Path::new(&other), true).unwrap();
        let now = state(home, &cfg, Arch::Turing);
        assert!(now.other.is_none() && now.installed.is_some());
        assert_eq!(remove(home, &mut cfg, Arch::Turing, true).unwrap().file, "winmm.dll");
        assert!(there(&root).is_none() && root.join("mfg").join("winmm.dll.yours-1").is_file(), "the player's own is not lost");
    }

    #[test]
    fn should_turn_on_the_generation_it_is_for_and_leave_one_that_works() {
        let (s, _, picked) = setup("mfg-settings");
        let (home, mut cfg) = (&s.0, Config::default());
        let file = picked.join("winmm.dll");
        std::fs::write(&file, good("b")).unwrap();
        choose(home, &[("graphics.fg_multiplier", "off"), ("graphics.mfg_unlocker", "off"), ("graphics.upscaler", "dlss")]);
        let done = install(home, &mut cfg, &file, true).unwrap();
        assert_eq!(done.settings, pairs(&[("graphics.fg_backend", "dlss_streamline"), ("graphics.fg_multiplier", "2x"), ("graphics.mfg_unlocker", "auto")]));
        assert_eq!((word(home, "graphics.fg_backend"), word(home, "graphics.fg_multiplier")), ("dlss_streamline".into(), "2x".into()));
        settings::undo(home).unwrap();
        assert_eq!(word(home, "graphics.fg_multiplier"), "off", "as any change made here");
        choose(home, &[("graphics.fg_backend", "dlss_streamline"), ("graphics.fg_multiplier", "4x"), ("graphics.mfg_unlocker", "auto")]);
        assert!(install(home, &mut cfg, &file, true).unwrap().settings.is_empty(), "the player's own multiplier stays");
        // An RTX 40 goes on with NVIDIA's own; an RTX 20 or 30 would have none.
        assert!(remove(home, &mut cfg, Arch::Ada, true).unwrap().settings.is_empty() && word(home, "graphics.fg_backend") == "dlss_streamline");
        install(home, &mut cfg, &file, true).unwrap();
        assert_eq!(remove(home, &mut cfg, Arch::Ampere, true).unwrap().settings, pairs(&[("graphics.fg_backend", "auto")]));
        assert_eq!((word(home, "graphics.fg_backend"), word(home, "graphics.fg_multiplier")), ("auto".into(), "4x".into()));
        // For an earlier engine its path is all there is.
        assert!(install(home, &mut cfg, &file, false).unwrap().settings.is_empty() && word(home, "graphics.fg_backend") == "auto");
        assert!(crate::unlocker::set(&cfg.mfg_unlocker));
        // Settings that cannot be written are said: the file was taken.
        let _engine = settings::using(&settings::path(home));
        let done = install(home, &mut cfg, &file, true).unwrap();
        assert_eq!((done.file.as_str(), done.settings_failed.as_str(), done.settings.len()), ("winmm.dll", "settings_running", 0));
    }

    #[test]
    fn should_take_it_from_a_zip_and_refuse_a_doubtful_one() {
        let (s, _, picked) = setup("mfg-zip");
        let mut cfg = Config::default();
        let zip = picked.join("release.ZIP");
        let mut put = |entries: &[(&str, &[u8])]| {
            std::fs::write(&zip, zipped(entries)).unwrap();
            install(&s.0, &mut cfg, &zip, false).map(|d| d.file)
        };
        let (a, b) = (good("a"), good("b"));
        assert_eq!(put(&[("package/bin/WINMM.DLL", &b), ("package/readme.txt", b"x")]).unwrap(), "winmm.dll");
        assert_eq!(put(&[("package/bin/WINMM.DLL", &b), (r"amd64\mfgunlocker.dll", &a)]).unwrap(), "MFGUnlocker.dll");
        assert_eq!(put(&[("a/winmm.dll", &b), ("b/winmm.dll", &a)]).unwrap_err(), "mfg_zip_many");
        assert_eq!(put(&[("readme.txt", b"x")]).unwrap_err(), "mfg_name");
        for path in ["../readme", r"dir\..\readme", "C:/readme", "/readme"] {
            assert_eq!(put(&[("winmm.dll", &b), (path, b"")]).unwrap_err(), "mfg_zip_path", "{path}");
        }
        // Two entries with the very same path, of which a reader shows one.
        let mut twice = zipped(&[("winmm.dll", &b), ("zinmm.dll", &a)]);
        while let Some(at) = twice.windows(9).position(|w| w == b"zinmm.dll") {
            twice[at] = b'w';
        }
        assert_eq!(from_zip(Cursor::new(twice)).unwrap_err(), "mfg_zip_many");
        assert!(from_zip(Cursor::new(b"not a zip".to_vec())).unwrap_err().starts_with("mfg_zip:"));
        assert_eq!(std::fs::read(&cfg.mfg_unlocker).unwrap(), a, "what was there stays");
    }

    #[test]
    fn should_refuse_what_is_not_a_64_bit_library() {
        let (s, _, picked) = setup("mfg-bad");
        let mut cfg = Config::default();
        let file = picked.join("winmm.dll");
        let mut far = good("");
        far[0x3C..0x40].copy_from_slice(&u32::MAX.to_le_bytes());
        for (data, why) in [
            (vec![], "mfg_size"), (b"MZ".to_vec(), "mfg_not_dll"), (far, "mfg_not_dll"), (vec![b'X'; 400], "mfg_not_dll"), (dll(0x014C, 0x2022, b""), "mfg_not_x64"),
            (dll(0x8664, 0x0022, b""), "mfg_not_dll"), (good("")[..0x84].to_vec(), "mfg_not_x64"),
        ] {
            std::fs::write(&file, data).unwrap();
            assert_eq!(install(&s.0, &mut cfg, &file, true).unwrap_err(), why);
        }
        assert_eq!(install(&s.0, &mut cfg, &picked.join("dxgi.dll"), true).unwrap_err(), "mfg_name");
        assert_eq!(install(&s.0, &mut cfg, &picked.join("MFGUnlocker.dll"), true).unwrap_err(), "mfg_missing");
        assert!(cfg.mfg_unlocker.is_empty() && !s.0.launcher().join(KEPT).exists());
    }

    #[test]
    fn should_mark_its_window_as_seen_and_keep_the_rest() {
        let s = Scratch::new("mfg-ini");
        let ini = s.0.root.join("RTX40MFG-UI.ini");
        let after = |old: &[u8]| {
            std::fs::write(&ini, old).unwrap();
            menu_seen(&ini).unwrap();
            std::fs::read(&ini).unwrap()
        };
        assert_eq!(after(b""), b"[Overlay]\r\nFirstLaunchMenuShown=1\r\n");
        assert_eq!(
            after(b"; caf\xE9\r\n[Overlay]\r\nFirstLaunchMenuShown=0\r\nOpacity=0.75\r\n[Other]\r\nFirstLaunchMenuShown=0\r\n"),
            b"; caf\xE9\r\n[Overlay]\r\nFirstLaunchMenuShown=1\r\nOpacity=0.75\r\n[Other]\r\nFirstLaunchMenuShown=0\r\n"
        );
        assert_eq!(after(b"[Overlay]\nOpacity=1"), b"[Overlay]\nFirstLaunchMenuShown=1\r\nOpacity=1");
        assert_eq!(after(b"[Other]\nx=1"), b"[Other]\nx=1\r\n[Overlay]\r\nFirstLaunchMenuShown=1\r\n");
        let wide = |t: &str| std::iter::once(0xFEFF).chain(t.encode_utf16()).flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        assert_eq!(after(&wide("[Overlay]\r\n; 日本語\r\nFirstLaunchMenuShown=0\r\n")), wide("[Overlay]\r\n; 日本語\r\nFirstLaunchMenuShown=1\r\n"));
        std::fs::write(&ini, b"\0\0binary").unwrap();
        assert!(menu_seen(&ini).is_err());
        assert_eq!(std::fs::read(&ini).unwrap(), b"\0\0binary");
    }
}
