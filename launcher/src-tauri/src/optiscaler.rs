// SPDX-License-Identifier: GPL-3.0-or-later
//! Offline configuration only. No plugin loading or changes to the engine's own upscalers.
use std::ops::Range;
use std::path::Path;

const CHOICES: &[&str] = &["auto", "dlss", "xess", "ffx", "fsr21", "fsr22"];
const INI: &str = "OptiScaler.ini";
const BACKUP: &str = "OptiScaler.ini.suspect-backup";

#[derive(serde::Serialize)]
pub struct Selection {
    pub tag: String,
    pub current: String,
}

fn regular(path: &Path, dir: bool) -> bool {
    let Ok(meta) = path.symlink_metadata() else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    if dir {
        meta.is_dir()
    } else {
        meta.is_file() && meta.len() <= 1024 * 1024
    }
}

// A unique, supported value only. Retain the original encoding, whitespace, comments and line endings.
fn slot(text: &str) -> Option<Range<usize>> {
    let mut section = false;
    let mut found = None;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let field = line.split([';', '#']).next()?.trim();
        if field.starts_with('[') {
            section = field.eq_ignore_ascii_case("[Upscalers]");
        } else if section {
            let Some((key, raw)) = field.split_once('=') else {
                continue;
            };
            if !key.trim().eq_ignore_ascii_case("Dx12Upscaler") {
                continue;
            }
            let value = raw.trim();
            if found.is_some() || !CHOICES.iter().any(|k| k.eq_ignore_ascii_case(value)) {
                return None;
            }
            let start = value.as_ptr() as usize - text.as_ptr() as usize;
            found = Some(start..start + value.len());
        }
    }
    found
}

fn read(root: &Path) -> Option<(String, Range<usize>)> {
    let file = root.join(INI);
    if !regular(root, true) || !regular(&file, false) {
        return None;
    }
    let text = std::fs::read_to_string(file).ok()?;
    let range = slot(&text)?;
    Some((text, range))
}

pub fn selection(root: &Path, tag: &str) -> Option<Selection> {
    let (text, range) = read(root)?;
    Some(Selection {
        tag: tag.to_string(),
        current: text[range].to_ascii_lowercase(),
    })
}

pub fn set(root: &Path, current: &str, next: &str) -> Result<(), String> {
    use std::io::Write;
    let Some((mut text, range)) = read(root) else {
        return Err("opti_changed".into());
    };
    if !CHOICES.contains(&next) || !text[range.clone()].eq_ignore_ascii_case(current) {
        return Err("opti_changed".into());
    }
    if current.eq_ignore_ascii_case(next) {
        return Ok(());
    }
    let backup = root.join(BACKUP);
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&backup)
    {
        Ok(mut f) => {
            if f.write_all(text.as_bytes())
                .and_then(|_| f.sync_all())
                .is_err()
            {
                drop(f);
                let _ = std::fs::remove_file(backup);
                return Err("opti_backup".into());
            }
        }
        Err(e)
            if e.kind() == std::io::ErrorKind::AlreadyExists
                && regular(&backup, false)
                && std::fs::read_to_string(&backup)
                    .ok()
                    .is_some_and(|s| slot(&s).is_some()) => {}
        _ => return Err("opti_backup".into()),
    }
    let file = root.join(INI);
    if !regular(&file, false) || std::fs::read_to_string(&file).ok().as_ref() != Some(&text) {
        return Err("opti_changed".into());
    }
    text.replace_range(range, next);
    crate::home::write_atomic(&file, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_unique_known_dx12_entry_is_editable() {
        for t in [
            "[Other]\nDx12Upscaler=auto",
            "[Upscalers]\nDx12Upscaler=custom",
            "[Upscalers]\nDx12Upscaler=xess\nDx12Upscaler=dlss",
            "[Upscalers]\n;Dx12Upscaler=auto",
        ] {
            assert!(slot(t).is_none());
        }
    }
    #[test]
    fn retains_first_backup_and_does_not_change_other_graphics_settings() {
        let root = std::env::temp_dir().join(format!(
            "suspect-optiscaler-test-{}-{}",
            std::process::id(),
            crate::home::now()
        ));
        std::fs::create_dir(&root).unwrap();
        let ini = root.join(INI);
        assert!(selection(&root, "test").is_none());
        let before = "\u{feff}[Upscalers]\r\nDx11Upscaler=auto\r\n dx12upscaler = Auto ; GPU\r\n[FG]\r\nEnabled=false\r\n";
        std::fs::write(&ini, before).unwrap();
        assert_eq!(selection(&root, "test").unwrap().current, "auto");
        assert!(set(&root, "auto", "bad\nkey").is_err());
        assert!(set(&root, "dlss", "xess").is_err());
        set(&root, "auto", "xess").unwrap();
        set(&root, "xess", "ffx").unwrap();
        assert_eq!(
            std::fs::read_to_string(&ini).unwrap(),
            before.replace("Auto", "ffx")
        );
        assert_eq!(std::fs::read_to_string(root.join(BACKUP)).unwrap(), before);
        std::fs::remove_file(ini).unwrap();
        std::fs::remove_file(root.join(BACKUP)).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
