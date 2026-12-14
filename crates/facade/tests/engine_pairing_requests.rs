//! `Engine::pairing_requests` (RFC 0001, "Pairing through the relay"; RFC 0011, "The person
//! accepts"; "The library seam"): on a device of the account, the open requests in the account's
//! pairing mailbox, a new device's and a pm session's alike, each with its kind, its fingerprint
//! as digits, its times and the two positions the SDK picked; accepting one with the two typed
//! words pairs it, a wrong word names its position and leaves the request open, and declining
//! tells the asking side. A database that syncs with no relay follows no mailbox.
//!
//! The requests go through NoCentralDB's in-process test relay, posted by the store's test
//! helper, since nexus-flow's own asking side comes with later tickets.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    set_relay, AnswerState, Engine, Error, Options, PairingKind, PairingRequest, PairingRequests,
    PairingRequestsError,
};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::pairing::Asking;
use nexus_flow_store::testing::relay::Relay;

/// How long a sync or a request against the loopback relay may take before the test fails.
const WAIT: Duration = Duration::from_secs(30);

/// A device of an account with a repository space, syncing through a test relay that allows it.
struct Account {
    base: PathBuf,
    repo: PathBuf,
    setup: Options,
    relay: Relay,
}

impl Account {
    fn new(test: &str) -> Account {
        let base = scratch(test);
        let repo = base.join("repo");
        let setup = options(&base.join("data"));
        block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
        let relay = block_on(Relay::allowing(&setup.data, setup.keys.clone()));
        set_relay(&setup, &relay.url().parse().unwrap()).unwrap();
        Account {
            base,
            repo,
            setup,
            relay,
        }
    }

    fn engine(&self) -> Engine {
        block_on(Engine::open_with(&self.repo, self.setup.clone())).unwrap()
    }

    fn folder(&self, name: &str) -> PathBuf {
        let folder = self.base.join(name);
        fs::create_dir_all(&folder).unwrap();
        folder
    }
}

