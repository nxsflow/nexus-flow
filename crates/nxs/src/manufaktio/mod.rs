//! `nxs` on manufakt.io (RFC 0001, "Sync"; NXS-403): signing in through the system browser with
//! PKCE ([`broker`]), the backend's three calls ([`backend`]), the tokens of a signed-in device
//! ([`tokens`]), a session's sign-in with a device code ([`session`], [`session_tokens`]) bound to
//! a key of the session ([`dpop`]), and the relay function `nxs` passes to `Engine::with_relay`
//! ([`relay`]).
//!
//! What touches the machine, the stages' values, the system browser and the platform's key
//! store, sits behind [`Host`], so a test runs `nxs` against a fake broker and backend with
//! [`crate::run_hosted`]; `main.rs` runs it with [`SystemHost`].

use std::fmt;
use std::io;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use nexus_flow_facade::KEYCHAIN_ADVICE;

pub mod agents;
pub mod backend;
pub mod broker;
pub mod connect;
pub mod device_code;
pub mod dpop;
mod keystore;
pub(crate) mod pkce;
pub mod relay;
pub mod ring;
pub mod role_sessions;
pub mod session;
pub mod session_tokens;
mod sign_in_item;
pub mod tokens;

pub use sign_in_item::{SignInItem, KEY_STORE_SERVICE};

/// The values of one manufakt.io stage (RFC 0001, "Sync", the table of stages).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stage {
    /// `prod` or `staging`.
    pub name: String,
    /// central-infra's broker, the issuer whose discovery document names its endpoints.
    pub issuer: String,
    /// The public client `nxs` signs in as; it has no secret.
    pub client_id: String,
    /// The backend's API, sent as `resource` to the authorization and the token endpoint.
    pub resource: String,
    /// The backend's JSON-RPC endpoint.
    pub backend: String,
    /// manufakt.io's connect page, which signs the person in for `nxs` and pairs the browser
    /// (RFC 0012, "The connect URL").
    pub connect: String,
    /// The relay, without a path; the relay function adds `?access_token=` to it.
    pub relay: String,
}

impl Stage {
    /// The stage `name` as RFC 0001 gives it; `None` for a stage nxs does not know.
    pub fn named(name: &str) -> Option<Stage> {
        let (issuer, app, relay) = match name {
            "prod" => ("id.nxsflow.com", "app.manufakt.io", "sync.manufakt.io"),
            "staging" => (
                "id.staging.nxsflow.com",
                "app.staging.manufakt.io",
                "sync.staging.manufakt.io",
            ),
            _ => return None,
        };
        Some(Stage {
            name: name.to_owned(),
            issuer: format!("https://{issuer}"),
            client_id: "manufaktio-desktop".to_owned(),
            resource: format!("https://{app}/api"),
            backend: format!("https://{app}/aws-blocks/api"),
            connect: format!("https://{app}/connect"),
            relay: format!("wss://{relay}/"),
        })
    }
}

/// Why the platform's key store did not give, keep or remove the sign-in's refresh token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyStoreError {
    /// The key store could not be reached, for this reason: `no_key_store`.
    Unreachable(String),
    /// The key store holds the refresh token of a sign-in but refuses it to this build, as a
    /// macOS keychain refuses an item a build with another signature stored:
    /// `key_store_access_denied` (NXS-576).
    Refused {
        /// The account of the item the key store refused (NXS-583).
        account: String,
    },
}

impl fmt::Display for KeyStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KeyStoreError::Unreachable(reason) => write!(
                f,
                "the platform's key store, where nxs keeps the sign-in's refresh token, cannot be reached: {reason}"
            ),
            KeyStoreError::Refused { account } => write!(
                f,
                "the platform's key store holds the sign-in's refresh token but refuses it to this build: \
                 the item with service {KEY_STORE_SERVICE} and account {account}. Hint: {KEYCHAIN_ADVICE}"
            ),
        }
    }
}

impl std::error::Error for KeyStoreError {}

