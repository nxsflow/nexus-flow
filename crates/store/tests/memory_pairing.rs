//! The browser's pairing (NXS-535; RFC 0012, "What the browser package builds"): a database
//! opened for pairing holds no account until a device of the person's account pairs it through
//! the relay; its wait for that answer completes once the device paired it, and then it is a
//! device of that account. A wait can be withdrawn, after which a new one works at once; a second
//! wait while one is open is refused. Without a scan, a request is challenged by a device of the
//! account, which draws two positions, and answered with the two words the browser shows there
//! (NoCentralDB 0.7, NXS-578). An agent's request is accepted into spaces the device administers,
//! each with its role, on the same accept, and a device's request that names spaces is refused
//! and stays open (NoCentralDB NOC-1004). A pm session's ad-hoc space that a request left empty,
//! once declined, is taken by the next session's accept instead of another. Natively, in memory, against NoCentralDB's in-process test
//! relay; the browser opens the same database on OPFS.

mod common;

use std::fs;
use std::time::Duration;

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::challenge::MemberRole;
use nexus_flow_store::config::Config;
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::factory::record;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::members::{self, MemberKind};
use nexus_flow_store::memory;
use nexus_flow_store::memory_pairing::{self, PairingError};
use nexus_flow_store::memory_spaces;
use nexus_flow_store::model;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::pairing_requests;
use nexus_flow_store::repo_root::RepoRoot;
use nexus_flow_store::space::init;
use nexus_flow_store::sync;
use nexus_flow_store::testing::pairing::Asking;
use nexus_flow_store::token_relay::{RelayError, TokenRelay};
use nocentraldb::{Db, OpenOptions};

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

fn identity(data: &DataDir) -> String {
    let options = OpenOptions::new(model::LOCK)
        .path(data.device())
        .key_file(data.root().join("device.keys"));
    let db = block_on(Db::open(options)).unwrap();
    db.account().identity().expect("the device has an account")
}

fn token_relay(url: String) -> TokenRelay {
    TokenRelay::new(
        move || {
            let url = url.clone();
            async move { Ok(url) }
        },
        |_identity| async { Err(RelayError::Unavailable) },
    )
}

/// The SDK's waits read Tokio's timers, so they run on a runtime of their own.
fn on_runtime<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

/// A device of the person's account in `base`, syncing through a relay that allows its account,
/// which publishes the account's pairing mailbox by following its requests once.
struct Device {
    repo: std::path::PathBuf,
    data: DataDir,
    relay: TestRelay,
    identity: String,
}

impl Device {
    fn new(base: &std::path::Path) -> Device {
        let repo = base.join("repo");
        let data = data_dir(&base.join("device"));
        block_on(init(&repo, &data, keys(&data))).unwrap();
        let identity = identity(&data);
        let relay = TestRelay::start(Options::new().allow_identity(&identity)).unwrap();
        sync::set_relay(&data, &relay.url().parse().unwrap()).unwrap();
        let device = Device {
            repo,
            data,
            relay,
            identity,
        };
        let mut opened = device.opened();
        on_runtime(async {
            pairing_requests::follow(&mut opened, WAIT)
                .await
                .expect("the device follows its mailbox");
        });
        device
    }

    fn opened(&self) -> Opened {
        block_on(opened::repository(&self.repo, &self.data, keys(&self.data))).unwrap()
    }

    /// The repository space `nxs init` created, where this device is the admin.
    fn repository(&self) -> SpaceId {
        let root = RepoRoot::find(&self.repo).unwrap();
        Config::read(&root).unwrap().repository.parse().unwrap()
    }

    /// The repository's factory space `nxs init` created with it, where this device is admin too.
    fn factory(&self) -> SpaceId {
        block_on(record::read(&self.opened()))
            .unwrap()
            .expect("init made the repository's factory space")
    }
}

#[test]
fn a_database_opened_for_pairing_holds_no_account_until_it_is_paired() {
    let browser = block_on(memory_pairing::open(token_relay(
        "ws://127.0.0.1:9".to_owned(),
    )))
    .unwrap();
    assert_eq!(members::account_identity(&browser), None);
    let invited = block_on(memory::invitation(&browser));
    assert!(
        !invited.invitation.trim().is_empty(),
        "it has an invitation"
    );
}

