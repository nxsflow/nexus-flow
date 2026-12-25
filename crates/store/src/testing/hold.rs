//! A hold in front of a test relay (NXS-621): a loopback TCP pipe that passes everything the relay
//! sends at once, and holds each request a member sends about a space other than the ones it is
//! told to pass, or only those about the spaces it is told to hold (NXS-627), such as its request
//! for that space's keys, while it passes the member's other messages. A member that the relay
//! named such a space to then keeps joining it: it never learns the key that opens the space's
//! genesis. The account space is one the SDK never names to the app once it opened (NoCentralDB
//! RFC 0010, "The account space"), so a test holds it by naming the spaces it passes. Releasing the
//! hold sends what it held, in order, and passes everything from then on.
//!
//! A member sends each message as one masked WebSocket text frame, the message's CBOR as base64,
//! and a request about a space carries the space's id as the bytes at key 3 (NoCentralDB RFC
//! 0007, "Transport and encoding").

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ncdb_core::cbor::{self, Key, Value};

use crate::id::SpaceId;

/// A frame held, and the connection to the relay it goes to.
struct Held {
    to: Arc<Mutex<TcpStream>>,
    frame: Vec<u8>,
    space: [u8; 16],
}

/// Which requests about a space the hold holds while it is on.
enum Rule {
    /// Every request about a space but these.
    AllBut(Vec<[u8; 16]>),
    /// Only the requests about these spaces.
    Only(Vec<[u8; 16]>),
}

impl Rule {
    /// Whether a request about `space` is held.
    fn holds(&self, space: &[u8; 16]) -> bool {
        match self {
            Rule::AllBut(passing) => !passing.contains(space),
            Rule::Only(held) => held.contains(space),
        }
    }
}

/// What the hold holds while it is on, and what it holds.
#[derive(Default)]
struct State {
    rule: Option<Rule>,
    held: Vec<Held>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

/// A running hold, passing everything until [`Hold::hold`]. It stops accepting when the test
/// process ends.
pub struct Hold {
    addr: SocketAddr,
    shared: Arc<Shared>,
}

impl Hold {
    /// A hold in front of the relay at `relay` (`ws://host:port`).
    pub fn start(relay: &str) -> Hold {
        let upstream: SocketAddr = relay
            .trim_start_matches("ws://")
            .trim_end_matches('/')
            .parse()
            .expect("the relay listens on a loopback address");
        let listener = TcpListener::bind("127.0.0.1:0").expect("the hold binds");
        let addr = listener.local_addr().expect("the hold's address");
        let shared = Arc::new(Shared::default());
        let accepting = Arc::clone(&shared);
        thread::spawn(move || {
            for client in listener.incoming().flatten() {
                let shared = Arc::clone(&accepting);
                thread::spawn(move || {
                    let _ = pipe(client, upstream, shared);
                });
            }
        });
        Hold { addr, shared }
    }

    /// The hold's relay URL: `ws://127.0.0.1:<port>/`.
    pub fn url(&self) -> String {
        format!("ws://{}/", self.addr)
    }

    /// Holds every request a member sends from now on about a space other than `passing`.
    pub fn hold_all_but(&self, passing: &[SpaceId]) {
        let passing = passing.iter().map(bytes).collect();
        self.shared.state.lock().unwrap().rule = Some(Rule::AllBut(passing));
    }

    /// Holds every request a member sends from now on about one of `held`, and passes the rest
    /// (NXS-627).
    pub fn hold_only(&self, held: &[SpaceId]) {
        let held = held.iter().map(bytes).collect();
        self.shared.state.lock().unwrap().rule = Some(Rule::Only(held));
    }

    /// Sends what the hold held, in order, and passes every message from now on.
    pub fn release(&self) {
        let mut state = self.shared.state.lock().unwrap();
        state.rule = None;
        for held in state.held.drain(..) {
            let _ = held.to.lock().unwrap().write_all(&held.frame);
        }
    }

    /// The spaces of the requests the hold holds, each once.
    pub fn held_spaces(&self) -> Vec<SpaceId> {
        let state = self.shared.state.lock().unwrap();
        let mut spaces: Vec<SpaceId> = Vec::new();
        for held in &state.held {
            let id = held
                .space
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>();
            let id: SpaceId = id.parse().expect("a space id");
            if !spaces.contains(&id) {
                spaces.push(id);
            }
        }
        spaces
    }

