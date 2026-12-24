//! One run of manufakt.io's connect page (RFC 0012, "The connect URL", "Leg 1: the sign-in"):
//! `nxs` draws a PKCE verifier, a `state` and a `mac` key, listens on a loopback port, and hands
//! the browser the connect URL, whose fragment carries the run to the page and never reaches a
//! server. The page signs the person in and sends the browser through the broker's authorization
//! with `nxs`'s values, which redirects to `http://127.0.0.1:<port>/callback` with `code` and
//! `state`. The loopback takes the callback only with the run's `state`, answers any other request
//! with 400 or 404 and keeps listening, and the code is exchanged with the verifier, which never
//! leaves the process. The loopback serves connections concurrently, each on a thread of its own,
//! so a connection that sends nothing holds up no other, and serves each request as what the run
//! waits for when the request arrives.
//!
//! The callback is answered only once the caller knows what to answer with, so the setup can send
//! the browser on to the pairing ([`Callback`]).
//!
//! Every message of leg 2 between the page and the loopback has RFC 0012's signed form ("The signed
//! messages"): `v=1`, then `dir` (`to-page` for the loopback's fragments, `to-nxs` for the page's
//! queries and bodies), then `state` and the message's values, and `sig` last, the HMAC-SHA256
//! under the 32 bytes of `mac` of "nexus-flow-connect-v1\n" and the text before `&sig=` as it
//! travels, in base64url without padding. The loopback checks `sig` in constant time before it
//! decodes any value, and refuses a `sig` that does not hold, another `v`, another `dir` or another
//! run's `state` with 400, changing nothing.
//!
//! The page reaches `/pair` two ways ("The browser joins", "The request to the loopback"; NXS-564):
//! with `fetch`, a `POST` whose `text/plain` body is the message, or, as the fallback, in a tab
//! whose `GET` carries it in the query. A `POST` is answered once the pairing ended, 200 when it
//! paired, 400 when it refused the message, 502 when the pairing failed, with
//! `Access-Control-Allow-Origin` set to the stage's origin exactly, `Vary: Origin`, and no
//! `Access-Control-Allow-Credentials`; a preflight (`OPTIONS /pair`) gets 204 with `POST` and
//! `Content-Type` allowed. A tab gets a short page of the loopback's own. A request whose `Host`
//! is not `127.0.0.1:<port>`, or a `POST` whose `Origin` is not the stage's, gets 400 and changes
//! nothing. Since a simple request reaches the loopback before the browser checks CORS, the
//! loopback relies on the HMAC, never on a request's arrival.

use std::collections::{BTreeMap, VecDeque};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use sha2::{Digest, Sha256};

use super::broker::{self, BrokerError, Endpoints, Tokens};
use super::pkce::{random, Pkce};
use super::Stage;

/// How long a run waits for the browser to come back: the life of a pairing wait at the relay
/// (RFC 0012, "The output", `timeout`).
pub const WAIT: Duration = Duration::from_secs(600);

/// The version of the hand-off the connect URL and every signed message carry as `v`.
const VERSION: &str = "1";

/// The `dir` of a message the loopback sends the page.
const TO_PAGE: &str = "to-page";

/// The `dir` of a message the page sends the loopback.
const TO_NXS: &str = "to-nxs";

/// What the signed input of every message starts with (RFC 0012, "The signed messages").
const SIGNED_PREFIX: &str = "nexus-flow-connect-v1\n";

/// The most connections the loopback reads at once: one more closes the oldest of them.
const AT_ONCE: usize = 16;

/// How long a connection has, from the loopback's accepting it, to send a request's head and body.
const REQUEST_TIME: Duration = Duration::from_secs(5);

