//! NXS-636: an edit inside a table (a cell of CONFIG's) is written whole: the text's object is
//! deleted and created anew in the transaction of its change. Two devices that change it
//! concurrently both do so; after both sync, they read the same text, one device's whole, the part
//! resolves to one object, and the change that lost shows in the history (a `gap`, or a text no
//! newest change records), never silently. An edit elsewhere in a text that holds a table stays
//! an anchored edit, so an edit another device makes at the same time in another paragraph
//! survives.

mod common;

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::device_join;
use nexus_flow_store::factory::change::{self, Edit};
use nexus_flow_store::factory::{read, record};
use nexus_flow_store::model;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::init;
use nexus_flow_store::sync;
use nexus_flow_store::testing::factory::write_text;
use nocentraldb::{Db, OpenOptions};

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

const TABLE: &str =
    "# Config\n\nThe values.\n\n| Setting | Value |\n| --- | --- |\n| Lanes | 2 |\n";

fn identity(data: &DataDir) -> String {
    let options = OpenOptions::new(model::LOCK)
        .path(data.device())
        .key_file(data.root().join("device.keys"));
    let db = block_on(Db::open(options)).unwrap();
    db.account().identity().expect("the device has an account")
}

/// Two devices of one developer on one repository, syncing through one relay.
struct TwoDevices {
    base: PathBuf,
    repo: PathBuf,
    first: DataDir,
    second: DataDir,
    _relay: TestRelay,
}

impl TwoDevices {
    fn new(test: &str) -> TwoDevices {
        let base = scratch(test);
        let repo = base.join("repo");
        let first = data_dir(&base.join("first"));
        let second = data_dir(&base.join("second"));
        block_on(init(&repo, &first, keys(&first))).unwrap();
        let requested = block_on(device_join::request(&repo, &second, keys(&second))).unwrap();
        let opened = block_on(opened::repository(&repo, &first, keys(&first))).unwrap();
        let paired = block_on(device_join::pair(&opened, &requested.invitation)).unwrap();
        drop(opened);
        block_on(device_join::complete(
            &repo,
            &second,
            keys(&second),
            &paired.answer,
        ))
        .unwrap();
        let relay = TestRelay::start(Options::new().allow_identity(&identity(&first))).unwrap();
        for data in [&first, &second] {
            sync::set_relay(data, &relay.url().parse().unwrap()).unwrap();
        }
        TwoDevices {
            base,
            repo,
            first,
            second,
            _relay: relay,
        }
    }

    fn sync(&self, data: &DataDir) {
        block_on(sync::sync(&self.repo, data, keys(data), WAIT))
            .unwrap_or_else(|e| panic!("sync failed: {e}"));
    }

    /// The factory space of the repository, opened on `data`'s device.
    fn factory(&self, data: &DataDir) -> (Opened, nexus_flow_store::id::SpaceId) {
        let opened = block_on(opened::repository(&self.repo, data, keys(data))).unwrap();
        let space = block_on(record::read(&opened)).unwrap().unwrap();
        drop(opened);
        let factory = block_on(opened::space(space, None, data, keys(data))).unwrap();
        (factory, space)
    }

    /// Edits CONFIG to `markdown` on `data`'s device, through the repository as `nxs factory
    /// edit` does.
    fn edit(&self, data: &DataDir, markdown: &str) {
        self.edit_against(data, markdown, None);
    }

    /// [`TwoDevices::edit`] against the version `base`, as `nxs factory edit --base` does.
    fn edit_against(&self, data: &DataDir, markdown: &str, base: Option<&str>) {
        let opened = block_on(opened::repository(&self.repo, data, keys(data))).unwrap();
        block_on(change::edit(
            &opened,
            Edit {
                target: "config".to_owned(),
                markdown: markdown.to_owned(),
                why: "Our lanes.".to_owned(),
                ticket: None,
                base_version: base.map(str::to_owned),
            },
        ))
        .unwrap();
    }

    fn history(&self, data: &DataDir) -> read::History {
        let opened = block_on(opened::repository(&self.repo, data, keys(data))).unwrap();
        block_on(read::history(&opened, "config")).unwrap()
    }

    fn text(&self, data: &DataDir) -> String {
        let opened = block_on(opened::repository(&self.repo, data, keys(data))).unwrap();
        block_on(read::part(&opened, "config", None))
            .unwrap()
            .markdown
    }
}

impl Drop for TwoDevices {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn two_devices_that_change_a_table_text_at_once_converge_and_the_loser_shows_in_history() {
    let devices = TwoDevices::new("factory-concurrent-table");
    {
        let (factory, space) = devices.factory(&devices.first);
        block_on(write_text(
            &factory,
            &space,
            "config",
            TABLE,
            "2026-12-28T10:00:00Z",
        ));
    }
    for data in [&devices.first, &devices.second, &devices.first] {
        devices.sync(data);
    }
    assert_eq!(devices.text(&devices.second), TABLE, "both start from it");

    let three = TABLE.replace("| Lanes | 2 |", "| Lanes | 3 |");
    let four = TABLE.replace("| Lanes | 2 |", "| Lanes | 4 |");
    devices.edit(&devices.first, &three);
    devices.edit(&devices.second, &four);
    for data in [&devices.first, &devices.second, &devices.first] {
        devices.sync(data);
    }

