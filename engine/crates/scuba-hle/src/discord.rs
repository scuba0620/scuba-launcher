// SPDX-License-Identifier: GPL-3.0-or-later
//! Discord Rich Presence: shows on the player's Discord profile what the launcher's card says
//! (`scuba_settings_core::discord`), or without one Grand Theft Auto VI as Discord lists it. A thread of its own
//! speaks with the Discord app of this PC through its local pipe (`\\.\pipe\discord-ipc-N`) and with nothing else. It
//! reads nothing of the game, and nothing of what Discord says about the account is kept or logged.
//!
//! `[scuba] discord_presence` turns it on and off while the title runs ([`start`]); `SCUBA_DISCORD_PRESENCE` wins
//! over it. A card changed in the launcher is shown within seconds. Discord takes the card down by itself
//! when this process ends.

use scuba_settings_core::discord::{self, Card, Said};
use std::fs::File;
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Once, OnceLock};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::System::Pipes::PeekNamedPipe;

static ON: AtomicBool = AtomicBool::new(false);
static THREAD: Once = Once::new();
/// The second the game began, the same after a switch off and on.
static STARTED: OnceLock<u64> = OnceLock::new();

const STEP: Duration = Duration::from_millis(250);
/// Between looks at the card, and between two that are sent: Discord takes five in twenty seconds.
const LOOK: Duration = Duration::from_secs(4);
/// Until Discord is looked for again, when it is not open.
const AGAIN: Duration = Duration::from_secs(15);

/// Follows `[scuba] discord_presence` from now on.
pub fn start() {
    STARTED.get_or_init(|| SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()));
    crate::settings::own::on_change("discord_presence", |_, word| set(word == "on"));
}

/// Shows the card or takes it down. Never waits.
fn set(on: bool) {
    ON.store(on, Ordering::Release);
    // (Tests never speak with Discord.)
    if on && !cfg!(test) {
        THREAD.call_once(|| {
            if let Err(error) = std::thread::Builder::new().name("discord".into()).spawn(run) {
                tracing::info!(%error, "discord: no thread; title continues");
            }
        });
    }
}

fn wanted() -> bool {
    ON.load(Ordering::Acquire)
}

fn run() {
    let file = std::env::var_os(discord::CARD).map(PathBuf::from);
    let started = STARTED.get().copied().unwrap_or(0);
    loop {
        if wanted() && let Some(pipe) = (0..10).find_map(open) {
            session(pipe, &|| card(file.as_deref()), started);
        }
        let until = Instant::now() + if wanted() { AGAIN } else { STEP };
        while Instant::now() < until {
            sleep(STEP);
        }
    }
}

/// The launcher's card. One that cannot be read is the game's own.
fn card(file: Option<&std::path::Path>) -> Card {
    let read = |path: &std::path::Path| {
        let mut text = String::new();
        File::open(path).ok()?.take(discord::MOST as u64 + 1).read_to_string(&mut text).ok()?;
        Card::read(&text)
    };
    file.and_then(read).unwrap_or_default()
}

fn open(n: u32) -> Option<File> {
    // SECURITY_IDENTIFICATION: whoever made the pipe cannot act as the player.
    const IDENTIFICATION: u32 = 1 << 16;
    std::fs::OpenOptions::new().read(true).write(true).security_qos_flags(IDENTIFICATION).open(format!(r"\\.\pipe\discord-ipc-{n}")).ok()
}

/// What has arrived, without waiting: a read that waits would hold every write to the pipe.
fn arrived(pipe: &mut File, got: &mut Vec<u8>) -> std::io::Result<()> {
    let mut ready = 0u32;
    // SAFETY: the handle is open for as long as `pipe` is, and `ready` outlives the call.
    let fine = unsafe { PeekNamedPipe(pipe.as_raw_handle(), std::ptr::null_mut(), 0, std::ptr::null_mut(), &raw mut ready, std::ptr::null_mut()) };
    if fine == 0 {
        return Err(std::io::Error::last_os_error());
    }
    let from = got.len();
    got.resize(from + ready as usize, 0);
    pipe.read_exact(&mut got[from..])
}