#[test]
fn a_wait_completes_once_a_device_of_the_account_pairs_through_the_relay() {
    let base = scratch("memory-pairing-wait");
    let device = Device::new(&base);
    let browser = block_on(memory_pairing::open(token_relay(device.relay.url()))).unwrap();
    let invitation = block_on(memory::invitation(&browser)).invitation;

    on_runtime(async {
        let wait = memory_pairing::wait_for_pairing(&browser, &device.identity)
            .await
            .expect("the browser waits for the account");
        assert!(!wait.until().is_empty(), "the wait says when it lapses");
        let opened = device.opened();
        let member = memory_pairing::pair_through_relay(&opened, &invitation)
            .await
            .expect("the device pairs the browser through the relay");
        assert_eq!(member.len(), 64, "the paired member's id: {member}");
        wait.completed().await.expect("the wait completes");
    });
    assert_eq!(
        members::account_identity(&browser).as_deref(),
        Some(device.identity.as_str()),
        "the browser is a device of the person's account"
    );
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_withdrawn_wait_expires_and_a_new_one_works_at_once() {
    let base = scratch("memory-pairing-withdraw");
    let device = Device::new(&base);
    let browser = block_on(memory_pairing::open(token_relay(device.relay.url()))).unwrap();

    on_runtime(async {
        let wait = memory_pairing::wait_for_pairing(&browser, &device.identity)
            .await
            .unwrap();
        let second = memory_pairing::wait_for_pairing(&browser, &device.identity).await;
        assert!(
            matches!(second, Err(PairingError::NotAllowed { .. })),
            "a second wait while one is open is refused: {second:?}"
        );
        wait.withdraw().await.expect("the wait is withdrawn");
        let ended = wait.completed().await;
        let message = match ended {
            Err(ref e @ PairingError::Expired { .. }) => e.to_string(),
            other => panic!("a withdrawn wait expires: {other:?}"),
        };
        assert!(
            message.contains("the asking side withdrew it"),
            "the person reads why it ended: {message}"
        );
        let again = memory_pairing::wait_for_pairing(&browser, &device.identity).await;
        assert!(again.is_ok(), "a new wait works at once: {again:?}");
    });
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_wait_for_an_identity_that_is_no_identity_is_refused() {
    let browser = block_on(memory_pairing::open(token_relay(
        "ws://127.0.0.1:9".to_owned(),
    )))
    .unwrap();
    let refused = on_runtime(memory_pairing::wait_for_pairing(&browser, "not hex"));
    assert!(
        matches!(refused, Err(PairingError::Invalid { .. })),
        "{refused:?}"
    );
}

/// The open requests `following` shows, once one arrived within 30 seconds.
async fn arrived(opened: &Opened) -> Vec<memory_pairing::Incoming> {
    let until = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let open = memory_pairing::open_requests(opened).expect("the device lists its requests");
        if !open.is_empty() || std::time::Instant::now() >= until {
            return open;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// The browser's request, posted, and the device following its mailbox, with the request as it
/// arrived there.
async fn asked(
    browser: &Opened,
    device: &Device,
) -> (
    memory_pairing::Requested,
    Opened,
    memory_pairing::Following,
    memory_pairing::Incoming,
) {
    let request = memory_pairing::request_pairing(browser, &device.identity)
        .await
        .expect("the browser asks the account");
    let opened = device.opened();
    let following = memory_pairing::follow(&opened)
        .await
        .expect("the device follows its mailbox");
    let mut open = arrived(&opened).await;
    assert_eq!(open.len(), 1, "the browser's request arrived");
    let incoming = open.remove(0);
    (request, opened, following, incoming)
}

#[test]
fn a_request_challenged_and_answered_with_its_two_words_pairs_the_browser_into_the_account() {
    let base = scratch("memory-pairing-words");
    let device = Device::new(&base);
    let browser = block_on(memory_pairing::open(token_relay(device.relay.url()))).unwrap();
    let invitation = block_on(memory::invitation(&browser)).invitation;
    let member = invitation
        .parse::<nocentraldb::Invitation>()
        .unwrap()
        .member()
        .to_string();

    on_runtime(async {
        let (request, _opened, _following, incoming) = asked(&browser, &device).await;
        assert!(!request.until().is_empty());
        assert_eq!(incoming.kind(), "device");
        assert_eq!(
            incoming.member(),
            member,
            "the device names the browser by its member id"
        );
        let positions = incoming
            .challenge()
            .await
            .expect("the device challenges it");
        assert!(
            positions[0] < positions[1] && positions[1] <= 32,
            "{positions:?}"
        );
        let challenge = request
            .challenged()
            .await
            .expect("the browser is challenged");
        assert_eq!(
            challenge.positions, positions,
            "both sides name the same positions"
        );
        let [first, second] = &challenge.words;
        incoming
            .accept([first, second])
            .await
            .expect("the person typed the two words");
        request.completed().await.expect("the request completes");
    });
    assert_eq!(
        members::account_identity(&browser).as_deref(),
        Some(device.identity.as_str()),
        "the browser is a device of the person's account"
    );
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_wrong_word_names_its_position_and_the_tries_left_and_the_third_declines() {
    let base = scratch("memory-pairing-wrong-word");
    let device = Device::new(&base);
    let browser = block_on(memory_pairing::open(token_relay(device.relay.url()))).unwrap();

    on_runtime(async {
        let (request, _opened, _following, incoming) = asked(&browser, &device).await;
        let positions = incoming.challenge().await.unwrap();
        let challenge = request.challenged().await.unwrap();
        let first = challenge.words[0].clone();
        let wrong = incoming.accept([first.as_str(), "wrong"]).await;
        match wrong {
            Err(PairingError::WrongWord {
                position,
                tries_left,
                ref message,
            }) => {
                assert_eq!(position, Some(positions[1]), "the second word is wrong");
                assert_eq!(tries_left, 2);
                assert!(!message.contains(&first), "never a word: {message}");
                let said = wrong.as_ref().unwrap_err().to_string();
                assert!(
                    said.contains(&format!("word {} does not match", positions[1]))
                        && said.contains("2 of 3 tries left"),
                    "the person reads the position and the tries left: {said}"
                );
            }
            other => panic!("not a wrong word: {other:?}"),
        }
        let wrong = incoming.accept(["wrong", "words"]).await;
        assert!(
            matches!(
                wrong,
                Err(PairingError::WrongWord { position: Some(p), tries_left: 1, .. }) if p == positions[0]
            ),
            "{wrong:?}"
        );
        let third = incoming.accept(["wrong", "words"]).await;
        assert!(matches!(third, Err(PairingError::Declined)), "{third:?}");
        let declined = request.completed().await;
        assert!(
            matches!(declined, Err(PairingError::Declined)),
            "{declined:?}"
        );
    });
    assert_eq!(members::account_identity(&browser), None);
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_request_is_answered_only_once_challenged_and_challenged_only_once() {
    let base = scratch("memory-pairing-not-waiting");
    let device = Device::new(&base);
    let browser = block_on(memory_pairing::open(token_relay(device.relay.url()))).unwrap();

    on_runtime(async {
        let (request, _opened, _following, incoming) = asked(&browser, &device).await;
        let early = incoming.accept(["some", "words"]).await;
        assert!(
            matches!(early, Err(PairingError::NotWaiting { .. })),
            "no answer before the challenge: {early:?}"
        );
        incoming.challenge().await.unwrap();
        let again = incoming.challenge().await;
        assert!(
            matches!(again, Err(PairingError::NotWaiting { .. })),
            "the positions stay as they are: {again:?}"
        );
        let challenge = request.challenged().await.unwrap();
        let [first, second] = &challenge.words;
        incoming.accept([first, second]).await.unwrap();
        request.completed().await.unwrap();
    });
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_withdrawn_request_rejects_as_withdrawn_and_waits_no_more_on_the_device() {
    let base = scratch("memory-pairing-withdrawn");
    let device = Device::new(&base);
    let browser = block_on(memory_pairing::open(token_relay(device.relay.url()))).unwrap();

    on_runtime(async {
        let (request, _opened, _following, incoming) = asked(&browser, &device).await;
        request.withdraw().await.expect("the browser withdraws it");
        let withdrawn = request.completed().await;
        assert!(
            matches!(withdrawn, Err(PairingError::Withdrawn)),
            "{withdrawn:?}"
        );
        let challenged = incoming.challenge().await;
        assert!(
            matches!(challenged, Err(PairingError::Withdrawn)),
            "the device learns why the request no longer waits: {challenged:?}"
        );
        let message = challenged.unwrap_err().to_string();
        assert!(message.contains("the asking side withdrew it"), "{message}");
    });
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_request_another_device_of_the_account_answered_rejects_as_answered() {
    let base = scratch("memory-pairing-answered");
    let device = Device::new(&base);
    let browser = block_on(memory_pairing::open(token_relay(device.relay.url()))).unwrap();
    let late = block_on(memory_pairing::open(token_relay(device.relay.url()))).unwrap();

    on_runtime(async {
        // The browser becomes a second device of the account.
        let (request, opened, device_following, incoming) = asked(&browser, &device).await;
        incoming.challenge().await.unwrap();
        let challenge = request.challenged().await.unwrap();
        let [first, second] = &challenge.words;
        incoming.accept([first, second]).await.unwrap();
        request.completed().await.unwrap();

        // Both devices are shown a new request, and the first one declines it.
        let request = memory_pairing::request_pairing(&late, &device.identity)
            .await
            .expect("another database asks the account");
        let (_browser_following, on_browser) = following(&browser).await;
        let mut open = arrived(&opened).await;
        assert_eq!(open.len(), 1, "the second request arrived on the device");
        let on_device = open.remove(0);
        on_device
            .decline()
            .await
            .expect("the first device declines");
        let declined = request.completed().await;
        assert!(
            matches!(declined, Err(PairingError::Declined)),
            "{declined:?}"
        );
        let until = std::time::Instant::now() + Duration::from_secs(30);
        while !memory_pairing::open_requests(&browser).unwrap().is_empty()
            && std::time::Instant::now() < until
        {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        let challenged = on_browser.challenge().await;
        let message = match challenged {
            Err(e) => e.to_string(),
            Ok(positions) => panic!("challenged an answered request: {positions:?}"),
        };
        assert!(
            message.contains("another device of the account already answered it"),
            "the second device reads why it has nothing to do: {message}"
        );
        drop(device_following);
    });
    drop(browser);
    drop(late);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_lapsed_request_says_it_lapsed_after_ten_minutes() {
    let lapsed = PairingError::Lapsed.to_string();
    assert!(lapsed.contains("lapsed after 10 minutes"), "{lapsed}");
}

#[test]
fn a_request_declined_before_its_challenge_rejects_as_declined() {
    let base = scratch("memory-pairing-declined");
    let device = Device::new(&base);
    let browser = block_on(memory_pairing::open(token_relay(device.relay.url()))).unwrap();

    on_runtime(async {
        let (request, _opened, _following, incoming) = asked(&browser, &device).await;
        incoming.decline().await.expect("the device declines");
        let declined = request.completed().await;
        assert!(
            matches!(declined, Err(PairingError::Declined)),
            "{declined:?}"
        );
    });
    assert_eq!(members::account_identity(&browser), None);
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_database_waiting_to_be_paired_follows_no_mailbox() {
    let browser = block_on(memory_pairing::open(token_relay(
        "ws://127.0.0.1:9".to_owned(),
    )))
    .unwrap();
    let refused = on_runtime(memory_pairing::follow(&browser));
    assert!(
        matches!(refused, Err(PairingError::NotAllowed { .. })),
        "{:?}",
        refused.map(|_| ())
    );
}

/// The device's open requests, once one arrived, with its follow of the mailbox.
async fn following(opened: &Opened) -> (memory_pairing::Following, memory_pairing::Incoming) {
    let following = memory_pairing::follow(opened)
        .await
        .expect("the device follows its mailbox");
    let mut open = arrived(opened).await;
    assert_eq!(open.len(), 1, "the request arrived");
    (following, open.remove(0))
}

/// What `asking` shows once challenged, read on a thread of its own: its wait runs a runtime of
/// its own, which may not start inside the device's.
fn shown(asking: &Asking) -> [String; 2] {
    std::thread::scope(|s| s.spawn(|| asking.challenged().words).join().unwrap())
}

#[test]
fn an_agents_request_is_accepted_into_the_spaces_named_each_with_its_role() {
    let base = scratch("memory-pairing-agent-spaces");
    let device = Device::new(&base);
    let repository = device.repository();
    fs::create_dir_all(base.join("pm")).unwrap();
    let asking = block_on(Asking::agent(
        &base.join("pm"),
        &device.relay.url(),
        &device.identity,
    ));
    let opened = device.opened();

    let added = on_runtime(async {
        let (_following, incoming) = following(&opened).await;
        assert_eq!(incoming.kind(), "agent");
        incoming
            .challenge()
            .await
            .expect("the device challenges it");
        let [first, second] = shown(&asking);
        let spaces = [(repository, MemberRole::Reader)];
        let wrong = incoming
            .accept_into([first.as_str(), "wrong"], &spaces)
            .await;
        assert!(
            matches!(wrong, Err(PairingError::WrongWord { tries_left: 2, .. })),
            "a wrong word with spaces is a wrong word: {wrong:?}"
        );
        incoming
            .accept_into([first.as_str(), second.as_str()], &spaces)
            .await
            .expect("the person typed the two words")
    });

    assert_eq!(added, vec![repository], "the accept added the agent there");
    asking.outcome().expect("the agent completed its pairing");
    let members = block_on(members::list(&opened)).unwrap();
    let agent = members
        .iter()
        .find(|m| m.member == asking.member())
        .expect("the agent is a member of the repository space");
    assert_eq!(agent.kind, MemberKind::Agent);
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_devices_request_that_names_spaces_is_refused_and_stays_open() {
    let base = scratch("memory-pairing-device-spaces");
    let device = Device::new(&base);
    let repository = device.repository();
    let factory = device.factory();
    let browser = block_on(memory_pairing::open(token_relay(device.relay.url()))).unwrap();

    on_runtime(async {
        let (request, _opened, _following, incoming) = asked(&browser, &device).await;
        incoming.challenge().await.unwrap();
        let challenge = request.challenged().await.unwrap();
        let [first, second] = &challenge.words;
        let refused = incoming
            .accept_into([first, second], &[(repository, MemberRole::Admin)])
            .await;
        assert!(
            matches!(refused, Err(PairingError::Invalid { .. })),
            "a device joins the spaces where the device is admin, never ones named: {refused:?}"
        );
        let added = incoming
            .accept_into([first, second], &[])
            .await
            .expect("the request stayed open, and without spaces the device pairs");
        let mut admin = vec![repository, factory];
        admin.sort_by_key(|s| s.to_string());
        let mut added = added;
        added.sort_by_key(|s| s.to_string());
        assert_eq!(
            added, admin,
            "NoCentralDB adds a device to the spaces where the device is admin: the repository \
             space and its factory space"
        );
        request.completed().await.expect("the request completes");
    });
    assert_eq!(
        members::account_identity(&browser).as_deref(),
        Some(device.identity.as_str())
    );
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

/// The open pairing request the device received through `requests`, once one arrived.
async fn open_request(
    requests: &pairing_requests::PairingRequests<'_>,
) -> pairing_requests::PairingRequest {
    let until = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let mut open = requests.open();
        if !open.is_empty() {
            return open.remove(0);
        }
        assert!(std::time::Instant::now() < until, "no request arrived");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[test]
fn a_declined_sessions_ad_hoc_space_is_taken_by_the_next_sessions_accept() {
    let base = scratch("pairing-requests-ad-hoc-reused");
    let device = Device::new(&base);
    fs::create_dir_all(device.repo.join("factory/roles")).unwrap();
    fs::write(device.repo.join("factory/roles/pm.md"), "# pm\n").unwrap();
    let mut opened = device.opened();
    let before = block_on(memory::spaces(&opened)).unwrap();
    let ask = |name: &str| {
        fs::create_dir_all(base.join(name)).unwrap();
        block_on(Asking::agent(
            &base.join(name),
            &device.relay.url(),
            &device.identity,
        ))
    };

    let declined = ask("pm-declined");
    on_runtime(async {
        let requests = pairing_requests::follow(&mut opened, WAIT).await.unwrap();
        let request = open_request(&requests).await;
        requests.prepare(&request).await.unwrap();
        request.challenge().await.unwrap();
        requests.decline(&request).await.unwrap();
    });
    assert!(
        declined.outcome().is_err(),
        "the first session was declined"
    );
    let prepared = block_on(memory::spaces(&opened)).unwrap();
    let left: Vec<SpaceId> = prepared
        .iter()
        .filter(|s| !before.contains(s))
        .copied()
        .collect();
    assert_eq!(
        left.len(),
        1,
        "the prepare created one ad-hoc space: {left:?}"
    );

    let accepted = ask("pm-accepted");
    let answered = on_runtime(async {
        let requests = pairing_requests::follow(&mut opened, WAIT).await.unwrap();
        let request = open_request(&requests).await;
        requests.prepare(&request).await.unwrap();
        request.challenge().await.unwrap();
        let [first, second] = shown(&accepted);
        requests
            .accept(&request, [first.as_str(), second.as_str()])
            .await
            .unwrap()
    });
    accepted.outcome().expect("the second session was paired");

    assert_eq!(
        answered.spaces.get(1),
        Some(&left[0]),
        "the accept took the ad-hoc space the declined request left, after the repository space \
         and before its factory space: {answered:?}"
    );
    assert_eq!(
        block_on(memory::spaces(&opened)).unwrap(),
        prepared,
        "and created no other"
    );
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}

/// NXS-685: a browser that was itself paired into the account pairs a further device through the
/// relay, as manufakt.io's phone pairs a new computer from its QR code, and that device then holds
/// the account and reads the account's spaces. The chain is device, browser, browser: each pairing
/// goes through `pair_through_relay`, as the browser package's `pairThroughRelay` does.
#[test]
fn a_paired_browser_pairs_a_further_device_which_then_reads_the_accounts_spaces() {
    let base = scratch("memory-pairing-chain");
    let device = Device::new(&base);
    let mut spaces = vec![device.repository(), device.factory()];
    spaces.sort_by_key(|s| s.to_string());
    let url = device.relay.url();
    on_runtime(async {
        let mut phone = memory_pairing::open(token_relay(url.clone()))
            .await
            .unwrap();
        let invitation = memory::invitation(&phone).await.invitation;
        let wait = memory_pairing::wait_for_pairing(&phone, &device.identity)
            .await
            .unwrap();
        let mut first = device.opened();
        memory_pairing::pair_through_relay(&first, &invitation)
            .await
            .expect("the device pairs the phone");
        wait.completed().await.expect("the phone is paired");
        sync::wait(&mut first, WAIT)
            .await
            .expect("the relay confirmed what the pairing wrote");
        memory_spaces::all_caught_up(&mut phone, WAIT)
            .await
            .expect("the phone catches up");
        assert_eq!(memory::spaces(&phone).await.unwrap(), spaces);

        let mut computer = memory_pairing::open(token_relay(url.clone()))
            .await
            .unwrap();
        let invitation = memory::invitation(&computer).await.invitation;
        let wait = memory_pairing::wait_for_pairing(&computer, &device.identity)
            .await
            .expect("the computer's wait finds the account's mailbox");
        let member = memory_pairing::pair_through_relay(&phone, &invitation)
            .await
            .expect("the paired phone pairs the computer");
        assert_eq!(member.len(), 64, "the paired member's id: {member}");
        wait.completed().await.expect("the computer is paired");
        assert_eq!(
            members::account_identity(&computer).as_deref(),
            Some(device.identity.as_str()),
            "the computer is a device of the account"
        );
        memory_spaces::all_caught_up(&mut computer, WAIT)
            .await
            .expect("the computer catches up");
        assert_eq!(
            memory::spaces(&computer).await.unwrap(),
            spaces,
            "the computer reads the account's spaces, the repository's and its factory's"
        );
    });
    fs::remove_dir_all(&base).unwrap();
}
