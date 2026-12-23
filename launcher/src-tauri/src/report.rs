// SPDX-License-Identifier: GPL-3.0-or-later
//! The report ZIP a player makes to send with a problem: what the game and its start wrote
//! (never game files or saved games), the settings and the PC's facts, every text through
//! [`crate::redact::sanitize`]. The engine's small `crash.dmp` goes in only if the player ticked
//! the box, under a fixed name, and not if it holds his names or folders. It stays on the PC.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Runs taken (the newest), and how much of each text file's end.
const RUNS: usize = 3;
/// Shader preparations taken (the newest): how long it took and what it reused tell why a
/// first start was slow or hung, which a run's log alone does not.
const PREPARATIONS: usize = 1;
const MOST_BYTES: u64 = 2 << 20;
/// What a run's log has beside it.
const BESIDE: [&str; 3] = [".stdout.log", ".launch.json", ".exit.json"];
/// Log lines that tell of a crash or a hang.
const CRASH_MARKS: [&str; 8] = ["panicked", "unhandled exception", "exception_", "access violation", "device removed", "DEVICE_HUNG", "DEVICE_REMOVED", "stall: no frame"];
const CRASH_LINES: usize = 80;

pub struct Parts {
    /// The text of the performance report.
    pub summary: String,
    pub pc: String,
    pub config: String,
    /// The runtime's logs (`logs`).
    pub logs_dir: PathBuf,
    /// Single files by the name they get in the ZIP; a missing one is left out.
    pub files: Vec<(String, PathBuf)>,
    /// The engine's `crash.dmp`, taken ONLY when the player ticked the box (`None`: not asked).
    pub dump: Option<PathBuf>,
}

/// The most a dump may weigh to go in (the engine itself keeps none above this).
pub const DUMP_MAX: u64 = 24 << 20;
/// Name of the dump inside the ZIP: never the real path.
pub const DUMP_ENTRY: &str = "engine/crash.dmp";

/// What happened to the dump the player may have asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DumpState {
    /// The box was not ticked.
    NotAsked,
    /// In the ZIP, so many bytes.
    Included(u64),
    /// Asked for, but there is none.
    Missing,
    /// Asked for, too big.
    TooBig(u64),
    /// Asked for, but it holds the player's name or a folder of his: left out.
    Personal,
}

impl DumpState {
    pub fn code(self) -> &'static str {
        match self {
            DumpState::NotAsked => "not_asked",
            DumpState::Included(_) => "included",
            DumpState::Missing => "missing",
            DumpState::TooBig(_) => "too_big",
            DumpState::Personal => "personal",
        }
    }
}

/// Whether `bytes` holds any of `secrets` (as text or as UTF-16), ignoring ASCII case.
pub fn holds_private(bytes: &[u8], secrets: &[String]) -> bool {
    let lower: Vec<u8> = bytes.iter().map(u8::to_ascii_lowercase).collect();
    secrets.iter().filter(|s| s.trim().len() >= 4).any(|s| {
        let narrow = s.to_ascii_lowercase().into_bytes();
        let wide: Vec<u8> = s.to_ascii_lowercase().encode_utf16().flat_map(u16::to_le_bytes).collect();
        find(&lower, &narrow) || find(&lower, &wide)
    })
}

fn find(hay: &[u8], needle: &[u8]) -> bool {
    let Some(&first) = needle.first() else { return false };
    if needle.len() > hay.len() {
        return false;
    }
    let last = hay.len() - needle.len();
    (0..=last).any(|i| hay[i] == first && &hay[i..i + needle.len()] == needle)
}

/// The dump's bytes when it may go in, else why not.
fn take_dump(path: &Path, secrets: &[String]) -> Result<Vec<u8>, DumpState> {
    let meta = std::fs::symlink_metadata(path).ok().filter(|m| m.is_file()).ok_or(DumpState::Missing)?;
    if meta.len() == 0 {
        return Err(DumpState::Missing);
    }
    if meta.len() > DUMP_MAX {
        return Err(DumpState::TooBig(meta.len()));
    }
    let bytes = std::fs::read(path).map_err(|_| DumpState::Missing)?;
    if holds_private(&bytes, secrets) {
        return Err(DumpState::Personal);
    }
    Ok(bytes)
}