/// One run: its PKCE values, its `mac` key and the loopback it listens on.
pub struct Run {
    pkce: Pkce,
    mac: String,
    listener: TcpListener,
    port: u16,
    live: Arc<Live>,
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
            live: Arc::default(),
        })
    }

    /// The connect URL of `stage` for this run, naming `nxs` at its version on `host`, and with
    /// `own` what the device's own account holds (`fresh` or `kept`).
    pub fn url(&self, stage: &Stage, host: &str, own: &str) -> String {
        let fragment = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("v", VERSION)
            .append_pair("state", &self.pkce.state)
            .append_pair("challenge", &self.pkce.challenge)
            .append_pair("port", &self.port.to_string())
            .append_pair("mac", &self.mac)
            .append_pair("client", "nxs")
            .append_pair("version", env!("CARGO_PKG_VERSION"))
            .append_pair("host", host)
            .append_pair("own", own)
            .finish();
        format!("{}#{fragment}", stage.connect)
    }

    /// The connect page of `stage` with a message to it in its fragment: `v`, `dir=to-page`, the
    /// run's state, `pairs`, and their `sig` last.
    pub fn page(&self, stage: &Stage, pairs: &[(&str, &str)]) -> String {
        let mut fragment = url::form_urlencoded::Serializer::new(String::new());
        fragment
            .append_pair("v", VERSION)
            .append_pair("dir", TO_PAGE)
            .append_pair("state", &self.pkce.state);
        for (key, value) in pairs {
            fragment.append_pair(key, value);
        }
        let signed = fragment.finish();
        format!("{}#{signed}&sig={}", stage.connect, self.sign(&signed))
    }

    /// The `sig` of `signed`, the text before `&sig=`, under the run's `mac`.
    fn sign(&self, signed: &str) -> String {
        signature(&self.mac, signed)
    }

    /// Waits on the loopback, within `wait`, for the page's `/pair` with the run's state and a
    /// `sig` that holds, and gives its other values, with the request still open: a tab's `GET`,
    /// or the `POST` the page of `stage` sent with `fetch`.
    pub fn pair_request(&self, stage: &Stage, wait: Duration) -> Result<PairRequest, BrokerError> {
        let origin = origin(stage);
        let loopback = self.loopback();
        self.serve(wait, "hand over to nxs", |taken| Wait::Pair {
            loopback,
            origin,
            taken,
        })
    }

    /// What the loopback checks each request against: the run's `mac`, `state` and port.
    fn loopback(&self) -> Loopback {
        Loopback {
            mac: self.mac.clone(),
            state: self.pkce.state.clone(),
            port: self.port,
        }
    }

    /// Serves the loopback within `wait` until a request is taken as `waiting` has it: each
    /// connection is read on a thread of its own, so connections are served concurrently.
    /// `waited_to` names what the browser did not do in time.
    fn serve<T: Send + 'static>(
        &self,
        wait: Duration,
        waited_to: &str,
        waiting: impl FnOnce(mpsc::Sender<T>) -> Wait,
    ) -> Result<T, BrokerError> {
        self.listener
            .set_nonblocking(true)
            .map_err(|e| BrokerError::Browser(e.to_string()))?;
        let (taken, take) = mpsc::channel();
        *lock(&self.live.waiting) = Some(waiting(taken));
        let served = self.accept(&take, wait, waited_to);
        *lock(&self.live.waiting) = None;
        served
    }

    /// Accepts connections within `wait`, each read on a thread of its own, until one of them
    /// sends what `take` receives.
    fn accept<T>(
        &self,
        take: &mpsc::Receiver<T>,
        wait: Duration,
        waited_to: &str,
    ) -> Result<T, BrokerError> {
        let deadline = Instant::now() + wait;
        loop {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    let number = self.live.admit(&stream);
                    let live = Arc::clone(&self.live);
                    thread::spawn(move || live.read(number, stream));
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    if let Ok(request) = take.recv_timeout(Duration::from_millis(50)) {
                        return Ok(request);
                    }
                    if Instant::now() >= deadline {
                        return Err(BrokerError::Browser(format!(
                            "the browser did not {waited_to} within {} minutes",
                            wait.as_secs() / 60
                        )));
                    }
                }
                Err(e) => return Err(BrokerError::Browser(e.to_string())),
            }
        }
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
        let state = self.pkce.state.clone();
        self.serve(wait, "come back", |taken| Wait::Callback { state, taken })
    }
}