impl Drop for Account {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// The open requests once `count` of them arrived, oldest first.
fn arrived(requests: &PairingRequests<'_>, count: usize) -> Vec<PairingRequest> {
    let until = Instant::now() + WAIT;
    loop {
        let open = requests.open();
        if open.len() >= count || Instant::now() >= until {
            return open;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// The words `asking` shows at the positions `request` asks for.
fn words(asking: &Asking, request: &PairingRequest) -> [&'static str; 2] {
    let [first, second] = request.challenge();
    [asking.word(first), asking.word(second)]
}

fn identity(engine: &Engine) -> String {
    engine
        .account_identity()
        .expect("the device holds an account")
}

fn post_device(account: &Account, identity: &str, folder: &Path) -> Asking {
    block_on(Asking::device(folder, &account.relay.url(), identity))
}

#[test]
fn a_new_devices_request_is_listed_and_accepting_it_with_the_words_pairs_it() {
    let account = Account::new("engine-pairing-requests-device");
    let mut engine = account.engine();
    let me = identity(&engine);
    let requests = block_on(engine.pairing_requests(Some(WAIT))).unwrap();
    let asking = post_device(&account, &me, &account.folder("new-device"));

    let open = arrived(&requests, 1);
    assert_eq!(open.len(), 1, "{open:?}");
    let request = &open[0];
    assert_eq!(request.kind(), PairingKind::Device);
    assert_eq!(request.kind().as_str(), "device");
    assert_eq!(request.fingerprint(), asking.fingerprint());
    assert!(
        request
            .fingerprint()
            .chars()
            .all(|c| c.is_ascii_digit() || c == ' '),
        "digits only: {}",
        request.fingerprint()
    );
    let [first, second] = request.challenge();
    assert!(
        1 <= first && first < second && second <= 32,
        "{first} {second}"
    );
    assert!(
        request.posted_at().ends_with('Z'),
        "{}",
        request.posted_at()
    );
    assert!(request.until() > request.posted_at());

    let answered = block_on(requests.accept(request, words(&asking, request))).unwrap();

    assert_eq!(answered.state, AnswerState::Paired);
    assert_eq!(answered.state.as_str(), "paired");
    assert_eq!(answered.kind, PairingKind::Device);
    assert_eq!(answered.fingerprint, asking.fingerprint());
    asking
        .outcome()
        .expect("the new device completed its pairing");
    let member = answered
        .member
        .expect("the new device's member, which the repository space gained");
    drop(requests);
    let listed = block_on(engine.members()).unwrap();
    let row = listed.iter().find(|m| m.member == member).expect("listed");
    assert!(row.role.is_some(), "its spaceMember record: {row:?}");
}

#[test]
fn a_sessions_request_is_listed_as_an_agent_and_accepting_it_pairs_it_into_no_space() {
    let account = Account::new("engine-pairing-requests-agent");
    let mut engine = account.engine();
    let me = identity(&engine);
    let requests = block_on(engine.pairing_requests(Some(WAIT))).unwrap();
    let asking = block_on(Asking::agent(
        &account.folder("pm"),
        &account.relay.url(),
        &me,
    ));

    let open = arrived(&requests, 1);
    let request = &open[0];
    assert_eq!(request.kind(), PairingKind::Agent);
    assert_eq!(request.kind().as_str(), "agent");

    let answered = block_on(requests.accept(request, words(&asking, request))).unwrap();

    assert_eq!(answered.state, AnswerState::Paired);
    assert_eq!(answered.kind, PairingKind::Agent);
    assert_eq!(
        answered.member, None,
        "an agent joins no space by its pairing"
    );
    asking.outcome().expect("the session completed its pairing");
}

#[test]
fn a_wrong_word_names_its_position_and_the_request_stays_open() {
    let account = Account::new("engine-pairing-requests-wrong");
    let mut engine = account.engine();
    let me = identity(&engine);
    let requests = block_on(engine.pairing_requests(Some(WAIT))).unwrap();
    let asking = post_device(&account, &me, &account.folder("new"));

    let open = arrived(&requests, 1);
    let request = &open[0];
    let [first, second] = request.challenge();
    let right = asking.word(first);
    let wrong = if asking.word(second) == "zebra" {
        "apple"
    } else {
        "zebra"
    };

    let err = block_on(requests.accept(request, [right, wrong])).unwrap_err();

    assert!(
        matches!(err, PairingRequestsError::WrongWord { .. }),
        "{err:?}"
    );
    let text = err.to_string();
    assert!(text.contains(&format!("word {second}")), "{text}");
    assert!(!text.contains(asking.word(second)), "never a word: {text}");
    assert_eq!(requests.open().len(), 1, "the request stays open");
    let answered = block_on(requests.accept(request, words(&asking, request))).unwrap();
    assert_eq!(answered.state, AnswerState::Paired);
}

#[test]
fn declining_a_request_tells_the_asking_side() {
    let account = Account::new("engine-pairing-requests-decline");
    let mut engine = account.engine();
    let me = identity(&engine);
    let requests = block_on(engine.pairing_requests(Some(WAIT))).unwrap();
    let asking = block_on(Asking::agent(
        &account.folder("pm"),
        &account.relay.url(),
        &me,
    ));

    let open = arrived(&requests, 1);
    let answered = block_on(requests.decline(&open[0])).unwrap();

    assert_eq!(answered.state, AnswerState::Declined);
    assert_eq!(answered.state.as_str(), "declined");
    assert_eq!(answered.member, None);
    assert_eq!(answered.fingerprint, asking.fingerprint());
    assert_eq!(asking.outcome(), Err("PairingDeclined".to_owned()));
    assert!(requests.open().is_empty(), "it closed");
}

#[test]
fn a_database_that_syncs_with_no_relay_follows_no_mailbox() {
    let base = scratch("engine-pairing-requests-island");
    let setup = options(&base.join("data"));
    block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
    let mut engine = block_on(Engine::open_with(&base.join("repo"), setup)).unwrap();

    let err = block_on(engine.pairing_requests(Some(WAIT)))
        .map(|_| ())
        .unwrap_err();

    assert!(
        matches!(
            err,
            Error::PairingRequests(PairingRequestsError::NotAllowed { .. })
        ),
        "{err:?}"
    );
    fs::remove_dir_all(&base).unwrap();
}