/// One connection: until it is not wanted, Discord closes, or the card is another application's.
fn session(mut pipe: File, card: &dyn Fn() -> Card, started: u64) {
    let pid = std::process::id();
    let mut now = card();
    let (mut ready, mut turn, mut got) = (false, 0u32, Vec::new());
    let mut looked = Instant::now();
    if pipe.write_all(&discord::hello(now.application)).is_err() {
        return;
    }
    while wanted() {
        if arrived(&mut pipe, &mut got).is_err() {
            return;
        }
        loop {
            let (kind, payload) = match discord::take(&mut got) {
                Ok(Some(one)) => one,
                Ok(None) => break,
                Err(()) => return,
            };
            let sent = match (kind, discord::said(&payload)) {
                (discord::PING, _) => pipe.write_all(&discord::message(discord::PONG, &payload)),
                (discord::CLOSE, _) => return,
                (discord::FRAME, Said::Ready) if !ready => {
                    ready = true;
                    looked = Instant::now();
                    println!("discord        Rich Presence: connected");
                    pipe.write_all(&discord::show(pid, Some(&now.activity), started, turn))
                }
                (discord::FRAME, Said::Refused) => {
                    tracing::info!("discord: the card was refused");
                    // Once: the game's own in its place.
                    if now.activity == discord::OFFICIAL || turn % 2 == 1 {
                        Ok(())
                    } else {
                        turn += 1;
                        pipe.write_all(&discord::show(pid, Some(discord::OFFICIAL), started, turn))
                    }
                }
                _ => Ok(()),
            };
            if sent.is_err() {
                return;
            }
        }
        if looked.elapsed() >= LOOK {
            if !ready {
                return;
            }
            looked = Instant::now();
            let new = card();
            if new.application != now.application {
                break;
            }
            if new != now {
                now = new;
                // Even for a card of the launcher's, odd for what stands in for a refused one.
                turn = (turn | 1) + 1;
                if pipe.write_all(&discord::show(pid, Some(&now.activity), started, turn)).is_err() {
                    return;
                }
            }
        }
        sleep(STEP);
    }
    let _ = pipe.write_all(&discord::show(pid, None, started, turn));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::io::FromRawHandle;
    use std::sync::Mutex;
    use windows_sys::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW};

    /// The next message that the Discord of the test gets.
    fn next(pipe: &mut File) -> (u32, String) {
        let mut head = [0u8; 8];
        pipe.read_exact(&mut head).expect("a message");
        let mut body = vec![0u8; u32::from_le_bytes(head[4..].try_into().unwrap()) as usize];
        pipe.read_exact(&mut body).expect("its text");
        (u32::from_le_bytes(head[..4].try_into().unwrap()), String::from_utf8(body).unwrap())
    }

    /// A Discord that greets, refuses the first card, pings and sees the changed card, then the switch off.
    #[test]
    fn should_show_change_and_clear_the_card() {
        let name = format!(r"\\.\pipe\scuba-discord-test-{}", std::process::id());
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: the name ends in 0, and the handle is given to one `File`.
        let mut server = unsafe {
            let handle = CreateNamedPipeW(wide.as_ptr(), 3, 0, 1, 65536, 65536, 0, std::ptr::null());
            assert!(handle as isize != -1);
            File::from_raw_handle(handle)
        };
        let client = std::fs::OpenOptions::new().read(true).write(true).open(&name).unwrap();
        // SAFETY: the handle is open; the client is there already, which the answer says as an error.
        unsafe { ConnectNamedPipe(server.as_raw_handle(), std::ptr::null_mut()) };

        let joke = |name: &str| Card { activity: format!(r#"{{"name":"{name}"}}"#), ..Card::default() };
        let shown = std::sync::Arc::new(Mutex::new(joke("one")));
        ON.store(true, Ordering::Release);
        let of_thread = shown.clone();
        let thread = std::thread::spawn(move || session(client, &|| of_thread.lock().unwrap().clone(), 42));

        assert_eq!(next(&mut server), (discord::HANDSHAKE, format!(r#"{{"v":1,"client_id":"{}"}}"#, discord::GAME)));
        server.write_all(&discord::message(discord::FRAME, br#"{"cmd":"DISPATCH","evt":"READY"}"#)).unwrap();
        assert!(next(&mut server).1.contains(r#""activity":{"name":"one"}"#));
        server.write_all(&discord::message(discord::FRAME, br#"{"evt":"ERROR","nonce":"0"}"#)).unwrap();
        assert!(next(&mut server).1.contains(r#""activity":{"timestamps":{"start":42}"#), "the game's own in its place");
        server.write_all(&discord::message(discord::PING, b"{}")).unwrap();
        assert_eq!(next(&mut server), (discord::PONG, "{}".into()));
        *shown.lock().unwrap() = joke("two");
        assert!(next(&mut server).1.contains(r#""activity":{"name":"two"}"#));
        ON.store(false, Ordering::Release);
        assert!(next(&mut server).1.contains(r#""activity":null"#));
        thread.join().unwrap();
    }

    #[test]
    fn should_show_the_game_without_a_card_to_read() {
        assert_eq!(card(None), Card::default());
        assert_eq!(card(Some(std::path::Path::new(r"Z:\no\such\card.txt"))), Card::default());
    }
}
