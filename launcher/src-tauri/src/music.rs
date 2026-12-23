// SPDX-License-Identifier: GPL-3.0-or-later
//! The launcher's music: one song of the player's own, kept as a copy in `launcher\music`, so that it still plays
//! when the file it came from is moved. The launcher brings no song and sends none anywhere.

use crate::home::Home;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// What the window plays by itself, and how it is told what it is.
const KINDS: &[(&str, &str)] = &[
    ("mp3", "audio/mpeg"),
    ("m4a", "audio/mp4"),
    ("ogg", "audio/ogg"),
    ("opus", "audio/ogg"),
    ("flac", "audio/flac"),
    ("wav", "audio/wav"),
];
/// The largest file taken: the window holds a whole song in memory.
const MOST: u64 = 100 << 20;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Song {
    /// The file's name without its ending.
    name: String,
    kind: &'static str,
    /// The second it starts at, each time round.
    from: u32,
    /// The window offers no other song: whoever set up this launcher put `fixed.txt` beside it.
    fixed: bool,
}

fn folder(home: &Home) -> PathBuf {
    home.launcher().join("music")
}

fn kind(path: &Path) -> Option<&'static str> {
    let ending = path.extension()?.to_str()?;
    KINDS.iter().find(|(e, _)| ending.eq_ignore_ascii_case(e)).map(|&(_, k)| k)
}

fn named(path: &Path) -> Option<Song> {
    Some(Song { name: path.file_stem()?.to_string_lossy().into_owned(), kind: kind(path)?, from: 0, fixed: false })
}

/// Beside the song: the second it starts at.
fn start(home: &Home) -> PathBuf {
    folder(home).join("start.txt")
}

/// The songs in the folder, the last one put there first. There is one, but for a change cut short.
fn kept(home: &Home) -> Vec<PathBuf> {
    let mut songs: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(folder(home))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| kind(&e.path()).is_some())
        .filter_map(|e| e.metadata().ok().filter(|m| m.is_file()).and_then(|m| m.created().ok()).map(|t| (t, e.path())))
        .collect();
    songs.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
    songs.into_iter().map(|(_, p)| p).collect()
}

pub fn song(home: &Home) -> Option<Song> {
    let from = std::fs::read_to_string(start(home)).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
    kept(home).first().and_then(|p| named(p)).map(|s| Song { from, fixed: folder(home).join("fixed.txt").is_file(), ..s })
}

/// Has the song start at this second from now on.
pub fn start_at(home: &Home, second: u32) -> Result<(), String> {
    kept(home).first().ok_or("song_gone")?;
    crate::home::write_atomic(&start(home), second.to_string().as_bytes())
}

/// The whole song, for the window to play.
pub fn bytes(home: &Home) -> Result<Vec<u8>, String> {
    std::fs::read(kept(home).first().ok_or("song_gone")?).map_err(|e| e.to_string())
}

/// Takes a copy of the player's file; theirs stays as it is. The copy of the song before goes.
pub fn choose(home: &Home, from: &Path) -> Result<Song, String> {
    let song = named(from).ok_or("song_kind")?;
    let size = std::fs::metadata(from).ok().filter(|m| m.is_file()).ok_or("song_gone")?.len();
    if size == 0 || size > MOST {
        return Err("song_size".into());
    }
    let to = folder(home).join(from.file_name().ok_or("song_gone")?);
    let before = kept(home);
    let same = |a: &Path, b: &Path| a.canonicalize().ok().is_some_and(|a| b.canonicalize().ok() == Some(a));
    // The very copy that plays, chosen again.
    if before.first().is_some_and(|b| same(from, b)) {
        return self::song(home).ok_or_else(|| "song_gone".into());
    }
    crate::home::write_atomic(&to, &std::fs::read(from).map_err(|e| e.to_string())?)?;
    // Windows takes `Song.mp3` and `song.mp3` for one file: the one just written stays.
    for old in before.iter().filter(|b| !same(b, &to)) {
        let _ = std::fs::remove_file(old);
    }
    // The second was the other song's.
    let _ = std::fs::remove_file(start(home));
    Ok(song)
}