    /// Waits until the hold holds a message a member sent; `false` when none came within
    /// `timeout`.
    pub fn holds_within(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut state = self.shared.state.lock().unwrap();
        while state.held.is_empty() {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            state = self.shared.changed.wait_timeout(state, left).unwrap().0;
        }
        true
    }
}

/// Pipes `client` to `upstream`: what the relay sends at once, what the client sends frame by
/// frame, holding each request about a space the hold does not pass.
fn pipe(client: TcpStream, upstream: SocketAddr, shared: Arc<Shared>) -> io::Result<()> {
    let server = TcpStream::connect(upstream)?;
    let (mut from_server, mut to_client) = (server.try_clone()?, client.try_clone()?);
    thread::spawn(move || {
        let _ = io::copy(&mut from_server, &mut to_client);
        let _ = to_client.shutdown(std::net::Shutdown::Write);
    });
    let mut from_client = io::BufReader::new(client);
    let to_server = Arc::new(Mutex::new(server));
    let head = request_head(&mut from_client)?;
    to_server.lock().unwrap().write_all(&head)?;
    loop {
        let Some((frame, text)) = read_frame(&mut from_client)? else {
            return to_server
                .lock()
                .unwrap()
                .shutdown(std::net::Shutdown::Write);
        };
        let mut state = shared.state.lock().unwrap();
        let space = text.as_deref().and_then(space_of);
        let held = |rule: &Rule| space.filter(|s| rule.holds(s));
        if let Some(space) = state.rule.as_ref().and_then(held) {
            state.held.push(Held {
                to: Arc::clone(&to_server),
                frame,
                space,
            });
            shared.changed.notify_all();
            continue;
        }
        // Written under the lock, so a release in between keeps the order of the frames.
        to_server.lock().unwrap().write_all(&frame)?;
        drop(state);
    }
}

/// The bytes of the HTTP request head, up to and including the blank line.
fn request_head(stream: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte)? == 0 {
            break;
        }
        head.push(byte[0]);
    }
    Ok(head)
}

/// A WebSocket frame a client sent, as its bytes, and for a text frame the message it carries,
/// unmasked and decoded from base64.
type Frame = (Vec<u8>, Option<Vec<u8>>);

/// The next [`Frame`] a client sent; `None` once the client closed the connection.
fn read_frame(stream: &mut impl Read) -> io::Result<Option<Frame>> {
    let mut frame = vec![0u8; 2];
    match stream.read_exact(&mut frame) {
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        other => other?,
    }
    let (opcode, masked) = (frame[0] & 0x0f, frame[1] & 0x80 != 0);
    let length = match frame[1] & 0x7f {
        126 => {
            let mut extended = [0u8; 2];
            stream.read_exact(&mut extended)?;
            frame.extend_from_slice(&extended);
            u64::from(u16::from_be_bytes(extended))
        }
        127 => {
            let mut extended = [0u8; 8];
            stream.read_exact(&mut extended)?;
            frame.extend_from_slice(&extended);
            u64::from_be_bytes(extended)
        }
        short => u64::from(short),
    };
    let mut mask = [0u8; 4];
    if masked {
        stream.read_exact(&mut mask)?;
        frame.extend_from_slice(&mask);
    }
    let length = usize::try_from(length).map_err(io::Error::other)?;
    let mut payload = vec![0u8; length];
    stream.read_exact(&mut payload)?;
    frame.extend_from_slice(&payload);
    if masked {
        for (i, byte) in payload.iter_mut().enumerate() {
            *byte ^= mask[i % 4];
        }
    }
    let text = (opcode == 1).then(|| base64(&payload)).flatten();
    Ok(Some((frame, text)))
}

/// The bytes the standard base64 `text` encodes, with padding; `None` when it is no base64.
fn base64(text: &[u8]) -> Option<Vec<u8>> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut count) = (0u32, 0u32);
    for &c in text.iter().take_while(|&&c| c != b'=') {
        bits = (bits << 6) | u32::from(value(c)?);
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    Some(bytes)
}

/// The space a member's message `message` is about: the sixteen bytes at its key 3, when it is a
/// request about a space.
fn space_of(message: &[u8]) -> Option<[u8; 16]> {
    let Ok(Value::Map(fields)) = cbor::decode(message) else {
        return None;
    };
    match fields.get(&Key::Unsigned(3)) {
        Some(Value::Bytes(id)) => id.as_slice().try_into().ok(),
        _ => None,
    }
}

/// The sixteen bytes of the space id `space`.
fn bytes(space: &SpaceId) -> [u8; 16] {
    let hex = space.0.to_string();
    let mut bytes = [0u8; 16];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("a space id is hex");
    }
    bytes
}