/// What the loopback waits for, with where a thread sends the request it took.
#[derive(Clone)]
enum Wait {
    /// The browser's request to `/callback` with the run's state.
    Callback {
        state: String,
        taken: mpsc::Sender<Callback>,
    },
    /// The page's `/pair` from `origin`.
    Pair {
        loopback: Loopback,
        origin: String,
        taken: mpsc::Sender<PairRequest>,
    },
}

/// The loopback's connections across the run's waits: what it waits for now, and the connections
/// still being read, oldest first.
#[derive(Default)]
struct Live {
    /// What the loopback waits for now; `None` between the waits.
    waiting: Mutex<Option<Wait>>,
    /// The connections still being read, oldest first, each under its number.
    reading: Mutex<VecDeque<(u64, TcpStream)>>,
    next: AtomicU64,
}

impl Live {
    /// Counts `stream` among the connections being read, and gives its number. One more than
    /// [`AT_ONCE`] closes the oldest of them.
    fn admit(&self, stream: &TcpStream) -> u64 {
        let number = self.next.fetch_add(1, Ordering::Relaxed);
        let mut reading = lock(&self.reading);
        while reading.len() >= AT_ONCE {
            if let Some((_, oldest)) = reading.pop_front() {
                let _ = oldest.shutdown(Shutdown::Both);
            }
        }
        if let Ok(stream) = stream.try_clone() {
            reading.push_back((number, stream));
        }
        number
    }

    /// No longer counts connection `number` among those being read.
    fn done(&self, number: u64) {
        lock(&self.reading).retain(|(n, _)| *n != number);
    }

