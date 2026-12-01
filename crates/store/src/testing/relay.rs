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
