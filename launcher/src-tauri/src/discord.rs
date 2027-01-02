// SPDX-License-Identifier: GPL-3.0-or-later
//! What the player's Discord profile shows while they play: the game as Discord lists it, one of the jokes of
//! `ui/discord.js`, or a card of the player's own. This program writes it to a file, and the engine shows it
//! (`scuba_settings_core::discord`), also when it changes during a game. The pictures the window shows of it are
//! read here, because its page loads nothing from other places.

use crate::home::{self, Home};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use scuba_settings_core::discord as card;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::path::PathBuf;

/// "Playing", "Listening to", "Watching" and "Competing in", as Discord numbers them.
const KINDS: [u8; 4] = [0, 2, 3, 5];
/// The most Discord takes of a line, counted in UTF-16 units, and of an address.
const LINE: usize = 128;
const ADDRESS: usize = 256;
/// A picture for the window is not larger.
const PICTURE_MOST: usize = 10 << 20;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Card {
    pub kind: u8,
    pub name: String,
    pub details: String,
    pub state: String,
    /// The large picture and the small one over its corner, with what is said under the pointer.
    pub image: String,
    pub image_text: String,
    pub badge: String,
    pub badge_text: String,
    /// The time played is not shown.
    pub no_time: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Presence {
    /// "" (the game as Discord lists it), "joke" or "own".
    pub mode: String,
    /// The joke's name in the window, and its card.
    pub joke: String,
    pub joke_card: Card,
    pub own: Card,
    /// The player was told where their pictures go.
    pub told: bool,
}

fn line(text: &str) -> String {
    let mut left = LINE;
    let plain: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let cut: String = plain.trim().chars().take_while(|c| left.checked_sub(c.len_utf16()).map(|n| left = n).is_some()).collect();
    cut.trim_end().into()
}

/// A picture's address that Discord can read; empty for any other.
fn address(text: &str) -> String {
    let fine = reqwest::Url::parse(text.trim()).ok().filter(|u| u.scheme() == "https" && u.host_str().is_some_and(|h| h.contains('.')) && u.username().is_empty() && u.password().is_none());
    fine.map(String::from).filter(|u| u.len() <= ADDRESS).unwrap_or_default()
}

impl Card {
    fn clean(&mut self) {
        if !KINDS.contains(&self.kind) {
            self.kind = 0;
        }
        for text in [&mut self.name, &mut self.details, &mut self.state, &mut self.image_text, &mut self.badge_text] {
            *text = line(text);
        }
        for picture in [&mut self.image, &mut self.badge] {
            *picture = address(picture);
        }
    }

    /// As the Discord app is told. An empty line is left out, as it refuses the card for one.
    fn activity(&self) -> Value {
        let mut all = Map::from_iter([("type".to_string(), json!(self.kind)), ("instance".into(), json!(false))]);
        // It also refuses a line of a single character.
        let said = |text: &str| if text.encode_utf16().count() == 1 { format!("{text}\u{200b}") } else { text.to_string() };
        for (key, text) in [("name", &self.name), ("details", &self.details), ("state", &self.state)] {
            if !text.is_empty() {
                all.insert(key.into(), said(text).into());
            }
        }
        let mut pictures = Map::new();
        // The small picture is only drawn on a large one.
        for (size, picture, text) in [("large", &self.image, &self.image_text), ("small", &self.badge, &self.badge_text)] {
            if !self.image.is_empty() && !picture.is_empty() {
                pictures.insert(format!("{size}_image"), picture.as_str().into());
                if !text.is_empty() {
                    pictures.insert(format!("{size}_text"), said(text).into());
                }
            }
        }
        if !pictures.is_empty() {
            all.insert("assets".into(), pictures.into());
        }
        if !self.no_time {
            all.insert("timestamps".into(), json!({ "start": card::STARTED.trim_matches('"') }));
        }
        all.into()
    }
}

impl Presence {
    /// What the window sent, as it can be kept.
    pub fn clean(&mut self) {
        if !["joke", "own"].contains(&self.mode.as_str()) {
            self.mode.clear();
        }
        self.joke = line(&self.joke);
        self.joke_card.clean();
        self.own.clean();
    }

    fn card(&self) -> card::Card {
        let chosen = match self.mode.as_str() {
            "joke" => &self.joke_card,
            "own" => &self.own,
            _ => return card::Card::default(),
        };
        // A settings file changed by hand did not come through the window.
        let mut chosen = chosen.clone();
        chosen.clean();
        card::Card { application: card::GAME, activity: chosen.activity().to_string() }
    }
}

pub fn file(home: &Home) -> PathBuf {
    home.launcher().join("discord-card.txt")
}

/// Writes the card for the engine, when it is another than the one there.
pub fn settle(home: &Home, presence: &Presence) -> Result<(), String> {
    let (to, text) = (file(home), presence.card().write());
    if std::fs::read_to_string(&to).is_ok_and(|old| old == text) {
        return Ok(());
    }
    home::write_atomic(&to, text.as_bytes())
}

/// The kind of a picture that Discord shows, by its first bytes.
fn kind_of(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(concat!("Scuba-Launcher/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .referer(false)
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())
}

async fn read(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    let mut answer = client.get(url).send().await.map_err(|_| "offline")?;
    if !answer.status().is_success() {
        return Err(format!("server:{}", answer.status().as_u16()));
    }
    let mut out = Vec::new();
    while let Some(part) = answer.chunk().await.map_err(|_| "offline")? {
        out.extend_from_slice(&part);
        if out.len() > PICTURE_MOST {
            return Err("picture_large".into());
        }
    }
    Ok(out)
}

/// The address of the game's icon at Discord, from what it says of the game to everyone.
fn icon_of(said: &[u8]) -> Option<String> {
    let said: Value = serde_json::from_slice(said).ok()?;
    let icon = said["icon"].as_str().filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))?;
    Some(format!("https://cdn.discordapp.com/app-icons/{}/{icon}.png?size=256", card::GAME))
}