/// Takes the copy away. The player's own file is elsewhere.
pub fn remove(home: &Home) -> Result<(), String> {
    kept(home).iter().try_for_each(|p| std::fs::remove_file(p).map_err(|e| e.to_string()))?;
    let _ = std::fs::remove_file(start(home));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_players_song_is_copied_and_theirs_stays() {
        let s = crate::home::scratch::Scratch::new("music");
        let home = &s.0;
        assert_eq!(song(home), None);
        assert_eq!(bytes(home), Err("song_gone".into()));
        let theirs = home.root.join("theirs");
        std::fs::create_dir_all(&theirs).unwrap();
        let (one, two) = (theirs.join("Una canción.MP3"), theirs.join("two.ogg"));
        std::fs::write(&one, b"one").unwrap();
        std::fs::write(&two, b"second").unwrap();

        let first = choose(home, &one).unwrap();
        assert_eq!((first.name.as_str(), first.kind), ("Una canción", "audio/mpeg"));
        assert_eq!(song(home), Some(first.clone()));
        assert_eq!(bytes(home).unwrap(), b"one");
        // Chosen again, from its own folder: it stays.
        assert_eq!(choose(home, &kept(home)[0]).unwrap(), first);
        assert_eq!(bytes(home).unwrap(), b"one");

        // The same name in other letters is one file to Windows: the new song stays.
        let small = theirs.join("two").join("una canción.mp3");
        std::fs::create_dir_all(small.parent().unwrap()).unwrap();
        std::fs::write(&small, b"again").unwrap();
        choose(home, &small).unwrap();
        assert_eq!((kept(home).len(), bytes(home).unwrap().as_slice()), (1, b"again".as_slice()));

        // Another one takes its place, and the player's files are as they were.
        assert_eq!(choose(home, &two).unwrap().kind, "audio/ogg");
        assert_eq!((kept(home).len(), bytes(home).unwrap().as_slice()), (1, b"second".as_slice()));
        remove(home).unwrap();
        assert_eq!(song(home), None);
        assert_eq!((std::fs::read(&one).unwrap(), std::fs::read(&two).unwrap()), (b"one".to_vec(), b"second".to_vec()));
    }

    #[test]
    fn the_second_it_starts_at_stays_with_its_song() {
        let s = crate::home::scratch::Scratch::new("music-start");
        let home = &s.0;
        assert_eq!(start_at(home, 170), Err("song_gone".into()));
        let (one, two) = (home.root.join("one.mp3"), home.root.join("two.mp3"));
        std::fs::write(&one, b"one").unwrap();
        std::fs::write(&two, b"two").unwrap();
        assert_eq!(choose(home, &one).unwrap().from, 0);
        start_at(home, 170).unwrap();
        assert_eq!(song(home).unwrap().from, 170);
        assert!(!song(home).unwrap().fixed);
        std::fs::write(folder(home).join("fixed.txt"), "").unwrap();
        assert!(song(home).unwrap().fixed && kept(home).len() == 1);
        // The copy chosen again keeps it, and what is no number is the start of the song.
        assert_eq!(choose(home, &kept(home)[0]).unwrap().from, 170);
        std::fs::write(start(home), "soon").unwrap();
        assert_eq!(song(home).unwrap().from, 0);
        // Another song starts at its own start, and nothing stays once it is taken away.
        start_at(home, 170).unwrap();
        assert_eq!(choose(home, &two).unwrap().from, 0);
        assert_eq!(song(home).unwrap().from, 0);
        start_at(home, 5).unwrap();
        remove(home).unwrap();
        assert!(song(home).is_none() && !start(home).exists());
    }

    #[test]
    fn what_is_no_song_is_refused_and_the_one_there_stays() {
        let s = crate::home::scratch::Scratch::new("music-refused");
        let home = &s.0;
        let good = home.root.join("good.mp3");
        std::fs::write(&good, b"good").unwrap();
        choose(home, &good).unwrap();
        for (name, content, why) in [("a.exe", b"x".as_slice(), "song_kind"), ("noending", b"x", "song_kind"), ("empty.mp3", b"", "song_size")] {
            let file = home.root.join(name);
            std::fs::write(&file, content).unwrap();
            assert_eq!(choose(home, &file), Err(why.into()), "{name}");
        }
        assert_eq!(choose(home, &home.root.join("not there.mp3")), Err("song_gone".into()));
        assert_eq!(choose(home, &home.root), Err("song_kind".into()));
        assert_eq!(bytes(home).unwrap(), b"good");
    }
}
