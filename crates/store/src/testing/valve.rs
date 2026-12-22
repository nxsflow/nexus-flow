//! A valve in front of a test relay (NXS-598): a loopback TCP pipe that passes everything the
//! relay sends at once, and holds what its members send while it is closed, so a test can keep a
//! member waiting for the answer to a request it sent while the relay tells it something else.
//! Opening the valve sends what it held, in order.

use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Whether the valve holds what members send, and how many bytes it holds.
#[derive(Default)]
struct State {
    closed: bool,
    held: usize,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

/// A running valve, open from the start. It stops accepting when the test process ends.
pub struct Valve {
    addr: SocketAddr,
    shared: Arc<Shared>,
}

impl Valve {
    /// A valve in front of the relay at `relay` (`ws://host:port`).
    pub fn start(relay: &str) -> Valve {
        let upstream: SocketAddr = relay
            .trim_start_matches("ws://")
            .trim_end_matches('/')
            .parse()
            .expect("the relay listens on a loopback address");
        let listener = TcpListener::bind("127.0.0.1:0").expect("the valve binds");
        let addr = listener.local_addr().expect("the valve's address");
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
        Valve { addr, shared }
    }

    /// The valve's relay URL: `ws://127.0.0.1:<port>/`.
    pub fn url(&self) -> String {
        format!("ws://{}/", self.addr)
    }

    /// Holds what members send from now on.
    pub fn close(&self) {
        self.shared.state.lock().unwrap().closed = true;
    }

    /// Sends what the valve held, and passes what members send from now on.
    pub fn open(&self) {
        self.shared.state.lock().unwrap().closed = false;
        self.shared.changed.notify_all();
    }

    /// Waits until the closed valve holds something a member sent; `false` when nothing came
    /// within `timeout`.
    pub fn holds_within(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut state = self.shared.state.lock().unwrap();
        while state.held == 0 {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            state = self.shared.changed.wait_timeout(state, left).unwrap().0;
        }
        true
    }
}

/// Pipes `client` to `upstream`: what the relay sends at once, what the client sends through the
/// valve.
fn pipe(client: TcpStream, upstream: SocketAddr, shared: Arc<Shared>) -> io::Result<()> {
    let server = TcpStream::connect(upstream)?;
    let (mut from_server, mut to_client) = (server.try_clone()?, client.try_clone()?);
    thread::spawn(move || {
        let _ = io::copy(&mut from_server, &mut to_client);
        let _ = to_client.shutdown(Shutdown::Write);
    });
    let (mut from_client, mut to_server) = (client, server);
    let mut buffer = [0u8; 16 * 1024];
    loop {
        let read = from_client.read(&mut buffer)?;
        if read == 0 {
            return to_server.shutdown(Shutdown::Write);
        }
        let mut state = shared.state.lock().unwrap();
        if state.closed {
            state.held += read;
            shared.changed.notify_all();
            while state.closed {
                state = shared.changed.wait(state).unwrap();
            }
            state.held -= read;
        }
        drop(state);
        to_server.write_all(&buffer[..read])?;
    }
}