/// The end of a plain file (not a link), at most [`MOST_BYTES`].
pub fn end_of(path: &Path) -> Option<String> {
    if !std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file()) {
        return None;
    }
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(MOST_BYTES))).ok()?;
    let mut bytes = Vec::new();
    f.take(MOST_BYTES).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    // A cut line could hold the end of a path: left out.
    Some(if len > MOST_BYTES { text.split_once('\n').map_or(String::new(), |(_, rest)| rest.to_string()) } else { text })
}

/// The newest runs' logs of `logs` with their companions, newest first, then the newest
/// preparation's.
fn runs(logs: &Path) -> Vec<(String, PathBuf)> {
    let mut out = newest(logs, "-runtime.log", RUNS);
    out.extend(newest(logs, "-prepare.log", PREPARATIONS));
    out
}

/// The `most` newest logs of `logs` whose names end in `end`, with their companions.
fn newest(logs: &Path, end: &str, most: usize) -> Vec<(String, PathBuf)> {
    let mut all: Vec<(std::time::SystemTime, String)> = std::fs::read_dir(logs)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.file_name().into_string().ok()?)))
        .filter(|(_, n)| n.ends_with(end))
        .collect();
    all.sort_by(|a, b| b.cmp(a));
    all.into_iter()
        .take(most)
        .flat_map(|(_, name)| std::iter::once(String::new()).chain(BESIDE.map(str::to_string)).map(move |end| format!("{name}{end}")))
        .map(|name| (format!("logs/{name}"), logs.join(&name)))
        .collect()
}

/// The lines of the runs' logs and exit notes that tell how they ended.
fn crash_info(texts: &[(String, String)]) -> String {
    let mut out = String::new();
    for (name, text) in texts {
        // Session history contains the key "panicked" even for normal exits.
        // Keep the full history in its own ZIP entry, never in the crash excerpt.
        if name == "sessions.json" {
            continue;
        }
        let lines: Vec<&str> = if name.ends_with(".exit.json") {
            text.lines().collect()
        } else {
            let found: Vec<&str> = text.lines().filter(|l| CRASH_MARKS.iter().any(|m| l.contains(m))).collect();
            found[found.len().saturating_sub(CRASH_LINES)..].to_vec()
        };
        if !lines.is_empty() {
            out.push_str(&format!("== {name}\n{}\n", lines.join("\n")));
        }
    }
    if out.is_empty() {
        out.push_str("Nothing about a crash found in the last runs.\n");
    }
    out
}

/// [`write_with_dump`] without its second answer.
#[cfg(test)]
pub fn write(folder: &Path, parts: &Parts, secrets: &[String], now: u64) -> Result<PathBuf, String> {
    write_with_dump(folder, parts, secrets, now).map(|(path, _)| path)
}

