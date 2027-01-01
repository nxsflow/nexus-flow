//! A fake manufakt.io for the tests of `nxs sign-in` and `nxs sync` on manufakt.io's relay
//! (RFC 0001, "Sync"; NXS-403): one loopback HTTP server that plays both central-infra's broker
//! (OpenID discovery, `/authorize` with PKCE, the device authorization grant of RFC 8628 at
//! `/oidc/device/auth` (NXS-457), `/token`, and RFC 7009's revocation at
//! `/oidc/token/revocation`, the path central-infra's broker serves) and manufakt.io's backend
//! (JSON-RPC 2.0 at `/api`: `relayApi.token`, `relayApi.admission`, `relayApi.accountIdentity`,
//! and `sessionAccountApi.take` (RFC 0012, "The account, signed for the session")),
//! and a [`FakeHost`] whose key store is in memory, whose "browser" follows the broker's
//! redirect to `nxs`'s loopback callback, and whose clock moves only when `nxs` sleeps on it.
//!
//! A relay token the backend gives is accepted by the gate it was given, so a relay that checks
//! the token sees only tokens the backend issued.
//!
//! The token endpoint takes a DPoP proof (RFC 9449; NXS-539, central-infra's CEN-99) as the
//! broker does for `nexus-flow-agent`: a proof that is not an ES256 `dpop+jwt` for `POST` to the
//! token endpoint, signed by the key in its header, is `invalid_dpop_proof`; a device code
//! confirmed with a proof binds its refresh token to the key's thumbprint, and a bound refresh
//! token is refreshed only with a proof of the same key, otherwise `invalid_grant`.

#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use base64::Engine as _;
use nexus_flow_facade::testing::gate::Gate;
use nexus_flow_facade::testing::relay::Relay;
use nxs::manufaktio::{Host, KeyStoreError, SignInItem, Stage};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[path = "manufaktio_agents.rs"]
pub mod agents;

/// A lock that a panic elsewhere does not poison for the fake: a test that panics while it holds
/// one of the fake's locks reports its own failure, not a `PoisonError` of the fake's threads.
pub trait Held<T> {
    fn held(&self) -> MutexGuard<'_, T>;
}