/// What `nxs` needs of the machine to sign in to manufakt.io and renew its relay token.
pub trait Host: Send + Sync {
    /// The stage `name`; `None` for a stage nxs does not know.
    fn stage(&self, name: &str) -> Option<Stage>;
    /// Opens `url` in the system browser.
    fn open_browser(&self, url: &str) -> io::Result<()>;
    /// The refresh token in the key store item `item`; `None` when there is none.
    fn refresh_token(&self, item: &SignInItem) -> Result<Option<String>, KeyStoreError>;
    /// Keeps `token` as the refresh token in the key store item `item`.
    fn keep_refresh_token(&self, item: &SignInItem, token: &str) -> Result<(), KeyStoreError>;
    /// Removes the key store item `item` and the refresh token it holds.
    fn forget_refresh_token(&self, item: &SignInItem) -> Result<(), KeyStoreError>;
    /// Where the lines a person reads go when stdout is no terminal: the process's stderr (RFC
    /// 0012, "The output").
    fn stderr(&self) -> Box<dyn io::Write + Send> {
        Box::new(io::stderr())
    }
    /// The stages this build offers, in the menu's order, as its release ring has them (RFC 0012,
    /// "Which endpoints a build offers").
    fn offered(&self) -> Vec<String> {
        ring::of_build().into_iter().map(str::to_owned).collect()
    }
    /// The time now, by the machine's clock.
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
    /// Waits `duration`, as a session waits between two polls of the broker.
    fn sleep(&self, duration: Duration) {
        std::thread::sleep(duration)
    }
    /// How long the setup waits, once it moved a space into the account, for the account's other
    /// devices to be in that space before it writes their records (NXS-672).
    fn account_devices_wait(&self) -> Duration {
        Duration::from_secs(30)
    }
    /// How long the setup waits for the space `nexus-flow.toml` names to reach a device that
    /// just joined an account, before it gives up on it (NXS-701): `projects` when the file's
    /// `[sync] account` names the account the device joined, which then holds the space, and the
    /// setup waits as long as it waits for the browser; otherwise half a minute, after which the
    /// account is taken as one without the space (NXS-670).
    fn named_space_wait(&self, projects: bool) -> Duration {
        match projects {
            true => connect::WAIT,
            false => Duration::from_secs(30),
        }
    }
    /// The machine's host name, which a session's name on the broker's confirm page shows.
    fn host_name(&self) -> String {
        system_host_name()
    }
}

/// The host name from the environment or the kernel; `unknown` when neither says.
fn system_host_name() -> String {
    let from_env = std::env::var("HOSTNAME").ok();
    let from_file = || {
        ["/proc/sys/kernel/hostname", "/etc/hostname"]
            .iter()
            .find_map(|file| std::fs::read_to_string(file).ok())
    };
    let from_command = || {
        std::process::Command::new("hostname")
            .output()
            .ok()
            .and_then(|out| String::from_utf8(out.stdout).ok())
    };
    from_env
        .or_else(from_file)
        .or_else(from_command)
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "unknown".to_owned())
}

/// The machine `nxs` runs on: RFC 0001's stages, the system browser, and the platform's key store
/// (service `nexus-flow`, an account per stage and data directory: [`SignInItem`]).
pub struct SystemHost;

impl SystemHost {
    /// The system host, shared.
    pub fn shared() -> Arc<dyn Host> {
        Arc::new(SystemHost)
    }
}

impl Host for SystemHost {
    fn stage(&self, name: &str) -> Option<Stage> {
        Stage::named(name)
    }

    fn open_browser(&self, url: &str) -> io::Result<()> {
        let mut command = if cfg!(target_os = "macos") {
            std::process::Command::new("open")
        } else if cfg!(windows) {
            let mut c = std::process::Command::new("rundll32");
            c.arg("url.dll,FileProtocolHandler");
            c
        } else {
            std::process::Command::new("xdg-open")
        };
        command
            .arg(url)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(|_| ())
    }

    fn refresh_token(&self, item: &SignInItem) -> Result<Option<String>, KeyStoreError> {
        keystore::get(item.account())
    }

    fn keep_refresh_token(&self, item: &SignInItem, token: &str) -> Result<(), KeyStoreError> {
        keystore::set(item.account(), token)
    }

    fn forget_refresh_token(&self, item: &SignInItem) -> Result<(), KeyStoreError> {
        keystore::delete(item.account())
    }
}

/// The body of `response` as JSON of type `T`, or why it is not.
fn json<T: serde::de::DeserializeOwned>(response: ureq::Response) -> Result<T, String> {
    let text = response.into_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}
