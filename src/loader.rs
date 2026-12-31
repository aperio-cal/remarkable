//! The way to the interface. AppLoad starts the app with the path of a socket and passes on what
//! the two say to each other. This is written from the description of its protocol: AppLoad is
//! under the GPL, and Aperio is not.
//!
//! A message is two packets: how it is meant and how long it is, as two numbers, and its text.

use std::io::{Error, ErrorKind, Read};
use std::path::Path;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;

use aperio_host::{HostEvent, HostObserver};
use socket2::{Domain, SockAddr, Socket, Type};

use crate::screen::{Screen, Sent};
use crate::App;

/// Messages of AppLoad's own have kinds from here on: an interface came or went.
const OF_THE_LOADER: u32 = 0xFFFF_FFF0;
/// And this one: the app is to end.
const END: u32 = 0xFFFF_FFFF;
/// What the interface and the app say to each other.
const WHOLE: u32 = 1;
/// A part of what the app says: more follows.
const PART: u32 = 2;
/// How much goes at once. The system takes about 200 kB in one packet.
const PART_LENGTH: usize = 64 * 1024;
/// More than anybody types.
const LONGEST: usize = 1024 * 1024;

/// What the app waits for.
enum Heard {
    Sent(Sent),
    /// Something in the engine is another now.
    Changed,
    /// The interface is gone for good.
    Over,
}

struct Ear(Sender<Heard>);

impl HostObserver for Ear {
    fn told(&self, _: HostEvent) {
        // Nobody listens any more: the app ends.
        let _ = self.0.send(Heard::Changed);
    }
}

/// Run the app for the interface behind the socket at `path`, until that is gone.
pub fn run(path: &Path, dir: &Path) -> anyhow::Result<()> {
    let socket = Socket::new(Domain::UNIX, Type::SEQPACKET, None)?;
    socket.connect(&SockAddr::unix(path)?)?;
    let socket = Arc::new(socket);
    let (told, heard) = channel();
    let reader = socket.clone();
    let from_interface = told.clone();
    std::thread::spawn(move || {
        while let Some(sent) = next(&reader) {
            if from_interface.send(Heard::Sent(sent)).is_err() {
                return;
            }
        }
        let _ = from_interface.send(Heard::Over);
    });

    let pictures = dir.join("pictures");
    let mut app = App::new(dir.to_owned(), Arc::new(Ear(told)));
    let mut shown: Option<Screen> = None;
    let mut number = 0;
    while let Ok(first) = heard.recv() {
        let mut is_new = false;
        // Whatever else came meanwhile is done before anything is drawn: drawing is slow there.
        for heard in std::iter::once(first).chain(heard.try_iter()) {
            match heard {
                Heard::Sent(sent) => {
                    is_new |= matches!(sent, Sent::Hello { .. });
                    app.take(sent);
                }
                Heard::Changed => {}
                Heard::Over => return Ok(()),
            }
        }
        let screen = app.screen();
        if !is_new && shown.as_ref() == Some(&screen) {
            continue;
        }
        let mut drawn = screen.clone();
        if pictures.is_dir() {
            number += 1;
            let picture = pictures.join(format!("{number:03}-{}.png", screen.name));
            drawn.picture = Some(picture.display().to_string());
        }
        say(&socket, &serde_json::to_string(&drawn)?)?;
        shown = Some(screen);
    }
    Ok(())
}

/// The next thing the interface sends; `None` once it is gone.
fn next(socket: &Socket) -> Option<Sent> {
    let mut head = [0; 8];
    // A message without a text has an empty packet for it, which reads as the end does. That,
    // however, comes again and again.
    let mut may_be_empty = false;
    loop {
        match read(socket, &mut head).ok()? {
            0 if may_be_empty => {
                may_be_empty = false;
                continue;
            }
            8 => {}
            _ => return None,
        }
        let number = |at: usize| u32::from_ne_bytes([0, 1, 2, 3].map(|n| head[at + n]));
        let (kind, length) = (number(0), number(4) as usize);
        may_be_empty = length == 0;
        if length > LONGEST {
            return None;
        }
        let mut text = vec![0; length];
        if length > 0 && read(socket, &mut text).ok()? < length {
            return None;
        }
        if kind == END {
            return None;
        }
        if kind >= OF_THE_LOADER {
            continue;
        }
        match serde_json::from_slice(&text) {
            Ok(sent) => return Some(sent),
            Err(err) => eprintln!("aperio: the interface sent something unknown: {err}"),
        }
    }
}