impl<T> Held<T> for Mutex<T> {
    fn held(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// How long a test waits for the browser's threads to end once `nxs` returned.
const BROWSER_WITHIN: Duration = Duration::from_secs(30);

/// The browser's threads: the page's legs, run beside `nxs`, which may still be recording what
/// they saw after `nxs` exited. What they record is read only once they ended.
#[derive(Clone, Default)]
pub struct BrowserThreads(Arc<Mutex<Vec<thread::JoinHandle<()>>>>);

impl BrowserThreads {
    /// Runs `work` on a browser thread.
    pub fn spawn(&self, work: impl FnOnce() + Send + 'static) {
        self.0.held().push(thread::spawn(work));
    }

    /// Waits up to `within` for every browser thread to end, a thread they started included, and
    /// resumes the panic a thread ended with, so that it is the failure the test reports. A thread
    /// still running then is left to run.
    pub fn join(&self, within: Duration) {
        let deadline = Instant::now() + within;
        loop {
            let (ended, running): (Vec<_>, Vec<_>) = std::mem::take(&mut *self.0.held())
                .into_iter()
                .partition(|handle| handle.is_finished());
            let idle = running.is_empty();
            self.0.held().extend(running);
            for handle in ended {
                if let Err(panic) = handle.join() {
                    std::panic::resume_unwind(panic);
                }
            }
            if (idle && self.0.held().is_empty()) || Instant::now() >= deadline {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}

/// What the backend answers to `relayApi.accountIdentity`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Known {
    /// `{known: false}`.
    Unknown,
    /// `{known: true, identity}`.
    Identity(String),
    /// HTTP 500: the answer cannot be read.
    Broken,
}

/// What the fake has seen and how it answers.
#[derive(Debug)]
pub struct State {
    pub known: Known,
    /// The status `relayApi.token` answers with instead of a token, such as 403 or 503.
    pub token_status: Option<u16>,
    /// The status and name `relayApi.admission` answers with instead of an admission, such as
    /// 409 `RelayAdmissionOtherIdentity` once the backend knows another account of the person.
    pub admission_error: Option<(u16, &'static str)>,
    /// The text `relayApi.admission` answers with instead of an admission the relay signed, such
    /// as one that is no admission (NXS-502).
    pub admission_text: Option<&'static str>,
    /// Whether the broker refuses every refresh token, as after a revocation.
    pub refuse_refresh: bool,
    /// Whether the person denies the sign-in in the browser.
    pub deny: bool,
    /// Whether the broker cannot be reached: its discovery document answers 503.
    pub broker_down: bool,
    /// How long a relay token lives, in milliseconds.
    pub token_lifetime_ms: u64,
    pub authorize: Vec<BTreeMap<String, String>>,
    pub token_requests: Vec<BTreeMap<String, String>>,
    /// The `DPoP` header of every token request, in the order of `token_requests`.
    pub token_proofs: Vec<Option<String>>,
    /// Every backend call: its method and the bearer token it carried.
    pub calls: Vec<(String, String)>,
    /// Every backend call's JSON-RPC request, as nxs sent it.
    pub requests: Vec<Value>,
    pub revoked: Vec<String>,
    /// Whether the revocation endpoint answers 503 and revokes nothing.
    pub revoke_down: bool,
    /// Every revocation request, as its form.
    pub revocations: Vec<BTreeMap<String, String>>,
    /// Every device authorization request, as its form.
    pub device_requests: Vec<BTreeMap<String, String>>,
    /// What the broker answers to the polls of a device code, one per poll: `tokens`, or an
    /// OAuth error such as `authorization_pending`, with its `error_description` after a `|`
    /// when it has one. Once it is empty, a poll gets tokens.
    pub device_answers: VecDeque<&'static str>,
    /// How long a device code lasts, in seconds.
    pub device_expires_in: u64,
    /// Whether the discovery document names no device authorization endpoint.
    pub no_device_grant: bool,
    /// What the page signed for a session, by its `id`: `{identity, sig}`, as
    /// `sessionAccountApi.take` answers it (RFC 0012, "The account, signed for the session").
    pub session_accounts: BTreeMap<String, Value>,
    /// Whether `sessionAccountApi.take` waits, up to 30 seconds, until the test stored an answer
    /// for the `id` asked, as the page does once the person clicked.
    pub hold_take: bool,
    /// The grants of agent sessions under pm's grant (CEN-75, CEN-123).
    pub agents: agents::Agents,
    codes: BTreeMap<String, String>,
    device_codes: BTreeSet<String>,
    access: BTreeSet<String>,
    refresh: BTreeSet<String>,
    /// The thumbprint each bound refresh token is bound to.
    bound: BTreeMap<String, String>,
    next: u64,
}

impl State {
    /// Forgets every binding, as for a sign-in confirmed before the broker bound refresh tokens.
    pub fn unbind_all(&mut self) {
        self.bound.clear();
    }

    /// The device code the broker gave last.
    pub fn device_codes_given(&self) -> String {
        self.device_codes.iter().last().cloned().unwrap_or_default()
    }
}

/// The fake broker and backend.
pub struct Manufaktio {
    addr: SocketAddr,
    pub state: Arc<Mutex<State>>,
    gate: Option<Arc<Gate>>,
}

impl Manufaktio {
    /// A fake whose backend answers `known`, with no relay behind it.
    pub fn start(known: Known) -> Manufaktio {
        Self::with_relay(known, None)
    }

    /// A fake whose relay tokens `gate` accepts and whose admissions `relay` signs.
    pub fn with_gate(known: Known, gate: Arc<Gate>, relay: Arc<Relay>) -> Manufaktio {
        Self::with_relay(known, Some((gate, relay)))
    }

    fn with_relay(known: Known, relay: Option<(Arc<Gate>, Arc<Relay>)>) -> Manufaktio {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let state = Arc::new(Mutex::new(State {
            known,
            token_status: None,
            admission_error: None,
            admission_text: None,
            refuse_refresh: false,
            deny: false,
            broker_down: false,
            token_lifetime_ms: 900_000,
            authorize: Vec::new(),
            token_requests: Vec::new(),
            token_proofs: Vec::new(),
            calls: Vec::new(),
            requests: Vec::new(),
            revoked: Vec::new(),
            revoke_down: false,
            revocations: Vec::new(),
            device_requests: Vec::new(),
            device_answers: VecDeque::new(),
            device_expires_in: 600,
            no_device_grant: false,
            session_accounts: BTreeMap::new(),
            hold_take: false,
            agents: agents::Agents::default(),
            codes: BTreeMap::new(),
            device_codes: BTreeSet::new(),
            access: BTreeSet::new(),
            refresh: BTreeSet::new(),
            bound: BTreeMap::new(),
            next: 0,
        }));
        let gate = relay.as_ref().map(|(gate, _)| Arc::clone(gate));
        let shared = Arc::clone(&state);
        let base = format!("http://{addr}");
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (state, relay, base) = (Arc::clone(&shared), relay.clone(), base.clone());
                thread::spawn(move || {
                    let _ = handle(stream, &state, relay.as_ref(), &base);
                });
            }
        });
        Manufaktio { addr, state, gate }
    }

    /// The stage `name` with this fake's URLs, and the gate's relay or an unused one.
    pub fn stage(&self, name: &str) -> Stage {
        let base = format!("http://{}", self.addr);
        Stage {
            name: name.to_owned(),
            issuer: base.clone(),
            client_id: "manufaktio-desktop".to_owned(),
            resource: format!("https://app.{name}.example/api"),
            backend: format!("{base}/api"),
            connect: format!("{base}/{name}/connect"),
            relay: self
                .gate
                .as_ref()
                .map_or_else(|| "ws://127.0.0.1:9/".to_owned(), |g| g.url()),
        }
    }

    /// Makes every access token the broker gave so far invalid, as when they expire.
    pub fn expire_access_tokens(&self) {
        self.state.held().access.clear();
    }

    /// Makes every refresh token the broker gave so far invalid, as after a revocation; a new
    /// sign-in gets a new one that holds.
    pub fn revoke_refresh_tokens(&self) {
        self.state.held().refresh.clear();
    }

    /// Every token request of `grant_type`, as its form.
    pub fn token_requests_of(&self, grant_type: &str) -> Vec<BTreeMap<String, String>> {
        let state = self.state.held();
        state
            .token_requests
            .iter()
            .filter(|r| r.get("grant_type").map(String::as_str) == Some(grant_type))
            .cloned()
            .collect()
    }

    /// The `DPoP` header of every token request of `grant_type`.
    pub fn proofs_of(&self, grant_type: &str) -> Vec<Option<String>> {
        let state = self.state.held();
        state
            .token_requests
            .iter()
            .zip(&state.token_proofs)
            .filter(|(r, _)| r.get("grant_type").map(String::as_str) == Some(grant_type))
            .map(|(_, p)| p.clone())
            .collect()
    }

    /// The token endpoint, the `htu` of every proof.
    pub fn token_endpoint(&self) -> String {
        format!("http://{}/token", self.addr)
    }

    pub fn methods(&self) -> Vec<String> {
        let state = self.state.held();
        state.calls.iter().map(|(m, _)| m.clone()).collect()
    }
}

/// What the loopback answered a request of the connect page: its status and `Location`, if any.
pub type Landed = (u16, Option<String>);

/// What runs with the URL before the fake browser goes to it.
pub type BeforeOpen = Box<dyn Fn(&str) + Send>;

/// A host whose stages point at a fake, whose key store is a map, and whose browser follows the
/// broker's redirect.
pub struct FakeHost {
    stages: BTreeMap<String, Stage>,
    /// The key store: each refresh token under its item's account.
    pub keys: Mutex<BTreeMap<String, String>>,
    pub opened: Mutex<Vec<String>>,
    /// Whether the key store cannot be reached; a test may set it after the sign-in.
    pub no_key_store: AtomicBool,
    /// The key store holds the refresh token but refuses it to this build, as a macOS keychain
    /// refuses an item a build with another signature stored (NXS-576).
    pub refuses_key_store: AtomicBool,
    /// The host's clock: it moves only when `nxs` sleeps.
    pub clock: Mutex<SystemTime>,
    /// Every sleep `nxs` asked for.
    pub sleeps: Mutex<Vec<Duration>>,
    /// How long the setup waits for the account's other devices in a space it moved; the real
    /// host's when `None`.
    pub account_devices_wait: Mutex<Option<Duration>>,
    /// How long the setup waits for the space `nexus-flow.toml` names when the file names no
    /// account or another than the device joined; 3 seconds when `None` (NXS-701).
    pub named_space_wait: Mutex<Option<Duration>>,
    /// How long it waits when the file names the account the device joined; 10 minutes when
    /// `None` (NXS-701).
    pub project_space_wait: Mutex<Option<Duration>>,
    /// The stages this build offers, as its release ring has them; both, as a build from source.
    pub offered: Mutex<Vec<String>>,
    /// What the loopback answered the connect page each time the page reached it: its status and
    /// `Location`, if any.
    landed: Arc<Mutex<Vec<Landed>>>,
    /// Where the browser keeps its pairing database, and the relay URL with the relay token it
    /// syncs through; without it the page stops after leg 1.
    pub browser: Mutex<Option<(std::path::PathBuf, String)>>,
    /// What became of the browser's wait once the page handed its invitation to `nxs`.
    browser_paired: Arc<Mutex<Option<Result<(), String>>>>,
    /// How long the browser takes, once the hand-off was answered, before it records what became
    /// of its wait, as a slow machine may: `nxs` may have exited by then.
    pub lag: Mutex<Duration>,
    /// The forged `/pair` requests the page sends the loopback before the real one: `sig` (an
    /// HMAC that does not hold), `dir` (signed for the other direction), `v` (another version) or
    /// `state` (another run's), each signed as the contract has it but for the forgery.
    pub forgeries: Mutex<Vec<&'static str>>,
    /// Whether the browser is no device of the account yet, so that with `join=nxs` the page
    /// hands over an invitation of its own, as with `join=both`.
    pub no_device: AtomicBool,
    /// How the page hands its invitation to the loopback: `None` in a new tab (`GET /pair`, the
    /// fallback), else with `fetch` (`POST /pair`), after the probes it holds.
    pub fetch: Mutex<Option<Fetch>>,
    /// What the loopback answered each request the page made with `fetch`, a preflight included.
    fetched: Arc<Mutex<Vec<Fetched>>>,
    /// Whether no browser opens on this machine, as on a server reached by SSH.
    pub no_browser: AtomicBool,
    /// Runs with the URL before the browser goes to it, such as a request that reaches the
    /// loopback first.
    pub before_open: Mutex<Option<BeforeOpen>>,
    /// What `nxs` wrote to stderr, where its lines go when stdout is no terminal.
    pub stderr: Arc<Mutex<Vec<u8>>>,
    /// Connections to the loopback that send nothing, opened before each request the browser
    /// sends it, and held open until the test ends.
    pub idle: Idle,
    /// The browser's threads, which a read of what the browser recorded waits for.
    threads: BrowserThreads,
}

/// Connections to the loopback that send nothing: `count` of them before each request the
/// browser sends it, all held open in `held`. With `early`, the browser also opens a connection
/// before the callback and sends its hand-off to `/pair` over it later.
#[derive(Clone, Default)]
pub struct Idle {
    pub count: Arc<std::sync::atomic::AtomicUsize>,
    held: Arc<Mutex<Vec<TcpStream>>>,
    pub early: Arc<AtomicBool>,
    early_stream: Arc<Mutex<Option<TcpStream>>>,
}

impl Idle {
    /// Opens `count` connections to the loopback on `port` and holds them.
    fn open(&self, port: &str) {
        for _ in 0..self.count.load(Ordering::SeqCst) {
            if let Ok(stream) = TcpStream::connect(format!("127.0.0.1:{port}")) {
                self.held.held().push(stream);
            }
        }
    }

    /// Opens the early connection to the loopback on `port`, with `early` set.
    fn open_early(&self, port: &str) {
        if self.early.load(Ordering::SeqCst) {
            *self.early_stream.held() = TcpStream::connect(format!("127.0.0.1:{port}")).ok();
        }
    }

    /// How many of the held connections are still open: the loopback has not closed them.
    pub fn open_now(&self) -> usize {
        let mut held = self.held.held();
        held.iter_mut().filter(|stream| still_open(stream)).count()
    }
}

/// Whether the other end has not closed `stream`.
pub fn still_open(stream: &TcpStream) -> bool {
    let _ = stream.set_nonblocking(true);
    let open = matches!(
        stream.peek(&mut [0; 1]),
        Err(ref e) if e.kind() == io::ErrorKind::WouldBlock
    );
    let _ = stream.set_nonblocking(false);
    open
}

/// The page's hand-off with `fetch` (RFC 0012, "The request to the loopback").
#[derive(Debug, Clone, Default)]
pub struct Fetch {
    /// The requests the page sends `/pair` before its hand-off, each answered without ending the
    /// run.
    pub probes: Vec<Probe>,
    /// What the hand-off carries instead of the browser's invitation: `Some("")` for no
    /// invitation, `Some(text)` for a text that is no invitation, signed as the contract has it.
    pub instead: Option<&'static str>,
}

/// A request to `/pair` before the hand-off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Probe {
    /// `OPTIONS /pair`, a preflight.
    Preflight,
    /// The hand-off's `POST` from another origin.
    Origin,
    /// The hand-off's `POST` with another `Host`.
    Host,
    /// The fallback's `GET` with another `Host`.
    HostTab,
    /// The hand-off's `POST`, forged as `forged` has it: `sig`, `dir`, `v` or `state`.
    Forged(&'static str),
}

/// The loopback's answer to a request the page made with `fetch`: its status and its headers,
/// their names in lower case.
#[derive(Debug, Clone)]
pub struct Fetched {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
}

impl FakeHost {
    /// A host whose `prod` and `staging` stages point at `fake`.
    pub fn on(fake: &Manufaktio) -> Arc<FakeHost> {
        let stages = ["prod", "staging"]
            .into_iter()
            .map(|name| (name.to_owned(), fake.stage(name)))
            .collect();
        Arc::new(FakeHost {
            stages,
            keys: Mutex::new(BTreeMap::new()),
            opened: Mutex::new(Vec::new()),
            no_key_store: AtomicBool::new(false),
            refuses_key_store: AtomicBool::new(false),
            clock: Mutex::new(SystemTime::now()),
            sleeps: Mutex::new(Vec::new()),
            account_devices_wait: Mutex::new(None),
            named_space_wait: Mutex::new(None),
            project_space_wait: Mutex::new(None),
            offered: Mutex::new(vec!["staging".to_owned(), "prod".to_owned()]),
            landed: Arc::new(Mutex::new(Vec::new())),
            browser: Mutex::new(None),
            browser_paired: Arc::new(Mutex::new(None)),
            lag: Mutex::new(Duration::ZERO),
            forgeries: Mutex::new(Vec::new()),
            no_device: AtomicBool::new(false),
            fetch: Mutex::new(None),
            fetched: Arc::new(Mutex::new(Vec::new())),
            no_browser: AtomicBool::new(false),
            before_open: Mutex::new(None),
            stderr: Arc::new(Mutex::new(Vec::new())),
            idle: Idle::default(),
            threads: BrowserThreads::default(),
        })
    }

    /// Makes this build offer only `stages`, as a released build of a ring does.
    pub fn offer(&self, stages: &[&str]) {
        *self.offered.held() = stages.iter().map(|s| (*s).to_owned()).collect();
    }

    /// The fragment of the connect URL the browser opened last, as its keys and values.
    pub fn fragment(&self) -> BTreeMap<String, String> {
        let opened = self.opened.held();
        let url = opened.last().cloned().unwrap_or_default();
        let fragment = url.split_once('#').map(|(_, f)| f).unwrap_or_default();
        form(fragment.as_bytes())
    }

    /// The stage whose connect page `url` is, if it is one.
    fn connect_page(&self, url: &str) -> Option<Stage> {
        let page = url.split_once('#').map(|(page, _)| page)?;
        self.stages.values().find(|s| s.connect == page).cloned()
    }

    /// Moves the host's clock on by `by`, as if that much time passed.
    pub fn advance(&self, by: Duration) {
        *self.clock.held() += by;
    }

    /// The host's clock, in seconds since the Unix epoch.
    pub fn now_secs(&self) -> u64 {
        self.clock
            .held()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    pub fn slept(&self) -> Vec<u64> {
        self.sleeps.held().iter().map(Duration::as_secs).collect()
    }

    /// The refresh token of a sign-in to `stage`, of whichever data directory signed in.
    pub fn refresh_token_of(&self, stage: &str) -> Option<String> {
        let account = format!("manufaktio-{stage}");
        let keys = self.keys.held();
        keys.iter()
            .find(|(item, _)| {
                item.as_str() == account
                    || item
                        .strip_prefix(&account)
                        .is_some_and(|rest| rest.starts_with('-'))
            })
            .map(|(_, token)| token.clone())
    }

    /// What became of the browser's wait once the page handed its invitation to `nxs`, read once
    /// the browser's threads ended.
    pub fn browser_paired(&self) -> Option<Result<(), String>> {
        self.browser_paired_within(BROWSER_WITHIN)
    }

    /// What became of the browser's wait, waiting up to `within` for the browser's threads to
    /// end: the browser records it on its own thread, which may end after `nxs` returned.
    pub fn browser_paired_within(&self, within: Duration) -> Option<Result<(), String>> {
        self.threads.join(within);
        self.browser_paired.held().clone()
    }

    /// What the loopback answered the connect page each time the page reached it, read once the
    /// browser's threads ended.
    pub fn landed(&self) -> Vec<Landed> {
        self.threads.join(BROWSER_WITHIN);
        self.landed.held().clone()
    }

    /// What the loopback answered each request the page made with `fetch`, read once the
    /// browser's threads ended.
    pub fn fetched(&self) -> Vec<Fetched> {
        self.threads.join(BROWSER_WITHIN);
        self.fetched.held().clone()
    }

    /// Where a request a test makes as the browser records what the loopback answered it, and
    /// the threads it runs on, so that `landed` waits for them too.
    pub fn browser_side(&self) -> (Arc<Mutex<Vec<Landed>>>, BrowserThreads) {
        (Arc::clone(&self.landed), self.threads.clone())
    }

    /// What `nxs` wrote to stderr.
    pub fn said_on_stderr(&self) -> String {
        String::from_utf8_lossy(&self.stderr.held()).into_owned()
    }

    /// The browser goes to `url`, as a person who opened it there: the connect page, or the
    /// broker's redirect to the loopback.
    pub fn visit(&self, url: &str) {
        if let Some(stage) = self.connect_page(url) {
            let fragment = form(url.split_once('#').unwrap().1.as_bytes());
            let landed = Arc::clone(&self.landed);
            let browser = Browser {
                database: self.browser.held().clone(),
                paired: Arc::clone(&self.browser_paired),
                lag: *self.lag.held(),
                forgeries: self.forgeries.held().clone(),
                no_device: self.no_device.load(Ordering::SeqCst),
                landed: Arc::clone(&self.landed),
                fetch: self.fetch.held().clone(),
                fetched: Arc::clone(&self.fetched),
                origin: origin(&stage.connect),
                idle: self.idle.clone(),
            };
            self.threads.spawn(move || {
                let answer = connect_page(&stage, &fragment, &browser.idle);
                landed.held().push(answer.clone());
                if let (_, Some(location)) = answer {
                    leg_two(&fragment, &location, browser);
                }
            });
            return;
        }
        let url = url.to_owned();
        self.threads.spawn(move || {
            let agent = ureq::AgentBuilder::new().redirects(0).build();
            let location = match agent.get(&url).call() {
                Ok(response) => response.header("Location").map(str::to_owned),
                Err(ureq::Error::Status(_, response)) => {
                    response.header("Location").map(str::to_owned)
                }
                Err(_) => None,
            };
            if let Some(location) = location {
                let _ = agent.get(&location).call();
            }
        });
    }
}

/// stderr, kept for the test.
struct Kept(Arc<Mutex<Vec<u8>>>);

impl Write for Kept {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.held().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Host for FakeHost {
    fn stage(&self, name: &str) -> Option<Stage> {
        self.stages.get(name).cloned()
    }

    fn offered(&self) -> Vec<String> {
        self.offered.held().clone()
    }

    fn open_browser(&self, url: &str) -> io::Result<()> {
        self.opened.held().push(url.to_owned());
        if self.no_browser.load(Ordering::SeqCst) {
            return Err(io::Error::other("no browser on this machine"));
        }
        if let Some(before) = self.before_open.held().as_ref() {
            before(url);
        }
        self.visit(url);
        Ok(())
    }

    fn stderr(&self) -> Box<dyn Write + Send> {
        Box::new(Kept(Arc::clone(&self.stderr)))
    }

    fn refresh_token(&self, item: &SignInItem) -> Result<Option<String>, KeyStoreError> {
        if self.refuses_key_store.load(Ordering::SeqCst) {
            return Err(KeyStoreError::Refused {
                account: item.account().to_owned(),
            });
        }
        if self.no_key_store.load(Ordering::SeqCst) {
            return Err(KeyStoreError::Unreachable(
                "no key store in this test".to_owned(),
            ));
        }
        Ok(self.keys.held().get(item.account()).cloned())
    }

    fn keep_refresh_token(&self, item: &SignInItem, token: &str) -> Result<(), KeyStoreError> {
        if self.refuses_key_store.load(Ordering::SeqCst) {
            return Err(KeyStoreError::Refused {
                account: item.account().to_owned(),
            });
        }
        if self.no_key_store.load(Ordering::SeqCst) {
            return Err(KeyStoreError::Unreachable(
                "no key store in this test".to_owned(),
            ));
        }
        self.keys
            .held()
            .insert(item.account().to_owned(), token.to_owned());
        Ok(())
    }

    fn forget_refresh_token(&self, item: &SignInItem) -> Result<(), KeyStoreError> {
        if self.refuses_key_store.load(Ordering::SeqCst) {
            return Err(KeyStoreError::Refused {
                account: item.account().to_owned(),
            });
        }
        if self.no_key_store.load(Ordering::SeqCst) {
            return Err(KeyStoreError::Unreachable(
                "no key store in this test".to_owned(),
            ));
        }
        self.keys.held().remove(item.account());
        Ok(())
    }

    fn now(&self) -> SystemTime {
        *self.clock.held()
    }

    fn sleep(&self, duration: Duration) {
        self.sleeps.held().push(duration);
        self.advance(duration);
    }

    fn account_devices_wait(&self) -> Duration {
        self.account_devices_wait
            .held()
            .unwrap_or(Duration::from_secs(30))
    }

    fn named_space_wait(&self, projects: bool) -> Duration {
        match projects {
            true => self
                .project_space_wait
                .held()
                .unwrap_or(Duration::from_secs(600)),
            false => self
                .named_space_wait
                .held()
                .unwrap_or(Duration::from_secs(3)),
        }
    }

    fn host_name(&self) -> String {
        "runner-7f3a".to_owned()
    }
}

/// manufakt.io's connect page, as RFC 0012 has it for leg 1: it reads the fragment, and after the
/// person's confirmation sends the browser to the broker's authorization endpoint with `nxs`'s
/// values, which redirects to the loopback. What the loopback answered is returned.
fn connect_page(
    stage: &Stage,
    fragment: &BTreeMap<String, String>,
    idle: &Idle,
) -> (u16, Option<String>) {
    let get = |key: &str| fragment.get(key).cloned().unwrap_or_default();
    let mut authorize = url::Url::parse(&format!("{}/authorize", stage.issuer)).unwrap();
    authorize
        .query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", "manufaktio-desktop")
        .append_pair(
            "redirect_uri",
            &format!("http://127.0.0.1:{}/callback", get("port")),
        )
        .append_pair("scope", "openid email groups offline_access app:api")
        .append_pair("state", &get("state"))
        .append_pair("code_challenge", &get("challenge"))
        .append_pair("code_challenge_method", "S256")
        .append_pair("resource", &stage.resource)
        .append_pair("prompt", "consent");
    let agent = ureq::AgentBuilder::new().redirects(0).build();
    let location = |r: &ureq::Response| r.header("Location").map(str::to_owned);
    let answer = |result: Result<ureq::Response, ureq::Error>| match result {
        Ok(r) => (r.status(), location(&r)),
        Err(ureq::Error::Status(status, r)) => (status, location(&r)),
        Err(_) => (0, None),
    };
    let (_, callback) = answer(agent.get(authorize.as_str()).call());
    match callback {
        Some(callback) => {
            idle.open_early(&get("port"));
            idle.open(&get("port"));
            answer(agent.get(&callback).call())
        }
        None => (0, None),
    }
}

/// The browser's side of leg 2, as the page drives it.
struct Browser {
    database: Option<(std::path::PathBuf, String)>,
    paired: Arc<Mutex<Option<Result<(), String>>>>,
    lag: Duration,
    forgeries: Vec<&'static str>,
    no_device: bool,
    landed: Arc<Mutex<Vec<Landed>>>,
    fetch: Option<Fetch>,
    fetched: Arc<Mutex<Vec<Fetched>>>,
    /// The connect page's origin, which the page's `fetch` sends as `Origin`.
    origin: String,
    idle: Idle,
}

/// The origin of `url`: its scheme, host and port.
pub fn origin(url: &str) -> String {
    url::Url::parse(url).unwrap().origin().ascii_serialization()
}

/// Sends the loopback on `port` one raw HTTP request, as a browser would: `method` on `target`,
/// with `headers` and `body`, and reads the answer to its end.
pub fn raw(
    port: &str,
    method: &str,
    target: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> Fetched {
    let mut request = format!("{method} {target} HTTP/1.1\r\n");
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str(&format!(
        "Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    ));
    let answer = TcpStream::connect(format!("127.0.0.1:{port}")).and_then(|mut stream| {
        stream.write_all(request.as_bytes())?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        Ok(answer)
    });
    let answer = answer.unwrap_or_default();
    let head = answer.split("\r\n\r\n").next().unwrap_or_default();
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .and_then(|status| status.parse().ok())
        .unwrap_or(0);
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_lowercase(), value.trim().to_owned()))
        .collect();
    Fetched { status, headers }
}

/// Sends `GET target` to the loopback on `port` over `stream`, and gives the answer's status.
fn get_on(mut stream: TcpStream, port: &str, target: &str) -> u16 {
    let request =
        format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    let mut answer = String::new();
    let _ = stream
        .write_all(request.as_bytes())
        .and_then(|()| stream.read_to_string(&mut answer));
    answer
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or(0)
}

/// The page hands `message` to the loopback with `fetch`, after `fetch`'s probes, and records
/// each answer.
fn hand_over(run: &BTreeMap<String, String>, message: &str, browser: &Browser, fetch: &Fetch) {
    let port = &run["port"];
    let host = format!("127.0.0.1:{port}");
    let send = |method: &str, target: &str, host: &str, origin: &str, body: &str| {
        let headers = [
            ("Host", host),
            ("Origin", origin),
            ("Content-Type", "text/plain;charset=UTF-8"),
        ];
        let answer = raw(port, method, target, &headers, body);
        browser.fetched.held().push(answer);
    };
    let origin = browser.origin.as_str();
    for probe in &fetch.probes {
        match probe {
            Probe::Preflight => {
                let headers = [
                    ("Host", host.as_str()),
                    ("Origin", origin),
                    ("Access-Control-Request-Method", "POST"),
                    ("Access-Control-Request-Headers", "content-type"),
                ];
                let answer = raw(port, "OPTIONS", "/pair", &headers, "");
                browser.fetched.held().push(answer);
            }
            Probe::Origin => send("POST", "/pair", &host, "https://elsewhere.example", message),
            Probe::Host => send(
                "POST",
                "/pair",
                &format!("localhost:{port}"),
                origin,
                message,
            ),
            Probe::HostTab => send(
                "GET",
                &format!("/pair?{message}"),
                &format!("rebound.example:{port}"),
                origin,
                "",
            ),
            Probe::Forged(kind) => {
                send("POST", "/pair", &host, origin, &forged(run, message, kind))
            }
        }
    }
    let message = match fetch.instead {
        None => message.to_owned(),
        Some("") => to_nxs(run, &[]),
        Some(text) => to_nxs(run, &[("invitation", text)]),
    };
    send("POST", "/pair", &host, origin, &message);
}

/// HMAC-SHA256 (RFC 2104) of `message` under `key`.
pub fn hmac(key: &[u8], message: &[u8]) -> Vec<u8> {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let pad = |byte: u8| block.iter().map(|b| b ^ byte).collect::<Vec<u8>>();
    let inner = Sha256::new()
        .chain_update(pad(0x36))
        .chain_update(message)
        .finalize();
    Sha256::new()
        .chain_update(pad(0x5c))
        .chain_update(inner)
        .finalize()
        .to_vec()
}

/// The `sig` of `signed` under the run's `mac`, as RFC 0012's "The signed messages" has it: the
/// HMAC-SHA256 of "nexus-flow-connect-v1\n" and the text, base64url without padding.
pub fn sig(mac: &str, signed: &str) -> String {
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let input = format!("nexus-flow-connect-v1\n{signed}");
    b64.encode(hmac(&b64.decode(mac).unwrap(), input.as_bytes()))
}

/// The values of a message `nxs` sent the page, once its `sig`, its `v` and its `dir=to-page`
/// hold, the HMAC checked before any value is decoded; `None` otherwise.
fn to_page(run: &BTreeMap<String, String>, fragment: &str) -> Option<BTreeMap<String, String>> {
    let (signed, given) = fragment.rsplit_once("&sig=")?;
    if sig(&run["mac"], signed) != given || !signed.starts_with("v=1&dir=to-page&state=") {
        return None;
    }
    let values = form(signed.as_bytes());
    (values.get("state") == Some(&run["state"])).then_some(values)
}

/// A message to the loopback: `v=1&dir=to-nxs&state=…`, then `pairs`, and `sig` last.
fn to_nxs(run: &BTreeMap<String, String>, pairs: &[(&str, &str)]) -> String {
    let mut message = url::form_urlencoded::Serializer::new(String::new());
    message
        .append_pair("v", "1")
        .append_pair("dir", "to-nxs")
        .append_pair("state", &run["state"]);
    for (key, value) in pairs {
        message.append_pair(key, value);
    }
    let message = message.finish();
    format!("{message}&sig={}", sig(&run["mac"], &message))
}

/// `message`, a correct one to the loopback, made into the forgery `kind`, signed as the contract
/// has it unless the forgery is the signature itself.
fn forged(run: &BTreeMap<String, String>, message: &str, kind: &str) -> String {
    let (signed, _) = message.rsplit_once("&sig=").unwrap();
    let signed = match kind {
        "sig" => return format!("{signed}&sig=AAAA"),
        "dir" => signed.replacen("dir=to-nxs", "dir=to-page", 1),
        "v" => signed.replacen("v=1", "v=2", 1),
        _ => signed.replacen(&format!("state={}", run["state"]), "state=another-run", 1),
    };
    format!("{signed}&sig={}", sig(&run["mac"], &signed))
}

/// The page after the callback (RFC 0012, "Leg 2: the pairing"): it checks the HMAC of the
/// fragment `nxs` redirected it with, and with `join=browser` opens its pairing database, waits
/// for the account, and hands its invitation to the loopback's `/pair` in a new tab, or with
/// `fetch` when the host says so.
fn leg_two(run: &BTreeMap<String, String>, location: &str, browser: Browser) {
    let Some((_, fragment)) = location.split_once('#') else {
        return;
    };
    let Some((signed, given)) = fragment.rsplit_once("&sig=") else {
        return;
    };
    if sig(&run["mac"], signed) != given {
        browser.landed.held().push((0, Some("bad sig".to_owned())));
        return;
    }
    let step = form(signed.as_bytes());
    if step.get("step").map(String::as_str) != Some("pair") {
        return;
    }
    let Some((folder, url)) = browser.database.clone() else {
        return;
    };
    if step.get("join").map(String::as_str) == Some("nxs") && !browser.no_device {
        return nxs_joins(run, &step, &folder, &url, browser);
    }
    if step.get("join").map(String::as_str) == Some("nxs") {
        // join=both: the page turns nxs into both and hands over its own invitation.
        let waiting =
            crate::common::block_on(nexus_flow_facade::testing::pairing::Waiting::device(
                &folder.with_extension("both"),
                &url,
                &step["identity"],
            ));
        let message = to_nxs(run, &[("invitation", waiting.invitation())]);
        let status = match &browser.fetch {
            Some(fetch) => {
                hand_over(run, &message, &browser, fetch);
                browser.fetched.held().last().map_or(0, |a| a.status)
            }
            None => {
                let url = format!("http://127.0.0.1:{}/pair?{message}", run["port"]);
                let agent = ureq::AgentBuilder::new().redirects(0).build();
                let status = match agent.get(&url).call() {
                    Ok(r) => r.status(),
                    Err(ureq::Error::Status(status, _)) => status,
                    Err(_) => 0,
                };
                browser.landed.held().push((status, None));
                status
            }
        };
        // `nxs` answers the hand-off only once it paired the browser, or failed to; a wait it
        // never answered would only lapse.
        if status == 200 && browser.fetch.as_ref().is_none_or(|f| f.instead.is_none()) {
            *browser.paired.held() = Some(waiting.outcome());
        }
        return;
    }
    if step.get("join").map(String::as_str) != Some("browser") {
        return;
    }
    let waiting = crate::common::block_on(nexus_flow_facade::testing::pairing::Waiting::device(
        &folder,
        &url,
        &step["identity"],
    ));
    let message = to_nxs(run, &[("invitation", waiting.invitation())]);
    if let Some(fetch) = &browser.fetch {
        hand_over(run, &message, &browser, fetch);
        if fetch.instead.is_none() {
            let outcome = waiting.outcome();
            thread::sleep(browser.lag);
            *browser.paired.held() = Some(outcome);
        }
        return;
    }
    let pair = |message: &str| {
        browser.idle.open(&run["port"]);
        let url = format!("http://127.0.0.1:{}/pair?{message}", run["port"]);
        let agent = ureq::AgentBuilder::new().redirects(0).build();
        let status = match agent.get(&url).call() {
            Ok(r) => r.status(),
            Err(ureq::Error::Status(status, _)) => status,
            Err(_) => 0,
        };
        browser.landed.held().push((status, None));
    };
    for kind in &browser.forgeries {
        pair(&forged(run, &message, kind));
    }
    let early = browser.idle.early_stream.held().take();
    if let Some(stream) = early {
        // The tab's GET over the connection opened before the callback; when that is not
        // answered with 200, the tab tries again over a new one, so the run still ends.
        let status = get_on(stream, &run["port"], &format!("/pair?{message}"));
        browser.landed.held().push((status, None));
        if status != 200 {
            pair(&message);
        }
    } else {
        pair(&message);
    }
    *browser.paired.held() = Some(waiting.outcome());
}

/// The page with `join=nxs` (RFC 0012, "Leg 2: the pairing"): a device of the account, here the
/// browser's database in `folder`, sends its account's identity to the loopback's `/pair` in the
/// same tab, and once `nxs` waits and sends it on with `step=go`, pairs `nxs`'s invitation through
/// the relay with no click.
fn nxs_joins(
    run: &BTreeMap<String, String>,
    step: &BTreeMap<String, String>,
    folder: &std::path::Path,
    url: &str,
    browser: Browser,
) {
    let device = crate::common::block_on(nexus_flow_facade::testing::pairing::AccountDevice::open(
        folder, url,
    ));
    let message = to_nxs(run, &[("account", &device.identity().unwrap_or_default())]);
    let pair = format!("http://127.0.0.1:{}/pair?{message}", run["port"]);
    let agent = ureq::AgentBuilder::new().redirects(0).build();
    let (status, location) = match agent.get(&pair).call() {
        Ok(r) => (r.status(), r.header("Location").map(str::to_owned)),
        Err(ureq::Error::Status(status, r)) => (status, r.header("Location").map(str::to_owned)),
        Err(_) => (0, None),
    };
    browser.landed.held().push((status, location.clone()));
    let Some((_, fragment)) = location.as_deref().and_then(|l| l.split_once('#')) else {
        return;
    };
    let go = to_page(run, fragment).unwrap_or_default();
    if go.get("step").map(String::as_str) != Some("go") {
        browser.landed.held().push((0, Some("bad go".to_owned())));
        return;
    }
    *browser.paired.held() = Some(device.pair(&step["invitation"]));
}

/// One HTTP request.
struct Request {
    method: String,
    path: String,
    query: BTreeMap<String, String>,
    bearer: Option<String>,
    dpop: Option<String>,
    body: Vec<u8>,
}

/// One HTTP response.
struct Response {
    status: u16,
    location: Option<String>,
    body: String,
}

impl Response {
    fn json(status: u16, body: Value) -> Response {
        Response {
            status,
            location: None,
            body: body.to_string(),
        }
    }
}

fn handle(
    mut stream: TcpStream,
    state: &Mutex<State>,
    relay: Option<&(Arc<Gate>, Arc<Relay>)>,
    base: &str,
) -> io::Result<()> {
    let request = read(&mut stream)?;
    let response = route(&request, state, relay, base);
    let reason = match response.status {
        200 => "OK",
        302 => "Found",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    };
    let location = response
        .location
        .map(|l| format!("Location: {l}\r\n"))
        .unwrap_or_default();
    write!(
        stream,
        "HTTP/1.1 {} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{location}Connection: close\r\n\r\n{}",
        response.status,
        response.body.len(),
        response.body
    )
}

fn route(
    request: &Request,
    state: &Mutex<State>,
    relay: Option<&(Arc<Gate>, Arc<Relay>)>,
    base: &str,
) -> Response {
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/.well-known/openid-configuration") if state.held().broker_down => {
            Response::json(503, json!({}))
        }
        ("GET", "/.well-known/openid-configuration") => {
            let mut document = json!({
                "issuer": base,
                "authorization_endpoint": format!("{base}/authorize"),
                "token_endpoint": format!("{base}/token"),
                "revocation_endpoint": format!("{base}/oidc/token/revocation"),
            });
            if !state.held().no_device_grant {
                document["device_authorization_endpoint"] =
                    json!(format!("{base}/oidc/device/auth"));
            }
            Response::json(200, document)
        }
        ("POST", "/oidc/device/auth") => device(&form(&request.body), state, base),
        ("GET", "/oidc/agents/pm-grant") => agents::pm_grant(request, &mut state.held()),
        ("POST", "/oidc/agents/sessions/confirm") => agents::confirm(request, &mut state.held()),
        ("POST", "/oidc/agents/sessions/revoke") => agents::revoke(request, &mut state.held()),
        ("GET", "/authorize") => authorize(&request.query, state),
        ("POST", "/token") => token(&form(&request.body), request.dpop.as_deref(), state, base),
        ("POST", "/oidc/token/revocation") => {
            let form = form(&request.body);
            let mut state = state.held();
            if state.revoke_down {
                return Response::json(503, json!({}));
            }
            if let Some(token) = form.get("token") {
                state.agents.revoked(token);
                state.refresh.remove(token);
                state.revoked.push(token.clone());
            }
            state.revocations.push(form);
            Response::json(200, json!({}))
        }
        ("POST", "/api") => backend(request, state, relay),
        _ => Response::json(404, json!({})),
    }
}

fn authorize(query: &BTreeMap<String, String>, state: &Mutex<State>) -> Response {
    let mut state = state.held();
    state.authorize.push(query.clone());
    let redirect = query.get("redirect_uri").cloned().unwrap_or_default();
    let given = query.get("state").cloned().unwrap_or_default();
    if state.deny {
        return Response {
            status: 302,
            location: Some(format!("{redirect}?error=access_denied&state={given}")),
            body: String::new(),
        };
    }
    state.next += 1;
    let code = format!("code{}", state.next);
    let challenge = query.get("code_challenge").cloned().unwrap_or_default();
    state.codes.insert(code.clone(), challenge);
    Response {
        status: 302,
        location: Some(format!("{redirect}?code={code}&state={given}")),
        body: String::new(),
    }
}

fn token(
    form: &BTreeMap<String, String>,
    dpop: Option<&str>,
    state: &Mutex<State>,
    base: &str,
) -> Response {
    let mut state = state.held();
    state.token_requests.push(form.clone());
    state.token_proofs.push(dpop.map(str::to_owned));
    let jkt = match dpop.map(|proof| check_proof(proof, &format!("{base}/token"))) {
        Some(Err(why)) => {
            return Response::json(
                400,
                json!({"error": "invalid_dpop_proof", "error_description": why}),
            )
        }
        Some(Ok(proof)) => Some(proof.jkt),
        None => None,
    };
    let grant = form.get("grant_type").map(String::as_str);
    let ok = match grant {
        Some("authorization_code") => {
            let challenge = form.get("code").and_then(|c| state.codes.remove(c));
            let verifier = form.get("code_verifier").cloned().unwrap_or_default();
            let computed = base64::engine::general_purpose::URL_SAFE_NO_PAD
                .encode(Sha256::digest(verifier.as_bytes()));
            challenge == Some(computed) && form.contains_key("resource")
        }
        Some("urn:ietf:params:oauth:grant-type:device_code") => {
            let known = form
                .get("device_code")
                .is_some_and(|c| state.device_codes.contains(c));
            let bound_pending = form
                .get("device_code")
                .is_some_and(|c| state.agents.pending(c));
            let answer = match known {
                true if bound_pending => "authorization_pending",
                true => state.device_answers.pop_front().unwrap_or("tokens"),
                false => "expired_token",
            };
            if answer != "tokens" {
                let (error, description) = match answer.split_once('|') {
                    Some((error, description)) => (error, Some(description)),
                    None => (answer, None),
                };
                if matches!(error, "access_denied" | "expired_token" | "invalid_grant") {
                    if let Some(code) = form.get("device_code") {
                        state.device_codes.remove(code);
                    }
                }
                let body = match description {
                    Some(description) => {
                        json!({"error": error, "error_description": description})
                    }
                    None => json!({"error": error}),
                };
                return Response::json(400, body);
            }
            if let Some(code) = form.get("device_code") {
                state.device_codes.remove(code);
            }
            true
        }
        Some("refresh_token") => {
            let given = form.get("refresh_token");
            let live = given.is_some_and(|r| state.refresh.contains(r));
            let same_key = match given.and_then(|r| state.bound.get(r)) {
                Some(bound) => jkt.as_ref() == Some(bound),
                None => true,
            };
            let granted = given.is_some_and(|r| state.agents.live(r));
            !state.refuse_refresh && live && same_key && granted
        }
        _ => false,
    };
    if !ok {
        return Response::json(400, json!({"error": "invalid_grant"}));
    }
    let binding = match grant {
        Some("refresh_token") => form
            .get("refresh_token")
            .and_then(|r| state.bound.get(r).cloned()),
        Some("urn:ietf:params:oauth:grant-type:device_code") => jkt,
        _ => None,
    };
    state.next += 1;
    let (access, refresh) = (
        format!("access{}", state.next),
        format!("refresh{}", state.next),
    );
    state.access.insert(access.clone());
    state.refresh.insert(refresh.clone());
    let parent = match grant {
        Some("refresh_token") => {
            agents::Parent::Refresh(form.get("refresh_token").map_or("", String::as_str))
        }
        Some("urn:ietf:params:oauth:grant-type:device_code") => {
            agents::Parent::DeviceCode(form.get("device_code").map_or("", String::as_str))
        }
        _ => agents::Parent::Other,
    };
    state.agents.issued(parent, &access, &refresh);
    if let Some(jkt) = binding {
        state.bound.insert(refresh.clone(), jkt);
    }
    Response::json(
        200,
        json!({"access_token": access, "refresh_token": refresh, "id_token": id_token(EMAIL), "token_type": "Bearer", "expires_in": 300}),
    )
}

/// The email the broker's ID tokens name the person by.
pub const EMAIL: &str = "person@example.com";

/// An ID token that names the person by `email`, unsigned: `nxs` only shows the name.
fn id_token(email: &str) -> String {
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let header = b64.encode(br#"{"alg":"none"}"#);
    let claims = b64.encode(json!({ "email": email }).to_string());
    format!("{header}.{claims}.")
}

/// A device authorization request (RFC 8628, 3.1): a new device code and its user code.
fn device(form: &BTreeMap<String, String>, state: &Mutex<State>, base: &str) -> Response {
    let mut state = state.held();
    state.device_requests.push(form.clone());
    if form.get("client_id").map(String::as_str) != Some("nexus-flow-agent") {
        return Response::json(400, json!({"error": "invalid_client"}));
    }
    state.next += 1;
    let code = format!("device{}", state.next);
    state.device_codes.insert(code.clone());
    let user_code = format!("ABCD-EFG{}", state.next % 10);
    if let Some(refused) = agents::bind(form, &code, &user_code, &mut state) {
        state.device_codes.remove(&code);
        return refused;
    }
    Response::json(
        200,
        json!({
            "device_code": code,
            "user_code": user_code,
            "verification_uri": format!("{base}/oidc/device"),
            "verification_uri_complete": format!("{base}/oidc/device?user_code={user_code}"),
            "expires_in": state.device_expires_in,
            "interval": 5,
        }),
    )
}

fn backend(
    request: &Request,
    state: &Mutex<State>,
    relay: Option<&(Arc<Gate>, Arc<Relay>)>,
) -> Response {
    let call: Value = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
    let id = call["id"].clone();
    let method = call["method"].as_str().unwrap_or_default().to_owned();
    let bearer = request.bearer.clone().unwrap_or_default();
    if method == "sessionAccountApi.take" {
        hold_take(state, &input(&call)["id"]);
    }
    let mut state = state.held();
    state.calls.push((method.clone(), bearer.clone()));
    state.requests.push(call.clone());
    let error = |status: u16, name: &str| {
        Response::json(
            status,
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": status, "message": name}}),
        )
    };
    if !state.access.contains(&bearer) {
        return error(401, "Unauthorized");
    }
    let result = match method.as_str() {
        "relayApi.accountIdentity" => match &state.known {
            Known::Unknown => json!({"known": false}),
            Known::Identity(identity) => json!({"known": true, "identity": identity}),
            Known::Broken => return error(500, "InternalError"),
        },
        "relayApi.token" => {
            if let Some(status) = state.token_status {
                return error(status, "RelayTokenRefused");
            }
            state.next += 1;
            let token = format!("relay{}", state.next);
            if let Some((gate, _)) = relay {
                gate.accept(&token);
            }
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64;
            json!({"accessToken": token, "expiresAt": now + state.token_lifetime_ms})
        }
        "relayApi.admission" if !is_identity(&input(&call)["identity"]) => {
            return error(400, "InvalidRelayAdmissionInput");
        }
        "relayApi.admission" if state.admission_error.is_some() => {
            let (status, name) = state.admission_error.unwrap();
            return error(status, name);
        }
        "relayApi.admission" if state.admission_text.is_some() => {
            json!({"admission": state.admission_text.unwrap()})
        }
        "relayApi.admission" => {
            let input = input(&call);
            let identity = input["identity"].as_str().unwrap_or_default();
            match relay.map(|(_, relay)| relay.admission(identity)) {
                Some(Ok(admission)) => json!({"admission": admission}),
                _ => return error(409, "RelayAdmissionOtherIdentity"),
            }
        }
        "sessionAccountApi.take" => {
            let id = input(&call)["id"].as_str().unwrap_or_default().to_owned();
            match state.session_accounts.get(&id) {
                Some(answer) => answer.clone(),
                None => return error(404, "SessionAccountNotFound"),
            }
        }
        _ => return error(404, "MethodNotFound"),
    };
    Response::json(200, json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

/// Waits, while the fake holds `sessionAccountApi.take`, until the test stored an answer for `id`,
/// at most 30 seconds.
fn hold_take(state: &Mutex<State>, id: &Value) {
    let id = id.as_str().unwrap_or_default();
    let until = Instant::now() + Duration::from_secs(30);
    while Instant::now() < until {
        {
            let state = state.held();
            if !state.hold_take || state.session_accounts.contains_key(id) {
                return;
            }
        }
        thread::sleep(Duration::from_millis(20));
    }
}

/// The first argument of a call, read the way manufakt.io's backend (an @aws-blocks
/// ApiNamespace) reads `params`: as the positional argument list, `args = Array.isArray(params) ?
/// params : Object.values(params)`, so an object's values are the arguments.
fn input(call: &Value) -> Value {
    match &call["params"] {
        Value::Array(args) => args.first().cloned().unwrap_or(Value::Null),
        Value::Object(fields) => fields.values().next().cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

/// Whether `identity` is an account's identity: 64 lowercase hex digits.
fn is_identity(identity: &Value) -> bool {
    identity.as_str().is_some_and(|i| {
        i.len() == 64
            && i.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

fn read(stream: &mut TcpStream) -> io::Result<Request> {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte)? == 0 {
            break;
        }
        head.push(byte[0]);
    }
    let text = String::from_utf8_lossy(&head).into_owned();
    let mut lines = text.lines();
    let mut first = lines.next().unwrap_or_default().split(' ');
    let method = first.next().unwrap_or_default().to_owned();
    let target = first.next().unwrap_or_default().to_owned();
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let mut length = 0;
    let mut bearer = None;
    let mut dpop = None;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        match name.trim().to_ascii_lowercase().as_str() {
            "content-length" => length = value.trim().parse().unwrap_or(0),
            "authorization" => {
                bearer = value.trim().strip_prefix("Bearer ").map(str::to_owned);
            }
            "dpop" => dpop = Some(value.trim().to_owned()),
            _ => {}
        }
    }
    let mut body = vec![0u8; length];
    stream.read_exact(&mut body)?;
    Ok(Request {
        method,
        path: path.to_owned(),
        query: form(query.as_bytes()),
        bearer,
        dpop,
        body,
    })
}

fn form(body: &[u8]) -> BTreeMap<String, String> {
    url::form_urlencoded::parse(body).into_owned().collect()
}

/// A DPoP proof the fake took: its header, its claims and its key's RFC 7638 thumbprint.
#[derive(Debug, Clone)]
pub struct Proof {
    pub header: Value,
    pub claims: Value,
    pub jkt: String,
}

/// Checks `proof` as the broker does (RFC 9449, 4.3): a JWT of three parts whose header is
/// `typ: dpop+jwt`, `alg: ES256` and a public P-256 `jwk`, whose claims are `htm: POST`, `htu`
/// and a `jti` and an `iat`, and whose signature the header's key verifies.
pub fn check_proof(proof: &str, htu: &str) -> Result<Proof, String> {
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let parts: Vec<&str> = proof.split('.').collect();
    let [head, body, signature] = parts[..] else {
        return Err("not a JWT".to_owned());
    };
    let decode = |part: &str| -> Result<Value, String> {
        let bytes = b64.decode(part).map_err(|e| e.to_string())?;
        serde_json::from_slice(&bytes).map_err(|e| e.to_string())
    };
    let (header, claims) = (decode(head)?, decode(body)?);
    if header["typ"] != "dpop+jwt" || header["alg"] != "ES256" {
        return Err(format!("header {header}"));
    }
    let jwk = &header["jwk"];
    if jwk["kty"] != "EC" || jwk["crv"] != "P-256" || jwk.get("d").is_some() {
        return Err(format!("jwk {jwk}"));
    }
    if claims["htm"] != "POST" || claims["htu"] != htu {
        return Err(format!("claims {claims}"));
    }
    if !claims["jti"].as_str().is_some_and(|j| j.len() >= 16) || !claims["iat"].is_u64() {
        return Err(format!("claims {claims}"));
    }
    let coordinate = |name: &str| b64.decode(jwk[name].as_str().unwrap_or_default());
    let (x, y) = (
        coordinate("x").map_err(|e| e.to_string())?,
        coordinate("y").map_err(|e| e.to_string())?,
    );
    let point = [&[4u8][..], &x, &y].concat();
    let signature = b64.decode(signature).map_err(|e| e.to_string())?;
    ring::signature::UnparsedPublicKey::new(&ring::signature::ECDSA_P256_SHA256_FIXED, point)
        .verify(format!("{head}.{body}").as_bytes(), &signature)
        .map_err(|_| "the signature does not verify".to_owned())?;
    let canonical = format!(
        r#"{{"crv":"P-256","kty":"EC","x":"{}","y":"{}"}}"#,
        jwk["x"].as_str().unwrap_or_default(),
        jwk["y"].as_str().unwrap_or_default()
    );
    let jkt = b64.encode(Sha256::digest(canonical.as_bytes()));
    Ok(Proof {
        header,
        claims,
        jkt,
    })
}
