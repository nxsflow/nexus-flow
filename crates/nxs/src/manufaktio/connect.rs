//! One run of manufakt.io's connect page (RFC 0012, "The connect URL", "Leg 1: the sign-in"):
//! `nxs` draws a PKCE verifier, a `state` and a `mac` key, listens on a loopback port, and hands
//! the browser the connect URL, whose fragment carries the run to the page and never reaches a
//! server. The page signs the person in and sends the browser through the broker's authorization
//! with `nxs`'s values, which redirects to `http://127.0.0.1:<port>/callback` with `code` and
//! `state`. The loopback takes the callback only with the run's `state`, answers any other request
//! with 400 or 404 and keeps listening, and the code is exchanged with the verifier, which never
//! leaves the process.
//!
//! The callback is answered only once the caller knows what to answer with, so the setup can send
//! the browser on to the pairing ([`Callback`]).

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use super::broker::{self, BrokerError, Endpoints, Tokens};
use super::pkce::{random, Pkce};
use super::Stage;

/// How long a run waits for the browser to come back: the life of a pairing wait at the relay
/// (RFC 0012, "The output", `timeout`).
pub const WAIT: Duration = Duration::from_secs(600);

/// The version of the hand-off the connect URL carries as `v`.
const VERSION: &str = "1";

/// One run: its PKCE values, its `mac` key and the loopback it listens on.
pub struct Run {
    pkce: Pkce,
    mac: String,
    listener: TcpListener,
    port: u16,
}

impl Run {
    /// A new run, listening on a free loopback port.
    pub fn new() -> Result<Run, BrokerError> {
        let io = |e: std::io::Error| BrokerError::Browser(e.to_string());
        let listener = TcpListener::bind("127.0.0.1:0").map_err(io)?;
        let port = listener.local_addr().map_err(io)?.port();
        Ok(Run {
            pkce: Pkce::new().map_err(io)?,
            mac: random().map_err(io)?,
            listener,
            port,
        })
    }

    /// The connect URL of `stage` for this run, naming `nxs` at its version on `host`.
    pub fn url(&self, stage: &Stage, host: &str) -> String {
        let fragment = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("v", VERSION)
            .append_pair("state", &self.pkce.state)
            .append_pair("challenge", &self.pkce.challenge)
            .append_pair("port", &self.port.to_string())
            .append_pair("mac", &self.mac)
            .append_pair("client", "nxs")
            .append_pair("version", env!("CARGO_PKG_VERSION"))
            .append_pair("host", host)
            .finish();
        format!("{}#{fragment}", stage.connect)
    }

    /// The redirect URI the broker sends the browser back to.
    fn redirect(&self) -> String {
        format!("http://127.0.0.1:{}/callback", self.port)
    }

    /// Waits until the browser comes back with the run's `state`, within `wait`, and exchanges its
    /// code at `endpoints` as `stage`'s client. The callback stays open for the caller to answer.
    pub fn signed_in(
        &self,
        stage: &Stage,
        endpoints: &Endpoints,
        wait: Duration,
    ) -> Result<(Tokens, Callback), BrokerError> {
        let callback = self.callback(wait)?;
        let code = match &callback.code {
            Ok(code) => code.clone(),
            Err(error) => {
                let error = error.clone();
                callback.page("The sign-in did not finish. You can close this tab.");
                return Err(BrokerError::Refused(error));
            }
        };
        let redirect = self.redirect();
        let tokens = broker::token(
            endpoints,
            &[
                ("grant_type", "authorization_code"),
                ("code", &code),
                ("redirect_uri", &redirect),
                ("client_id", &stage.client_id),
                ("code_verifier", &self.pkce.verifier),
                ("resource", &stage.resource),
            ],
        );
        let tokens = match tokens {
            Ok(tokens) if tokens.refresh_token.is_some() => tokens,
            Ok(_) => {
                callback.page("The sign-in did not finish. You can close this tab.");
                return Err(BrokerError::Refused(
                    "the broker granted no refresh token (offline_access)".to_owned(),
                ));
            }
            Err(e) => {
                callback.page("The sign-in did not finish. You can close this tab.");
                return Err(e);
            }
        };
        Ok((tokens, callback))
    }

    /// Waits on the loopback for the browser's request to `/callback` with the run's state.
    fn callback(&self, wait: Duration) -> Result<Callback, BrokerError> {
        self.listener
            .set_nonblocking(true)
            .map_err(|e| BrokerError::Browser(e.to_string()))?;
        let deadline = Instant::now() + wait;
        loop {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    if let Some(callback) = read_callback(stream, &self.pkce.state) {
                        return Ok(callback);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if Instant::now() >= deadline {
                        return Err(BrokerError::Browser(format!(
                            "the browser did not come back within {} minutes",
                            wait.as_secs() / 60
                        )));
                    }
                    thread::sleep(Duration::from_millis(50));
                }
                Err(e) => return Err(BrokerError::Browser(e.to_string())),
            }
        }
    }
}

/// The browser's request to `/callback` with the run's state, not answered yet.
pub struct Callback {
    stream: TcpStream,
    /// The code, or the broker's error.
    code: Result<String, String>,
}

impl Callback {
    /// Answers the browser with a short page of the loopback's own.
    pub fn page(mut self, text: &str) {
        let _ = write!(
            self.stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
            text.len()
        );
    }
}

/// Reads one request from the browser: the callback with `state`, or `None` after answering any
/// other request, such as one for a favicon (404) or a callback whose state is not the run's (400).
fn read_callback(mut stream: TcpStream, state: &str) -> Option<Callback> {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line).ok()?;
    let target = line.split(' ').nth(1)?;
    let url = url::Url::parse(&format!("http://127.0.0.1{target}")).ok()?;
    if url.path() != "/callback" {
        let _ = stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return None;
    }
    let get = |name: &str| {
        url.query_pairs()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
    };
    if get("state").as_deref() != Some(state) {
        let _ = stream.write_all(
            b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
        return None;
    }
    let code = match (get("code"), get("error")) {
        (Some(code), None) => Ok(code),
        (_, error) => Err(error.unwrap_or_else(|| "no code".to_owned())),
    };
    Some(Callback { stream, code })
}