/// A picture for the window's own page, as a `data:` address. Empty `url`: the game's icon at Discord.
pub async fn picture(url: &str) -> Result<String, String> {
    let client = client()?;
    let from = if url.is_empty() {
        let said = read(&client, &format!("https://discord.com/api/v9/applications/{}/rpc", card::GAME)).await?;
        icon_of(&said).ok_or("picture_wrong")?
    } else {
        Some(address(url)).filter(|a| !a.is_empty()).ok_or("picture_address")?
    };
    let bytes = read(&client, &from).await?;
    let kind = kind_of(&bytes).ok_or("picture_wrong")?;
    Ok(format!("data:{kind};base64,{}", STANDARD.encode(bytes)))
}

/// The host of the player's own pictures: it asks for no account, and Discord can read what is there.
const HOST: &str = "https://catbox.moe/user/api.php";
const HOSTED: &str = "https://files.catbox.moe/";
const UPLOAD_MOST: usize = 8 << 20;

/// What the host answered, when it is the address of a picture there.
fn hosted(answer: &str) -> Option<String> {
    let name = answer.trim().strip_prefix(HOSTED)?;
    let plain = name.len() <= 64 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.');
    (plain && !name.is_empty()).then(|| format!("{HOSTED}{name}"))
}

/// Uploads a picture, which makes it public. Only after the player agreed in the window.
pub async fn upload(picture: &str) -> Result<String, String> {
    if picture.len() > UPLOAD_MOST / 3 * 4 + 4 {
        return Err("picture_large".into());
    }
    let bytes = STANDARD.decode(picture).map_err(|_| "picture_wrong")?;
    let kind = kind_of(&bytes).ok_or("picture_wrong")?;
    // Not the file's own name: it could say something of the player.
    let part = reqwest::multipart::Part::bytes(bytes).file_name(kind.replace('/', ".")).mime_str(kind).map_err(|e| e.to_string())?;
    let form = reqwest::multipart::Form::new().text("reqtype", "fileupload").part("fileToUpload", part);
    let answer = client()?.post(HOST).timeout(std::time::Duration::from_secs(60)).multipart(form).send().await.map_err(|_| "offline")?;
    if !answer.status().is_success() {
        return Err("upload_failed".into());
    }
    hosted(&answer.text().await.map_err(|_| "offline")?).ok_or_else(|| "upload_failed".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn own(card: Card) -> Presence {
        Presence { mode: "own".into(), own: card, ..Presence::default() }
    }

    #[test]
    fn nothing_chosen_is_the_game_as_discord_lists_it() {
        assert_eq!(Presence::default().card(), card::Card::default());
        let mut odd = Presence { mode: "something".into(), ..Presence::default() };
        odd.clean();
        assert_eq!(odd, Presence::default());
    }

    #[test]
    fn a_card_says_only_what_was_written() {
        let mut p = own(Card { name: " My\ngame ".into(), details: "x".into(), image: "https://example.com/a.png".into(), badge: "http://example.com/b.png".into(), badge_text: "left out".into(), kind: 9, ..Card::default() });
        p.clean();
        let said: Value = serde_json::from_str(&p.card().activity).unwrap();
        assert_eq!(said, json!({ "type": 0, "instance": false, "name": "My game", "details": "x\u{200b}", "assets": { "large_image": "https://example.com/a.png" }, "timestamps": { "start": "@started" } }));
        let none = own(Card { no_time: true, badge: "https://example.com/b.png".into(), ..Card::default() });
        assert_eq!(serde_json::from_str::<Value>(&none.card().activity).unwrap(), json!({ "type": 0, "instance": false }), "no small picture without a large one");
    }

    /// The longest card of the widest letters still is one to the engine, and its time a number.
    #[test]
    fn the_engine_reads_every_card() {
        let long = "\"\\🤿".repeat(200);
        let url = format!("https://example.com/{}", "a".repeat(236));
        let mut p = own(Card { name: long.clone(), details: long.clone(), state: long.clone(), image: url.clone(), image_text: long.clone(), badge: url, badge_text: long, ..Card::default() });
        p.clean();
        assert!(p.own.name.encode_utf16().count() <= LINE && !p.own.badge.is_empty());
        let s = home::scratch::Scratch::new("discord");
        settle(&s.0, &p).unwrap();
        let read = card::Card::read(&std::fs::read_to_string(file(&s.0)).unwrap()).expect("a card");
        assert_eq!(read, p.card());
        assert!(read.activity.contains(&format!("\"start\":{}", card::STARTED)));
    }

    #[test]
    fn addresses() {
        for bad in ["", "example.com/a.png", "http://example.com/a.png", "file:///c:/a.png", "https://localhost/a.png", "https://me:secret@example.com/a.png", "javascript:1"] {
            assert_eq!(address(bad), "", "{bad}");
        }
        assert_eq!(address(&format!("https://example.com/{}", "a".repeat(300))), "");
        assert_eq!(address(" https://example.com/a b.png "), "https://example.com/a%20b.png");
        assert_eq!(icon_of(br#"{"icon":"ab12"}"#).unwrap(), "https://cdn.discordapp.com/app-icons/1445160676522856458/ab12.png?size=256");
        assert_eq!(icon_of(br#"{"icon":"../x"}"#), None);
        assert_eq!(hosted("https://files.catbox.moe/ab12.png\n").unwrap(), "https://files.catbox.moe/ab12.png");
        assert!(["", "https://files.catbox.moe/", "https://files.catbox.moe/../a", "https://example.com/a.png", "No request type given."].iter().all(|a| hosted(a).is_none()));
        assert!(kind_of(b"<svg").is_none() && kind_of(b"\x89PNG\r\n").is_some());
    }

    /// Discord reads the jokes' pictures from this repository: each is there under the name the window gives it.
    #[test]
    fn every_joke_has_its_picture() {
        let script = include_str!("../../ui/discord.js");
        let names: Vec<&str> = script.split("picture: '").skip(1).filter_map(|rest| rest.split('\'').next()).collect();
        assert!(names.len() >= 8, "{names:?}");
        for name in names {
            let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../ui/joke-{name}.png"));
            assert_eq!(kind_of(&std::fs::read(&at).unwrap_or_default()), Some("image/png"), "{}", at.display());
        }
        assert!(script.contains("https://raw.githubusercontent.com/scuba0620/scuba-launcher/main/launcher/ui/joke-"));
    }
}