/// Writes `folder\VIctory Suspect Report <time>.zip`, and what became of the dump.
pub fn write_with_dump(folder: &Path, parts: &Parts, secrets: &[String], now: u64) -> Result<(PathBuf, DumpState), String> {
    let (dump, state) = match &parts.dump {
        None => (None, DumpState::NotAsked),
        Some(p) => match take_dump(p, secrets) {
            Ok(bytes) => {
                let n = bytes.len() as u64;
                (Some(bytes), DumpState::Included(n))
            }
            Err(why) => (None, why),
        },
    };
    let mut texts: Vec<(String, String)> = vec![
        ("report.md".into(), parts.summary.clone()),
        ("pc.json".into(), parts.pc.clone()),
        ("launcher-config.json".into(), parts.config.clone()),
    ];
    for (name, path) in runs(&parts.logs_dir).into_iter().chain(parts.files.iter().cloned()) {
        if let Some(text) = end_of(&path) {
            let text = if name.ends_with(".toml") { crate::redact::plain_toml(&text) } else { text };
            texts.push((name, text));
        }
    }
    texts.push(("crash.txt".into(), crash_info(&texts)));
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let path = (0..100)
        .map(|n| folder.join(format!("VIctory Suspect Report {now}-{n}.zip")))
        .find(|p| !p.exists())
        .ok_or("too many reports at once")?;
    let file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    let done = (|| -> Result<(), String> {
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, text) in &texts {
            zip.start_file(crate::redact::sanitize(name, secrets), options).map_err(|e| e.to_string())?;
            zip.write_all(crate::redact::sanitize(text, secrets).as_bytes()).map_err(|e| e.to_string())?;
        }
        if let Some(bytes) = &dump {
            zip.start_file(DUMP_ENTRY, options).map_err(|e| e.to_string())?;
            zip.write_all(bytes).map_err(|e| e.to_string())?;
        }
        zip.finish().map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(why) = done {
        let _ = std::fs::remove_file(&path);
        return Err(why);
    }
    Ok((path, state))
}

fn num(v: Option<f64>, unit: &str) -> String {
    v.map_or_else(|| "-".into(), |v| format!("{v:.1}{unit}"))
}

/// The session in short, for a forum or Discord message: no folders, no names. The headings are
/// the ones the project's log analyser reads.
pub fn text(launcher: &str, pc: &crate::gpu::Pc, s: Option<&crate::sessions::Session>, secrets: &[String]) -> String {
    let mut t = String::new();
    let card = pc.card.clone().unwrap_or_default();
    t += &format!("## Version / Versión\n- VIctory Suspect (NVIDIA Edition) {} (launcher {launcher})\n\n", s.map_or("-", |s| s.engine.as_str()));
    t += &format!("## PC / Equipo\n- GPU and driver / GPU y driver: {} {} ({} MB VRAM), driver {}\n", card.name, card.arch_name, card.vram_mb, card.driver);
    t += &format!("- CPU (cores/threads): {} ({}/{})\n- RAM / VRAM: {} MB / {} MB\n", pc.cpu, pc.cores, pc.threads, pc.ram_mb, card.vram_mb);
    t += &format!("- Windows build: {}\n- Monitor: {}x{} @ {} Hz\n\n", pc.windows, pc.width, pc.height, pc.refresh);
    let Some(s) = s else {
        t += "## Numbers / Cifras\n- (no session recorded yet / aún no hay sesiones)\n";
        return crate::redact::sanitize(&t, secrets);
    };
    t += "## Mode / Modo\n";
    for (k, v) in &s.settings {
        t += &format!("- {k} = {v}\n");
    }
    let (m, st) = (&s.summary, s.stats.clone().unwrap_or_default());
    let has = s.stats.is_some();
    let of = |v: f64| has.then_some(v);
    t += "\n## Numbers / Cifras\n";
    t += &format!("- Real FPS / FPS reales: {}\n", num(of(st.avg_fps).or(m.real_fps), ""));
    t += &format!("- In-world FPS (real) / FPS en juego (reales): {}\n", num(m.world_fps, ""));
    t += &format!("- Presented FPS / FPS presentados: {}\n", num(m.presented_fps, ""));
    t += &format!("- 1% / 0.1% low: {} / {}\n", num(of(st.low1_fps), ""), num(st.low01_fps, ""));
    t += &format!("- Frame time mean / P95 / P99: {} / {} / {}\n", num(of(st.mean_ms), " ms"), num(of(st.p95_ms), " ms"), num(of(st.p99_ms), " ms"));
    t += &format!("- CPU prepare / GPU busy / wait for the GPU: {} / {} / {}\n- Draw calls: {}\n", num(m.prep_ms, " ms"), num(m.gpu_ms, " ms"), num(m.gpu_wait_ms, " ms"), num(m.draws, ""));
    t += &format!("- VRAM peak / budget: {} MB / {} MB; shared / compartida: {} MB\n", m.vram_peak_mb, m.vram_budget_mb, m.shared_peak_mb);
    t += &format!("- Hitches (over 100 ms) / Tirones (más de 100 ms): {} ({})\n", m.hitches, m.hitches_100);
    t += &format!("- Session length / Duración de la sesión: {:.1} min\n- End / Final: {} (0x{:08X})\n", m.minutes, s.outcome, s.exit_code);
    if m.device_lost {
        t += &format!("- Device lost / Dispositivo perdido: {} (DRED: {})\n", if m.device_error.is_empty() { "yes" } else { &m.device_error }, if m.dred { "yes" } else { "no" });
    }
    t += &format!("- Streamline errors: {}\n- Log errors / Errores en el registro: {}\n\n", m.streamline_errors, m.errors);
    t += "Read by the VIctory Suspect launcher from the engine's own files. \"-\": not measured. No paths or identifiers.\n";
    crate::redact::sanitize(&t, secrets)
}

/// What must never leave in a text: the folders of the player and of the game, and the names.
pub fn secrets(home: &crate::home::Home, game_dir: &str) -> Vec<String> {
    let mut out: Vec<String> = ["USERPROFILE", "LOCALAPPDATA", "APPDATA", "USERNAME", "COMPUTERNAME", "USERDOMAIN"].iter().filter_map(|k| std::env::var(k).ok()).collect();
    out.extend([home.root.display().to_string(), home.cache().display().to_string(), crate::cachesize::toml_cache_in(&home.root).display().to_string(), game_dir.to_string()]);
    let more: Vec<String> = out.iter().flat_map(|s| [s.replace('\\', "/"), s.replace('\\', "\\\\")]).collect();
    out.extend(more);
    out.retain(|s| s.trim().len() >= 3);
    out
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_excerpt_ignores_session_history_but_keeps_log_evidence() {
        let history = ("sessions.json".to_string(), r#"[{"panicked":false},{"panicked":true}]"#.to_string());
        assert_eq!(crash_info(std::slice::from_ref(&history)), "Nothing about a crash found in the last runs.\n");
        let text = crash_info(&[
            history,
            ("logs/test-runtime.log".into(), "thread panicked at test.rs".into()),
            ("logs/test-runtime.log.exit.json".into(), r#"{"ExitCode":1}"#.into()),
        ]);
        assert!(!text.contains("sessions.json"));
        assert!(text.contains("panicked at test.rs"));
        assert!(text.contains("ExitCode"));
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("victory-suspect-report-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn read(zip: &Path) -> Vec<(String, String)> {
        let mut z = zip::ZipArchive::new(std::fs::File::open(zip).unwrap()).unwrap();
        (0..z.len())
            .map(|i| {
                let mut f = z.by_index(i).unwrap();
                let mut text = String::new();
                f.read_to_string(&mut text).unwrap();
                (f.name().to_string(), text)
            })
            .collect()
    }

    #[test]
    fn should_hold_the_runs_redacted_and_nothing_else_of_the_folder() {
        let dir = scratch("zip");
        let logs = dir.join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        // "~" is removed at run time: the source holds no text that looks like a real path.
        let log = "start C~:\\Users\\pepe\\game by PEPE-PC mail pepe@~example.org\nERROR thread panicked at host.rs\nTOKEN=abc123\n".replace('~', "");
        std::fs::write(logs.join("20261213-runtime.log"), log).unwrap();
        std::fs::write(logs.join("20261213-runtime.log.exit.json"), "{\"ExitCode\": -1073741819}").unwrap();
        std::fs::write(logs.join("20261213-prepare.log"), "prepare: timing 12 min\n").unwrap();
        // Not a run's own file: never taken.
        std::fs::write(logs.join("crash.dmp"), "memory").unwrap();
        std::fs::write(logs.join("SARC0001~abc"), "a save").unwrap();
        let parts = Parts {
            summary: "report".into(),
            pc: "{\"gpu\":\"RX 9060 XT\"}".into(),
            config: "{}".into(),
            logs_dir: logs,
            files: vec![("start-errors.txt".into(), dir.join("missing.txt"))],
            dump: None,
        };
        let zip = write(&dir.join("out"), &parts, &["PEPE-PC".to_string()], 7).unwrap();
        let entries = read(&zip);
        let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            ["report.md", "pc.json", "launcher-config.json", "logs/20261213-runtime.log", "logs/20261213-runtime.log.exit.json", "logs/20261213-prepare.log", "crash.txt"]
        );
        let all: String = entries.iter().map(|(_, t)| t.as_str()).collect();
        for leak in ["pepe", "PEPE-PC", "example.org", "abc123"] {
            assert!(!all.contains(leak), "{leak}: {all}");
        }
        assert!(all.contains("panicked at host.rs") && all.contains("-1073741819"), "{all}");
        let again = write(&dir.join("out"), &parts, &[], 7).unwrap();
        assert_ne!(zip, again, "an earlier report is never written over");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The settings file goes in readable, without the folders and names a value may hold.
    #[test]
    fn the_settings_file_goes_in_without_the_players_folders() {
        use suspect_settings_core::toml::UnifiedDoc;
        let dir = scratch("toml");
        let mut doc = UnifiedDoc::new();
        doc.set("graphics", "upscaler", "fsr");
        doc.set("suspect", "fps_mode", "on");
        // "~" is removed at run time: the source holds no text that looks like a real path.
        for (key, value) in [("SUSPECT_DLSS_PATH", "C~:\\Users\\pepe\\dlss"), ("SUSPECT_XESS_PATH", "\\Users\\pepe\\xess"), ("SUSPECT_LOG_FILE", "D~:/users/pepe/a.log"), ("SUSPECT_X_TOKEN", "abc123")] {
            doc.set("overrides", key, value.replace('~', "").as_str());
        }
        let file = dir.join("suspect.toml");
        std::fs::write(&file, doc.to_toml()).unwrap();
        let parts = Parts { summary: String::new(), pc: "{}".into(), config: "{}".into(), logs_dir: dir.join("logs"), files: vec![("suspect.toml".into(), file)], dump: None };
        let zip = write(&dir.join("out"), &parts, &[], 1).unwrap();
        let text = read(&zip).into_iter().find(|(n, _)| n == "suspect.toml").unwrap().1;
        assert!(text.contains("upscaler = \"fsr\"") && text.contains("fps_mode = \"on\"") && text.contains("SUSPECT_DLSS_PATH"), "{text}");
        for leak in ["pepe", "abc123"] {
            assert!(!text.contains(leak), "{leak}: {text}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    fn parts_with(dir: &Path, dump: Option<PathBuf>) -> Parts {
        let logs = dir.join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(dir.join("crashes.log"), "unix time 1, process 2\nsuspect: panic on thread x: C~:\\Users\\pepe\\a\n".replace('~', "")).unwrap();
        Parts {
            summary: "report".into(),
            pc: "{}".into(),
            config: "{}".into(),
            logs_dir: logs,
            files: vec![("engine/crashes.log".into(), dir.join("crashes.log"))],
            dump,
        }
    }

    fn names_of(zip: &Path) -> Vec<String> {
        let mut z = zip::ZipArchive::new(std::fs::File::open(zip).unwrap()).unwrap();
        (0..z.len()).map(|i| z.by_index(i).unwrap().name().to_string()).collect()
    }

    #[test]
    fn the_dump_goes_in_only_when_asked_and_the_log_is_redacted() {
        let dir = scratch("dump");
        let dmp = dir.join("crash.dmp");
        std::fs::write(&dmp, b"MDMP stacks and module names").unwrap();
        // Not ticked: the dump is out, the log is in and redacted.
        let (zip, state) = write_with_dump(&dir.join("out"), &parts_with(&dir, None), &[], 1).unwrap();
        assert_eq!(state, DumpState::NotAsked);
        assert!(!names_of(&zip).iter().any(|n| n.ends_with(".dmp")), "{:?}", names_of(&zip));
        let log = read(&zip).into_iter().find(|(n, _)| n == "engine/crashes.log").unwrap().1;
        assert!(log.contains("panic") && !log.contains("pepe"), "{log}");
        // Ticked: the dump is in under a fixed name, not its real path.
        let (zip, state) = write_with_dump(&dir.join("out"), &parts_with(&dir, Some(dmp.clone())), &[], 1).unwrap();
        assert_eq!(state, DumpState::Included(28));
        let names = names_of(&zip);
        assert!(names.contains(&DUMP_ENTRY.to_string()), "{names:?}");
        assert!(!names.iter().any(|n| n.contains(&dir.display().to_string())));
        // Ticked, none there.
        let (zip, state) = write_with_dump(&dir.join("out"), &parts_with(&dir, Some(dir.join("none.dmp"))), &[], 1).unwrap();
        assert_eq!(state, DumpState::Missing);
        assert!(!names_of(&zip).iter().any(|n| n.ends_with(".dmp")));
        // Ticked, but it holds the user's name (as UTF-16 too): left out.
        let wide: Vec<u8> = "PEPE-PC".encode_utf16().flat_map(u16::to_le_bytes).collect();
        std::fs::write(&dmp, [b"MDMP".as_slice(), wide.as_slice()].concat()).unwrap();
        let (zip, state) = write_with_dump(&dir.join("out"), &parts_with(&dir, Some(dmp)), &["pepe-pc".to_string()], 1).unwrap();
        assert_eq!(state, DumpState::Personal);
        assert!(!names_of(&zip).iter().any(|n| n.ends_with(".dmp")));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn private_text_is_found_in_bytes_in_both_widths() {
        assert!(holds_private(b"xxCOMPUTER-1xx", &["computer-1".to_string()]));
        assert!(!holds_private(b"nothing here", &["computer-1".to_string()]));
        assert!(!holds_private(b"abc", &["ab".to_string()]), "short values are not looked for");
    }
}
