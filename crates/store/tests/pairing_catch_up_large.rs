//! A device that pushed changes too large to come inline catches up on them in time to pair
//! (NXS-636). The relay hands such a change back as a download link, and the SDK pulls it only in
//! its next round, which an idle connection starts only after minutes: the factory space's
//! defaults, written at `nxs init` and pushed by the sync of the setup that then pairs the
//! browser, stayed behind on that connection, and the pairing was refused.

mod common;

use std::time::Duration;

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::factory::install;
use nexus_flow_store::model;
use nexus_flow_store::opened;
use nexus_flow_store::pairing_catch_up;
use nexus_flow_store::space::init;
use nexus_flow_store::sync;
use nocentraldb::{Db, OpenOptions};

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

/// Well within [`pairing_catch_up::CATCH_UP`], far shorter than the SDK's idle round.
const CAUGHT_UP: Duration = Duration::from_secs(15);

/// The SDK's waits read Tokio's timers, so they run on a runtime of their own.
fn on_runtime<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

fn identity(data: &DataDir) -> String {
    let options = OpenOptions::new(model::LOCK)
        .path(data.device())
        .key_file(data.root().join("device.keys"));
    let db = block_on(Db::open(options)).unwrap();
    db.account().identity().expect("the device has an account")
}

#[test]
fn a_device_that_pushed_large_texts_catches_up_on_them_in_time_to_pair() {
    let base = scratch("pairing-catch-up-large");
    let repo = base.join("repo");
    let data = data_dir(&base.join("data"));
    block_on(init(&repo, &data, keys(&data))).unwrap();
    {
        let opened = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
        for (part, text) in [
            (
                "factory",
                include_str!("../../../templates/factory/FACTORY.md"),
            ),
            (
                "role:pm",
                include_str!("../../../templates/factory/roles/pm.md"),
            ),
            (
                "role:coder",
                include_str!("../../../templates/factory/roles/coder.md"),
            ),
        ] {
            block_on(install::write_default(
                &opened,
                part,
                text,
                "The shipped default.",
            ))
            .unwrap();
        }
    }
    let relay = TestRelay::start(Options::new().allow_identity(&identity(&data))).unwrap();
    sync::set_relay(&data, &relay.url().parse().unwrap()).unwrap();
    let mut opened = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
    on_runtime(sync::wait(&mut opened, WAIT)).expect("the device synced");

    let caught_up = on_runtime(pairing_catch_up::caught_up(&opened, CAUGHT_UP));

    assert!(caught_up.is_ok(), "{caught_up:?}");
    drop(opened);
    let _ = std::fs::remove_dir_all(&base);
}
