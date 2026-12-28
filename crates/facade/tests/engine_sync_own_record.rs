//! A device that a browser of the account paired (RFC 0012, "Leg 2: the pairing", `join=nxs`)
//! writes its own `spaceMember` record, with the role another device of its account holds and a
//! free tag (decided by the owner, NXS-451). The browser writes no record for it; the setup of
//! `nxs sync` writes it once the first sync brought the spaces in. When that step never ran, such
//! as a setup that stopped after the pairing, or a space that reached the device after it, the
//! device held no role and no tag in the space, and `nxs ticket create` failed with `no_tag`
//! (NXS-647): every later `Engine::sync` of a device writes the records it lacks.

mod common;

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use common::{block_on, options, scratch};
use nexus_flow_facade::{init_with, set_relay, Engine, Member, Options};
use nexus_flow_store::testing::pairing::{AccountDevice, Waiting};
use nexus_flow_store::testing::records_per_member;
use nexus_flow_store::testing::relay::Relay;

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

/// The account's first device with the space of the checkout `repo`, and a browser it paired, all
/// syncing through a local relay; the second device's data directory beside them, not yet paired.
struct Account {
    base: PathBuf,
    repo: PathBuf,
    first: Options,
    second: Options,
    browser: PathBuf,
    relay: Relay,
}

impl Account {
    fn new(test: &str) -> Account {
        let base = scratch(test);
        let repo = base.join("repo");
        let first = options(&base.join("first-data"));
        let second = options(&base.join("second-data"));
        block_on(init_with(&repo, first.clone())).unwrap();
        let relay = block_on(Relay::allowing(&first.data, first.keys.clone()));
        for setup in [&first, &second] {
            set_relay(setup, &relay.url().parse().unwrap()).unwrap();
        }
        let browser = base.join("browser");
        let account = Account {
            base,
            repo,
            first,
            second,
            browser,
            relay,
        };
        account.pair_browser();
        account
    }

    fn first_engine(&self) -> Engine {
        block_on(Engine::open_with(&self.repo, self.first.clone())).unwrap()
    }

    /// The first device pairs the browser through the relay, as `nxs sync` does with
    /// `join=browser`, and writes its record.
    fn pair_browser(&self) {
        let mut first = self.first_engine();
        block_on(first.sync(WAIT)).unwrap();
        let identity = first.account_identity().unwrap();
        drop(block_on(first.pairing_requests(WAIT)).unwrap());
        let waiting = block_on(Waiting::device(&self.browser, &self.relay.url(), &identity));
        block_on(first.device_pair_through_relay(waiting.invitation())).unwrap();
        waiting.outcome().unwrap();
        block_on(first.sync(WAIT)).unwrap();
    }

    /// The browser pairs the second device on a clone of `repo`, as the connect page does with
    /// `join=nxs`, and writes no record for it; nothing on the second device writes one either,
    /// as when its setup stopped after the pairing. Gives the second device's member id.
    fn browser_pairs_second(&self) -> String {
        let requested = block_on(Engine::device_join_request_with(
            &self.repo,
            self.second.clone(),
        ))
        .unwrap();
        let identity = self.first_engine().account_identity().unwrap();
        let waiting = block_on(Engine::open_with(&self.repo, self.second.clone())).unwrap();
        let wait = block_on(waiting.device_wait_for_pairing(&identity)).unwrap();
        let browser = block_on(AccountDevice::open(&self.browser, &self.relay.url()));
        browser.pair(&requested.invitation).unwrap();
        block_on(wait.completed()).unwrap();
        drop(waiting);
        requested.member_id
    }

    /// The second device's `nxs sync` on its clone of `repo`.
    fn second_syncs(&self) -> Engine {
        let mut engine = block_on(Engine::open_with(&self.repo, self.second.clone())).unwrap();
        block_on(engine.sync(WAIT)).unwrap();
        engine
    }
}

impl Drop for Account {
    fn drop(&mut self) {
        let _ = &self.relay;
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// The member `id` as `engine` lists the repository space's members.
fn member(engine: &Engine, id: &str) -> Member {
    block_on(engine.members())
        .unwrap()
        .into_iter()
        .find(|m| m.member == id)
        .unwrap_or_else(|| panic!("{id} is a member of the space"))
}

fn tags_of(engine: &Engine) -> Vec<String> {
    block_on(engine.members())
        .unwrap()
        .into_iter()
        .filter_map(|m| m.tag)
        .collect()
}

#[test]
fn a_device_the_browser_paired_without_a_record_gets_its_role_and_a_tag_on_its_next_sync() {
    let account = Account::new("engine-sync-own-record");
    let second = account.browser_pairs_second();

    let engine = account.second_syncs();

    let me = member(&engine, &second);
    assert_eq!(me.role.as_deref(), Some("owner"), "{me:?}");
    let tag = me.tag.clone().expect("the device holds a tag");
    assert_eq!(
        tags_of(&engine).iter().filter(|t| **t == tag).count(),
        1,
        "the tag is free: {:?}",
        tags_of(&engine)
    );
    drop(engine);
    let mut first = account.first_engine();
    block_on(first.sync(WAIT)).unwrap();
    let seen = member(&first, &second);
    assert_eq!(
        (seen.role.as_deref(), seen.tag.as_deref()),
        (Some("owner"), Some(tag.as_str())),
        "the record reached the relay"
    );
}

#[test]
fn a_device_retagged_without_a_role_gets_its_role_and_keeps_its_tag_on_its_next_sync() {
    let account = Account::new("engine-sync-own-record-retagged");
    let second = account.browser_pairs_second();
    {
        let mut first = account.first_engine();
        block_on(first.sync(WAIT)).unwrap();
        block_on(first.member_retag(&second, "zz")).unwrap();
        block_on(first.sync(WAIT)).unwrap();
    }

    let engine = account.second_syncs();

    let me = member(&engine, &second);
    assert_eq!(
        (me.role.as_deref(), me.tag.as_deref()),
        (Some("owner"), Some("zz")),
        "{me:?}"
    );
}

#[test]
fn a_device_that_holds_its_record_writes_nothing_more() {
    let account = Account::new("engine-sync-own-record-once");
    let second = account.browser_pairs_second();
    drop(account.second_syncs());

    let engine = account.second_syncs();

    assert_eq!(member(&engine, &second).role.as_deref(), Some("owner"));
    drop(engine);
    let records = block_on(records_per_member(
        &account.repo,
        &account.second.data,
        account.second.keys.clone(),
    ));
    assert!(records.iter().all(|n| *n == 1), "{records:?}");
}
