//! A token-gated relay for the tests above the store (NXS-403): a loopback TCP gate in front of a
//! test relay that lets a connection through only when its request line carries
//! `access_token=<token>` with a token the gate holds, as manufakt.io's relay's `$connect`
//! authorizer does (RFC 0001, "Sync", **A token-gated relay.**). Any other connection gets HTTP
//! 401 and is closed. The gate records every request target it saw, so a test can check what the
//! relay function gave.

use std::collections::BTreeSet;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

/// A running gate. It stops accepting when the test process ends.
pub struct Gate {
    addr: SocketAddr,
    tokens: Arc<Mutex<BTreeSet<String>>>,
    targets: Arc<Mutex<Vec<String>>>,
}

impl Gate {
    /// A gate in front of the relay at `relay` (`ws://host:port`), holding no token yet.
    pub fn start(relay: &str) -> Gate {
        let upstream: SocketAddr = relay
            .trim_start_matches("ws://")
            .trim_end_matches('/')
            .parse()
            .expect("the relay listens on a loopback address");
        let listener = TcpListener::bind("127.0.0.1:0").expect("the gate binds");
        let addr = listener.local_addr().expect("the gate's address");
        let tokens = Arc::new(Mutex::new(BTreeSet::new()));
        let targets = Arc::new(Mutex::new(Vec::new()));
        let (held, seen) = (Arc::clone(&tokens), Arc::clone(&targets));
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (held, seen) = (Arc::clone(&held), Arc::clone(&seen));
                thread::spawn(move || {
                    let _ = pass(stream, upstream, &held, &seen);
                });
            }
        });
        Gate {
            addr,
            tokens,
            targets,
        }
    }

    /// The gate's relay URL, without a path or a token: `ws://127.0.0.1:<port>/`.
    pub fn url(&self) -> String {
        format!("ws://{}/", self.addr)
    }

    /// Lets connections with `token` through from now on.
    pub fn accept(&self, token: &str) {
        self.tokens.lock().unwrap().insert(token.to_owned());
    }

    /// Every request target the gate saw, such as `/?access_token=t1`, in order.
    pub fn targets(&self) -> Vec<String> {
        self.targets.lock().unwrap().clone()
    }
}

/// Reads the request head of `client`, and either refuses it with 401 or pipes it to `upstream`.
fn pass(
    mut client: TcpStream,
    upstream: SocketAddr,
    tokens: &Mutex<BTreeSet<String>>,
    targets: &Mutex<Vec<String>>,
) -> io::Result<()> {
    let head = read_head(&mut client)?;
    let text = String::from_utf8_lossy(&head);
    let target = text.split(' ').nth(1).unwrap_or_default().to_owned();
    targets.lock().unwrap().push(target.clone());
    let token = target
        .split_once("access_token=")
        .map(|(_, rest)| rest.split('&').next().unwrap_or_default().to_owned());
    let allowed = token.is_some_and(|t| tokens.lock().unwrap().contains(&t));
    if !allowed {
        client.write_all(
            b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        )?;
        return Ok(());
    }
    let mut server = TcpStream::connect(upstream)?;
    server.write_all(&head)?;
    let (mut from_client, mut to_server) = (client.try_clone()?, server.try_clone()?);
    thread::spawn(move || {
        let _ = io::copy(&mut from_client, &mut to_server);
        let _ = to_server.shutdown(std::net::Shutdown::Write);
    });
    io::copy(&mut server, &mut client)?;
    Ok(())
}

/// The bytes of the request head, up to and including the blank line.
fn read_head(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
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
