// SPDX-License-Identifier: GPL-3.0-or-later
//! Where the engine's cache is: `suspect-cache` in our own folder, or inside a folder the player
//! chose (a drive with more room). Never another edition's cache.

use crate::home::{CACHE_FOLDER, TOML_CACHE_FOLDER};
use std::path::{Path, PathBuf};

const CACHE_CHOICE: &str = "cache-folder.txt";

pub fn engine_cache_in(root: &Path) -> PathBuf {
    custom_cache(root).unwrap_or_else(|| root.join(CACHE_FOLDER))
}

/// The cache of the engines after 2.0.0-beta, beside the earlier ones': the same folders inside, with other files.
pub fn toml_cache_in(root: &Path) -> PathBuf {
    engine_cache_in(root).with_file_name(TOML_CACHE_FOLDER)
}

/// The `suspect-cache` folder inside the one chosen; `None` when not chosen, or its drive is gone.
pub fn custom_cache(root: &Path) -> Option<PathBuf> {
    let path = PathBuf::from(std::fs::read_to_string(root.join(CACHE_CHOICE)).ok()?.trim());
    (path.is_absolute() && path.file_name().is_some_and(|n| n == CACHE_FOLDER) && path.parent().is_some_and(Path::is_dir)).then_some(path)
}

/// Notes (or, with `None`, forgets) the folder the player chose for the engine's cache.
pub fn choose_cache(root: &Path, folder: Option<&Path>) -> Result<(), String> {
    let note = root.join(CACHE_CHOICE);
    let Some(folder) = folder else {
        return match std::fs::remove_file(&note) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    };
    if !folder.is_absolute() || !folder.is_dir() {
        return Err("that folder does not exist".into());
    }
    let own = if folder.file_name().is_some_and(|n| n == CACHE_FOLDER) { folder.to_path_buf() } else { folder.join(CACHE_FOLDER) };
    std::fs::create_dir_all(&own).map_err(|e| format!("cannot write there: {e}"))?;
    crate::home::write_atomic(&note, own.display().to_string().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_folder_gets_its_own_cache_and_can_be_forgotten() {
        let s = crate::home::scratch::Scratch::new("cache-choice");
        let (root, other) = (s.0.root.join("home"), s.0.root.join("other"));
        std::fs::create_dir_all(&other).unwrap();
        assert_eq!(engine_cache_in(&root), root.join(CACHE_FOLDER));
        choose_cache(&root, Some(&other)).unwrap();
        assert_eq!(engine_cache_in(&root), other.join(CACHE_FOLDER));
        choose_cache(&root, None).unwrap();
        choose_cache(&root, None).unwrap();
        assert_eq!(engine_cache_in(&root), root.join(CACHE_FOLDER));
        assert!(choose_cache(&root, Some(&s.0.root.join("missing"))).is_err());
    }
}