    /// What the loopback waits for, once it waits for something, until `until`.
    fn waiting(&self, until: Instant) -> Option<Wait> {
        loop {
            if let Some(wait) = lock(&self.waiting).clone() {
                return Some(wait);
            }
            if Instant::now() >= until {
                return None;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Reads one request from connection `number` within [`REQUEST_TIME`], and serves it as what
    /// the loopback waits for when its head has arrived.
    fn read(&self, number: u64, stream: TcpStream) {
        let _ = stream.set_nonblocking(false);
        let until = Instant::now() + REQUEST_TIME;
        let mut reader = BufReader::new(Timed { stream, until });
        let wait = read_head(&mut reader).and_then(|head| Some((head, self.waiting(until)?)));
        match wait {
            Some((head, Wait::Callback { state, taken })) => {
                if let Some(callback) = read_callback(reader.into_inner().stream, &head, &state) {
                    self.done(number);
                    let _ = taken.send(callback);
                }
            }
            Some((
                head,
                Wait::Pair {
                    loopback,
                    origin,
                    taken,
                },
            )) => {
                if let Some(request) = loopback.read_pair(reader, head, &origin) {
                    self.done(number);
                    let _ = taken.send(request);
                }
            }
            None => {}
        }
        self.done(number);
    }
}

/// `mutex`'s value, also after a thread panicked holding it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A connection that reads only until `until`, however the bytes arrive.
struct Timed {
    stream: TcpStream,
    until: Instant,
}

impl Read for Timed {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.stream.set_read_timeout(Some(left))?;
        self.stream.read(buf)
    }
}

/// What the loopback checks each request against, apart from the run, so that each connection can
/// be read on a thread of its own.
#[derive(Clone)]
struct Loopback {
    mac: String,
    state: String,
    port: u16,
}

impl Loopback {
    /// Serves one request whose `head` arrived: the run's `/pair`, or `None` after answering any
    /// other. A path other
    /// than `/pair` gets 404; a `Host` other than the loopback's, a `POST` from another origin
    /// than `origin`'s, or a message whose `sig`, `v`, `dir` or `state` does not hold gets 400; a
    /// preflight gets 204.
    fn read_pair(
        &self,
        mut reader: BufReader<Timed>,
        head: Head,
        origin: &str,
    ) -> Option<PairRequest> {
        let mut stream = reader.get_ref().stream.try_clone().ok()?;
        let (path, query) = head.target.split_once('?').unwrap_or((&head.target, ""));
        if path != "/pair" {
            let _ = stream.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            return None;
        }
        let fetched = head.method != "GET";
        let cors = if fetched { cors(origin) } else { String::new() };
        let refuse = |mut stream: TcpStream| {
            let _ = write!(
                stream,
                "HTTP/1.1 400 Bad Request\r\n{cors}Content-Length: 0\r\nConnection: close\r\n\r\n"
            );
        };
        if head.header("host") != Some(format!("127.0.0.1:{}", self.port).as_str()) {
            refuse(stream);
            return None;
        }
        let message = match head.method.as_str() {
            "GET" => query.to_owned(),
            "OPTIONS" => {
                let _ = write!(
                    stream,
                    "HTTP/1.1 204 No Content\r\n{cors}Access-Control-Allow-Methods: POST\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                return None;
            }
            "POST" if head.header("origin") == Some(origin) => {
                match read_body(&mut reader, head.length) {
                    Some(body) => body,
                    None => {
                        refuse(stream);
                        return None;
                    }
                }
            }
            _ => {
                refuse(stream);
                return None;
            }
        };
        let Some(values) = self.verified(&message) else {
            refuse(stream);
            return None;
        };
        Some(PairRequest {
            stream,
            values,
            cors: fetched.then_some(cors),
        })
    }

    /// The values of `message` after `v`, `dir` and `state`, once its `sig` holds, checked before
    /// any value is decoded, and `v=1`, `dir=to-nxs` and the run's state lead it; `None`
    /// otherwise.
    fn verified(&self, message: &str) -> Option<BTreeMap<String, String>> {
        let (signed, sig) = message.rsplit_once("&sig=")?;
        if !constant_time_eq(signature(&self.mac, signed).as_bytes(), sig.as_bytes()) {
            return None;
        }
        let pairs: Vec<(String, String)> = url::form_urlencoded::parse(signed.as_bytes())
            .into_owned()
            .collect();
        let at = |n: usize| pairs.get(n).map(|(k, v)| (k.as_str(), v.as_str()));
        let form = at(0) == Some(("v", VERSION))
            && at(1) == Some(("dir", TO_NXS))
            && at(2) == Some(("state", self.state.as_str()));
        form.then(|| pairs.into_iter().skip(3).collect())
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
    pub fn page(self, text: &str) {
        page(self.stream, text);
    }

    /// Sends the browser on to `location`, such as the connect page with the pairing's step.
    pub fn redirect(mut self, location: &str) {
        let _ = write!(
            self.stream,
            "HTTP/1.1 303 See Other\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
    }
}

/// The page's `/pair`, with the run's state and a `sig` that held, not answered yet.
pub struct PairRequest {
    stream: TcpStream,
    values: BTreeMap<String, String>,
    /// The CORS headers of the answer to a request the page sent with `fetch`; `None` for a tab.
    cors: Option<String>,
}

impl PairRequest {
    /// The value of `key`, such as `invitation`.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    /// Answers that nxs paired: a tab with a short page of the loopback's own, `fetch` with 200
    /// and `text`.
    pub fn paired(self, text: &str) {
        self.answer("200 OK", text);
    }

    /// Answers that nxs refused the message and changed nothing: 400 to `fetch`.
    pub fn refused(self, text: &str) {
        self.answer("400 Bad Request", text);
    }

    /// Answers that the pairing failed: 502 to `fetch`.
    pub fn failed(self, text: &str) {
        self.answer("502 Bad Gateway", text);
    }

    /// Answers `fetch` with `status` and `text`, and a tab with `text` as a page.
    fn answer(mut self, status: &str, text: &str) {
        let Some(cors) = self.cors else {
            return page(self.stream, text);
        };
        let _ = write!(
            self.stream,
            "HTTP/1.1 {status}\r\n{cors}Content-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
            text.len()
        );
    }

    /// Sends the tab on to `location`, such as the connect page with `step=go`.
    pub fn redirect(mut self, location: &str) {
        let _ = write!(
            self.stream,
            "HTTP/1.1 303 See Other\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
    }
}

/// The largest body the loopback reads: a signed invitation is far smaller.
const MAX_BODY: usize = 64 * 1024;

/// The request line and the headers of one request.
struct Head {
    method: String,
    target: String,
    /// The headers, their names in lower case.
    headers: Vec<(String, String)>,
    /// `Content-Length`, 0 when absent; `None` when it is no number.
    length: Option<usize>,
}

impl Head {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Reads the request line and the headers from `reader`.
fn read_head(reader: &mut BufReader<Timed>) -> Option<Head> {
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split(' ');
    let method = parts.next()?.to_owned();
    let target = parts.next()?.to_owned();
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 || line.trim_end().is_empty() {
            break;
        }
        if headers.len() >= 100 {
            return None;
        }
        let (name, value) = line.split_once(':')?;
        headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
    }
    let length = headers
        .iter()
        .find(|(n, _)| n == "content-length")
        .map_or(Some(0), |(_, v)| v.parse().ok());
    Some(Head {
        method,
        target,
        headers,
        length,
    })
}

/// Reads a body of `length` bytes, at most [`MAX_BODY`], as UTF-8 text.
fn read_body(reader: &mut BufReader<Timed>, length: Option<usize>) -> Option<String> {
    let length = length.filter(|n| *n <= MAX_BODY)?;
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    String::from_utf8(body).ok()
}

/// The origin of `stage`'s connect page: its scheme, host and port.
fn origin(stage: &Stage) -> String {
    url::Url::parse(&stage.connect)
        .map(|url| url.origin().ascii_serialization())
        .unwrap_or_default()
}

/// The CORS headers of an answer to the page of `origin`: that origin alone may read it, and
/// no credentials.
fn cors(origin: &str) -> String {
    format!("Access-Control-Allow-Origin: {origin}\r\nVary: Origin\r\n")
}

/// Answers `stream` with `text` as a plain page.
fn page(mut stream: TcpStream, text: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    );
}

/// The `sig` of `signed`, the text of a message before `&sig=`, under the key `mac` gives
/// (RFC 0012, "The signed messages").
pub fn signature(mac: &str, signed: &str) -> String {
    let key = URL_SAFE_NO_PAD.decode(mac).unwrap_or_default();
    let input = format!("{SIGNED_PREFIX}{signed}");
    URL_SAFE_NO_PAD.encode(hmac(&key, input.as_bytes()))
}

/// HMAC-SHA256 (RFC 2104) of `message` under `key`.
pub fn hmac(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let pad = |byte: u8| block.map(|b| b ^ byte);
    let inner = Sha256::new()
        .chain_update(pad(0x36))
        .chain_update(message)
        .finalize();
    Sha256::new()
        .chain_update(pad(0x5c))
        .chain_update(inner)
        .finalize()
        .into()
}

/// Whether `a` and `b` are equal, in a time that does not depend on where they differ.
pub(crate) fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Serves one request from the browser whose `head` arrived: the callback with `state`, or `None`
/// after answering any other request, such as one for a favicon (404) or a callback whose state is
/// not the run's (400).
fn read_callback(mut stream: TcpStream, head: &Head, state: &str) -> Option<Callback> {
    let url = url::Url::parse(&format!("http://127.0.0.1{}", head.target)).ok()?;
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The vector manufakt.io checks its side against (RFC 0012, "The signed messages"): a made-up
    /// key of the bytes 0 to 31 and a made-up answer to the callback, signed over
    /// "nexus-flow-connect-v1\n" and the text before `&sig=`.
    #[test]
    fn a_fixed_message_has_the_contract_s_signature() {
        let mac = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
        let signed = format!(
            "v=1&dir=to-page&state=c3RhdGUtb2YtdGhlLXJ1bg&step=pair&identity={}&join=browser",
            "ab".repeat(32)
        );
        assert_eq!(
            signature(mac, &signed),
            "tyxveqrt-hWpli5Y_aXWq_X8eNJYz6HRhxkXU_kRDyc"
        );
    }

    /// RFC 4231, test cases 1 and 6 (a key longer than a block).
    #[test]
    fn hmac_is_hmac_sha256() {
        let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(
            hex(&hmac(&[0x0b; 20], b"Hi There")),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        assert_eq!(
            hex(&hmac(
                &[0xaa; 131],
                b"Test Using Larger Than Block-Size Key - Hash Key First"
            )),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }
}
