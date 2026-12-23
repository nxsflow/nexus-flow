//! A relay for the tests above the store (NXS-228): NoCentralDB's in-process test relay
//! (`ncdb_relay_server::local::TestRelay`), on SQLite in memory and a free loopback port, on a
//! runtime of its own. It stops when dropped. A crate above the store may not name NoCentralDB
//! (NEX-89), so it reaches the relay through this wrapper.

use ncdb_relay_server::local::{Options, TestRelay};

use crate::data_dir::DataDir;
use crate::open::{open_db, DeviceKeys};

/// A running test relay.
pub struct Relay {
    relay: TestRelay,
}

impl Relay {
    /// A relay that allows no account to create a space: it refuses every new space's genesis
    /// with `not_allowed`, as a relay does whose allowlist does not name the creator.
    pub fn refusing() -> Relay {
        Relay::start(Options::new())
    }

    /// A relay that allows the account of the device whose database is in `data` to create
    /// spaces.
    pub async fn allowing(data: &DataDir, keys: DeviceKeys) -> Relay {
        let device = open_db(data, keys, None)
            .await
            .expect("the device's database");
        let identity = device
            .account()
            .identity()
            .expect("the device belongs to an account");
        Relay::allowing_identity(&identity)
    }

    /// A relay whose allowlist names only the account `identity`, 64 lowercase hex digits, as an
    /// operator writes it into `RELAY_ALLOWED_ACCOUNTS` (NXS-294).
    pub fn allowing_identity(identity: &str) -> Relay {
        Relay::start(Options::new().allow_identity(identity))
    }

    /// A relay whose allowlist names the accounts `identities`, as [`Relay::allowing_identity`]
    /// names one.
    pub fn allowing_identities(identities: &[&str]) -> Relay {
        let options = identities
            .iter()
            .fold(Options::new(), |options, identity| {
                options.allow_identity(identity)
            });
        Relay::start(options)
    }

    /// A relay that creates a space only for an account that presents an admission it signed, as
    /// manufakt.io's relay does with the admissions its backend signs (RFC 0001, "Sync").
    pub fn admitting() -> Relay {
        Relay::start(Options::new().admit_any())
    }

    /// An admission for the account `identity`, which [`Relay::admitting`] takes: what a fake
    /// backend's `relayApi.admission` answers.
    pub fn admission(&self, identity: &str) -> Result<String, String> {
        let fetch = self.relay.admissions();
        let ready = fetch(identity.to_owned());
        ready.into_inner().map_err(|e| e.to_string())
    }

    fn start(options: Options) -> Relay {
        Relay {
            relay: TestRelay::start(options).expect("the test relay starts"),
        }
    }

    /// The `ws://` URL members connect to.
    pub fn url(&self) -> String {
        self.relay.url()
    }
}
