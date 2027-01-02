// SPDX-License-Identifier: GPL-3.0-or-later
//! What the player's Discord profile shows while the game runs, and the words spoken with the Discord app
//! for it. The launcher writes the card, the engine shows it (`scuba_hle::discord`): a file of two lines, the
//! number of the Discord application and the activity as JSON, where [`STARTED`] stands for the time
//! the game began. The launcher's setting decides what is in it; nothing here reads the game.

/// Names the card's file to the engine.
pub const CARD: &str = "SCUBA_DISCORD_CARD";

/// Discord's own entry for Grand Theft Auto VI in its public list of games (`/api/v9/applications/detectable`).
/// It names no program to look for, so Discord never finds the game by itself. Its name and icon come from Discord.
pub const GAME: u64 = 1_445_160_676_522_856_458;

/// In the activity, in place of the second the game began.
pub const STARTED: &str = "\"@started\"";

/// The game as Discord shows any other that it finds by itself: its name, its icon and the time.
pub const OFFICIAL: &str = r#"{"timestamps":{"start":"@started"},"instance":false}"#;

/// A file longer than this is no card.
pub const MOST: usize = 8192;
/// The longest answer read from the Discord app.
const FRAME_MOST: u32 = 1 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub application: u64,
    pub activity: String,
}

impl Default for Card {
    fn default() -> Self {
        Self { application: GAME, activity: OFFICIAL.into() }
    }
}

impl Card {
    /// The card in a file's text; `None` for anything else.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        if text.len() > MOST {
            return None;
        }
        let mut lines = text.lines();
        let number = lines.next()?;
        let activity = lines.next()?;
        let canonical = (17..=20).contains(&number.len()) && !number.starts_with('0') && number.bytes().all(|b| b.is_ascii_digit());
        let whole = activity.starts_with('{') && activity.ends_with('}') && lines.next().is_none();
        (canonical && whole).then(|| Some(Self { application: number.parse().ok()?, activity: activity.into() })).flatten()
    }

    #[must_use]
    pub fn write(&self) -> String {
        format!("{}\n{}\n", self.application, self.activity)
    }
}

/// Kinds of message, as the Discord app numbers them.
pub const HANDSHAKE: u32 = 0;
pub const FRAME: u32 = 1;
pub const CLOSE: u32 = 2;
pub const PING: u32 = 3;
pub const PONG: u32 = 4;

/// One message as it goes through the pipe.
#[must_use]
pub fn message(kind: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend(kind.to_le_bytes());
    out.extend(u32::try_from(payload.len()).unwrap_or(u32::MAX).to_le_bytes());
    out.extend(payload);
    out
}

#[must_use]
pub fn hello(application: u64) -> Vec<u8> {
    message(HANDSHAKE, format!(r#"{{"v":1,"client_id":"{application}"}}"#).as_bytes())
}

/// Shows `activity` for the process `pid` (`None`: nothing any more). `turn` tells its answer from others.
#[must_use]
pub fn show(pid: u32, activity: Option<&str>, started: u64, turn: u32) -> Vec<u8> {
    let activity = activity.map_or_else(|| "null".into(), |a| a.replace(STARTED, &started.to_string()));
    message(FRAME, format!(r#"{{"cmd":"SET_ACTIVITY","args":{{"pid":{pid},"activity":{activity}}},"nonce":"{turn}"}}"#).as_bytes())
}

/// Takes the first whole message off `got`. `Ok(None)`: the rest of it is still to come; `Err`: this is no Discord.
pub fn take(got: &mut Vec<u8>) -> Result<Option<(u32, Vec<u8>)>, ()> {
    let Some(head) = got.first_chunk::<8>() else { return Ok(None) };
    let word = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
    let (kind, long) = (word(0), word(4));
    if kind > PONG || long > FRAME_MOST {
        return Err(());
    }
    let end = 8 + long as usize;
    if got.len() < end {
        return Ok(None);
    }
    let payload = got[8..end].to_vec();
    got.drain(..end);
    Ok(Some((kind, payload)))
}

/// What an answer says. Only its event is looked at: the player's account is in some of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    Ready,
    Refused,
    Other,
}

#[must_use]
pub fn said(payload: &[u8]) -> Said {
    let has = |event: &str| payload.windows(event.len()).any(|w| w == event.as_bytes());
    if has(r#""evt":"READY""#) {
        Said::Ready
    } else if has(r#""evt":"ERROR""#) {
        Said::Refused
    } else {
        Said::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_comes_back_as_it_was_written_and_nothing_else_is_one() {
        let card = Card::default();
        assert_eq!(Card::read(&card.write()), Some(card.clone()));
        assert_eq!(Card::read(&card.write().replace('\n', "\r\n")), Some(card));
        let many = format!("{GAME}\n{{{}}}\n", " ".repeat(MOST));
        for bad in ["", "1445160676522856458", "1445160676522856458\n", "144\n{}\n", "01445160676522856458\n{}\n", "99999999999999999999\n{}\n", "1445160676522856458\n[]\n", "1445160676522856458\n{}\n{}\n", &many] {
            assert_eq!(Card::read(bad), None, "{:.40}", bad);
        }
    }

    #[test]
    fn the_time_the_game_began_is_a_number_in_the_message() {
        let sent = show(7, Some(OFFICIAL), 1_800_000_000, 3);
        let (kind, body) = take(&mut sent.clone()).unwrap().unwrap();
        assert_eq!(kind, FRAME);
        assert_eq!(body, br#"{"cmd":"SET_ACTIVITY","args":{"pid":7,"activity":{"timestamps":{"start":1800000000},"instance":false}},"nonce":"3"}"#);
        let (_, body) = take(&mut show(7, None, 0, 4)).unwrap().unwrap();
        assert!(String::from_utf8(body).unwrap().contains(r#""activity":null"#));
    }

    #[test]
    fn messages_are_taken_whole_however_they_arrive() {
        let all = [message(PING, b"x"), message(FRAME, br#"{"evt":"READY"}"#)].concat();
        let (mut got, mut found) = (Vec::new(), Vec::new());
        for byte in all {
            got.push(byte);
            while let Some(one) = take(&mut got).unwrap() {
                found.push(one);
            }
        }
        assert_eq!(found, [(PING, b"x".to_vec()), (FRAME, br#"{"evt":"READY"}"#.to_vec())]);
        assert!(got.is_empty());
        assert_eq!(take(&mut b"HTTP/1.1 200 OK".to_vec()), Err(()));
    }

    #[test]
    fn answers() {
        assert_eq!(said(br#"{"cmd":"DISPATCH","data":{},"evt":"READY","nonce":null}"#), Said::Ready);
        assert_eq!(said(br#"{"cmd":"SET_ACTIVITY","data":{"code":4000},"evt":"ERROR","nonce":"1"}"#), Said::Refused);
        assert_eq!(said(br#"{"cmd":"SET_ACTIVITY","data":{"name":"ERROR"},"evt":null,"nonce":"1"}"#), Said::Other);
    }
}