    let first = devices.text(&devices.first);
    let second = devices.text(&devices.second);
    assert_eq!(first, second, "both devices read the same text");
    assert!(first == three || first == four, "{first}");
    let history = devices.history(&devices.first);
    assert_eq!(history.changes.len(), 3, "{history:?}");
    let shown = history.unrecorded || history.changes.iter().any(|c| c.gap);
    assert!(shown, "the change that lost shows: {history:?}");
    assert_eq!(history, devices.history(&devices.second));
}

const PROSE: &str = "# Config\n\nThe values.\n\n| Setting | Value |\n| --- | --- |\n| Lanes | 2 |\n\nAsk pm first.\n";

/// Two devices that both start from CONFIG as `markdown`.
fn starting_from(test: &str, markdown: &str) -> TwoDevices {
    let devices = TwoDevices::new(test);
    {
        let (factory, space) = devices.factory(&devices.first);
        block_on(write_text(
            &factory,
            &space,
            "config",
            markdown,
            "2026-12-28T10:00:00Z",
        ));
    }
    for data in [&devices.first, &devices.second, &devices.first] {
        devices.sync(data);
    }
    assert_eq!(
        devices.text(&devices.second),
        markdown,
        "both start from it"
    );
    devices
}

#[test]
fn two_devices_that_write_a_table_text_whole_at_once_leave_one_of_the_two_texts() {
    let devices = starting_from("factory-concurrent-table-whole", TABLE);
    let row = TABLE.replace("| Lanes | 2 |\n", "| Lanes | 2 |\n| Owners | 1 |\n");
    let four = TABLE.replace("| Lanes | 2 |", "| Lanes | 4 |");
    devices.edit(&devices.first, &row);
    devices.edit(&devices.second, &four);
    for data in [&devices.first, &devices.second, &devices.first] {
        devices.sync(data);
    }

    let first = devices.text(&devices.first);
    assert_eq!(
        first,
        devices.text(&devices.second),
        "both devices read the same text"
    );
    assert!(
        first == row || first == four,
        "one device's whole text, not both: {first}"
    );
    assert_eq!(
        first.matches("| Setting | Value |").count(),
        1,
        "one table: {first}"
    );
    assert_eq!(first.matches("# Config").count(), 1, "one text: {first}");
    let history = devices.history(&devices.first);
    let shown = history.unrecorded || history.changes.iter().any(|c| c.gap);
    assert!(shown, "the change that lost shows: {history:?}");
    assert_eq!(history, devices.history(&devices.second));
}

#[test]
fn an_edit_outside_the_table_stays_anchored_so_another_paragraphs_edit_survives() {
    let devices = starting_from("factory-concurrent-table-prose", PROSE);
    let opening = PROSE.replace("The values.", "The values we run with.");
    let closing = PROSE.replace("Ask pm first.", "Ask pm first, in the coordination space.");
    devices.edit(&devices.first, &opening);
    devices.edit(&devices.second, &closing);
    for data in [&devices.first, &devices.second, &devices.first] {
        devices.sync(data);
    }

    let both = PROSE
        .replace("The values.", "The values we run with.")
        .replace("Ask pm first.", "Ask pm first, in the coordination space.");
    assert_eq!(devices.text(&devices.first), both, "both edits survive");
    assert_eq!(devices.text(&devices.second), both);
}

/// NXS-693: an edit against a base version checks what its own device holds. Another device's
/// edit that has not arrived yet, as one the sync folds in between the check and the write, is
/// not seen: both edits are written, and the one that lost still shows in the history, as two
/// edits without a base version do, whether the text is written whole or anchored.
#[test]
fn two_edits_against_one_base_that_neither_device_saw_both_show_in_the_history() {
    for (test, markdown, first, second) in [
        (
            "factory-concurrent-base-table",
            TABLE,
            ("| Lanes | 2 |", "| Lanes | 3 |"),
            ("| Lanes | 2 |", "| Lanes | 4 |"),
        ),
        (
            "factory-concurrent-base-prose",
            PROSE,
            ("The values.", "The values we run with."),
            ("Ask pm first.", "Ask pm first, in the coordination space."),
        ),
    ] {
        let devices = starting_from(test, markdown);
        let base = devices.history(&devices.first).version;
        devices.edit_against(
            &devices.first,
            &markdown.replace(first.0, first.1),
            Some(&base),
        );
        devices.edit_against(
            &devices.second,
            &markdown.replace(second.0, second.1),
            Some(&base),
        );
        for data in [&devices.first, &devices.second, &devices.first] {
            devices.sync(data);
        }

        let history = devices.history(&devices.first);
        assert_eq!(history.changes.len(), 3, "{test}: {history:?}");
        // Both changes name the base as their previous, so the newer one has a gap: a page sees
        // it in `factoryHistory`, which has no `unrecorded`.
        assert!(
            history.changes.iter().any(|c| c.gap),
            "{test}: the edit that lost shows as a gap: {history:?}"
        );
        assert_eq!(history, devices.history(&devices.second), "{test}");
    }
}