/// One packet, and how long it is.
fn read(mut socket: &Socket, packet: &mut [u8]) -> std::io::Result<usize> {
    loop {
        match socket.read(packet) {
            Err(err) if err.kind() == ErrorKind::Interrupted => {}
            read => return read,
        }
    }
}

fn say(socket: &Socket, text: &str) -> std::io::Result<()> {
    let mut parts = parts(text).peekable();
    while let Some(part) = parts.next() {
        let kind = if parts.peek().is_some() { PART } else { WHOLE };
        let length = u32::try_from(part.len()).map_err(Error::other)?;
        let mut head = [0; 8];
        head[..4].copy_from_slice(&kind.to_ne_bytes());
        head[4..].copy_from_slice(&length.to_ne_bytes());
        socket.send(&head)?;
        socket.send(part.as_bytes())?;
    }
    Ok(())
}

/// `text` in pieces that fit into a packet, none of them cut within a letter.
fn parts(mut text: &str) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || {
        let mut end = text.len().min(PART_LENGTH);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        let (part, rest) = text.split_at(end);
        text = rest;
        (!part.is_empty()).then_some(part)
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::screen::Act;

    #[test]
    fn a_long_text_goes_in_parts_and_no_letter_is_cut() {
        let text = "a".to_owned() + &"ä".repeat(PART_LENGTH);
        let all: Vec<_> = parts(&text).collect();
        assert_eq!(all.len(), 3);
        assert!(all.iter().all(|part| part.len() <= PART_LENGTH));
        assert_eq!(all.concat(), text);
    }

    /// The loader's side of the socket.
    struct Loader(Socket);

    impl Loader {
        fn send(&self, kind: u32, text: &str) {
            let length = u32::try_from(text.len()).unwrap();
            let head = [kind.to_ne_bytes(), length.to_ne_bytes()].concat();
            self.0.send(&head).unwrap();
            self.0.send(text.as_bytes()).unwrap();
        }

        fn tell(&self, sent: &Sent) {
            self.send(WHOLE, &serde_json::to_string(sent).unwrap());
        }

        fn screen(&self) -> serde_json::Value {
            let mut whole = Vec::new();
            loop {
                let mut head = [0; 8];
                assert_eq!(read(&self.0, &mut head).unwrap(), 8);
                let length = u32::from_ne_bytes(head[4..].try_into().unwrap()) as usize;
                let mut part = vec![0; length];
                assert_eq!(read(&self.0, &mut part).unwrap(), length);
                whole.extend(part);
                if head[..4] == WHOLE.to_ne_bytes() {
                    return serde_json::from_slice(&whole).unwrap();
                }
            }
        }
    }

    #[test]
    fn the_interface_gets_a_screen_for_what_it_sends() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("loader.sock");
        let listener = Socket::new(Domain::UNIX, Type::SEQPACKET, None).unwrap();
        listener.bind(&SockAddr::unix(&path).unwrap()).unwrap();
        listener.listen(1).unwrap();
        let data = dir.path().join("data");
        std::fs::create_dir_all(data.join("pictures")).unwrap();
        let app = std::thread::spawn(move || run(&path, &data).map_err(|err| err.to_string()));
        let (socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        let loader = Loader(socket);

        // What the loader says itself is nothing to answer, whether it has a text or not.
        loader.send(0xFFFF_FFFE, "1");
        loader.send(0xFFFF_FFFD, "");
        let hello = Sent::Hello {
            language: "en_US".into(),
        };
        loader.tell(&hello);
        let screen = loader.screen();
        assert_eq!(screen["title"], "Where are you?");
        assert!(screen["picture"]
            .as_str()
            .unwrap()
            .ends_with("001-zone.png"));

        // One that comes back sees it again.
        loader.tell(&hello);
        assert_eq!(loader.screen()["title"], "Where are you?");

        // Nonsense changes nothing.
        loader.send(WHOLE, "{");
        loader.tell(&Sent::Tapped {
            act: Act::FindZone,
            typed: [("city".to_owned(), "xyzzy".to_owned())].into(),
        });
        let screen = loader.screen();
        assert_eq!(screen["body"][1]["value"], "xyzzy");

        // It ends as it is told to, though the socket is still there.
        loader.send(END, "");
        assert_eq!(app.join().unwrap(), Ok(()));
    }
}
