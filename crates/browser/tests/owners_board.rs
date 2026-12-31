//! NXS-651: the owner's board in the browser package (RFC 0014, "The browser package"), tested
//! natively: `board(spaceId, filter?)`, `boardEntry`, `boardForTicket`, the five writes
//! `boardDone`, `boardReply`, `boardPriority`, `boardReopen` and `boardClose`, `repositories`,
//! and `goals`/`goal` with `targetDate`, each in the shape of the RFC's interfaces, key by key and
//! in its order. Each reads or writes the coordination space the page names, as a person's
//! device; a space that is no coordination space has no board, no repositories and no goals.
//! `entryLink` opens the entry on the relay's own site, built from the relay the page gave `sync`.
//! A refused write rejects with the package's kebab-case `kind` and RFC 0014's code verbatim as
//! `code`. A write on a space that is no coordination space, held or not, is `entry-not-found`,
//! with no word of `nxs` or `nexus-flow.toml`, which a browser has neither of. `goals` lists every goal, as `nxs goal list --all`.

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use nexus_flow_browser::{
    board_entry_of, board_for_ticket_of, board_of, board_write, failure, goal as goal_of,
    goals as goals_of, repositories_of, BoardQuery, BoardWrite,
};
use nexus_flow_facade::{
    init_with, BoardPost, DataDir, DeviceKeys, Engine, GoalChoice, GoalStatus, NewGoal, Options,
    RelayError, SpaceId, SpaceKind, StatusChange,
};
use nexus_flow_store::data_dir::Platform;
use serde_json::Value;

/// Runs `future` to completion on this thread; a database without a relay needs no runtime.
fn block_on<F: Future>(future: F) -> F::Output {
    struct Unpark(Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => thread::park(),
        }
    }
}

/// The engine's options for a data directory at `path`, with the keys in a file.
fn options(path: &Path) -> Options {
    let root = path.to_path_buf();
    let data = DataDir::resolve(Platform::Linux, move |name| {
        (name == "NXS_DATA_DIR").then(|| root.clone().into_os_string())
    })
    .unwrap();
    let keys = DeviceKeys::File(data.root().join("device.keys"));
    Options { data, keys }
}

/// A repository `app` in a coordination space, set up by a person's device.
struct Group {
    base: PathBuf,
}

impl Group {
    fn new(test: &str) -> Group {
        let base = std::env::temp_dir().join(format!("nxs-browser-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("repo")).unwrap();
        let base = base.canonicalize().unwrap();
        block_on(init_with(&base.join("repo"), options(&base.join("data")))).unwrap();
        let group = Group { base };
        block_on(group.engine().coordination_create(Some("app"))).unwrap();
        group
    }

    fn engine(&self) -> Engine {
        block_on(Engine::open_with(
            &self.base.join("repo"),
            options(&self.base.join("data")),
        ))
        .unwrap()
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// The engine's space of the kind `kind`.
fn space(engine: &Engine, kind: SpaceKind) -> SpaceId {
    block_on(engine.listed_spaces())
        .unwrap()
        .into_iter()
        .find(|s| s.kind == Some(kind))
        .unwrap()
        .space
}

/// Posts an entry for `app` that asks about the ticket NXS-651, and gives its key.
fn post(engine: &Engine, summary: &str) -> String {
    let own = block_on(engine.repository()).unwrap();
    let post = BoardPost {
        ticket: Some("NXS-651".to_owned()),
        summary: summary.to_owned(),
        priority: 2,
        goal: GoalChoice::NoGoal,
        ..BoardPost::default()
    };
    block_on(engine.board_post(&own, post)).unwrap().entry.key
}

/// The keys of the JSON object `value` is, in the order they are written.
fn keys(value: &impl serde::Serialize) -> Vec<String> {
    let text = serde_json::to_string(value).unwrap();
    let object: serde_json::Map<String, Value> = serde_json::from_str(&text).unwrap();
    let mut keys: Vec<(usize, String)> = object
        .keys()
        .map(|k| (text.find(&format!("\"{k}\":")).unwrap(), k.clone()))
        .collect();
    keys.sort();
    keys.into_iter().map(|(_, k)| k).collect()
}

fn json(value: &impl serde::Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}

/// The keys of `BoardEntry`, in the order of the RFC's interface.
const ENTRY: [&str; 29] = [
    "key",
    "kind",
    "repository",
    "pr",
    "head",
    "firstHead",
    "changed",
    "ticket",
    "ticketPriority",
    "url",
    "link",
    "entryLink",
    "summary",
    "goal",
    "priority",
    "state",
    "turn",
    "shown",
    "held",
    "code",
    "expedite",
    "waitingSince",
    "replies",
    "chat",
    "createdAt",
    "createdBy",
    "stateAt",
    "stateBy",
    "conflict",
];

const RELAY: Option<&str> = Some("wss://sync.manufakt.io/v1");

#[test]
fn board_reads_the_coordination_space_the_page_names_in_the_shape_of_board_entry() {
    let group = Group::new("owners-board-read");
    let mut engine = group.engine();
    let key = post(&engine, "Pick an option");
    let coordination = space(&engine, SpaceKind::Coordination);
    let repository = space(&engine, SpaceKind::Repository);

    let board = block_on(board_of(
        &mut engine,
        coordination,
        &BoardQuery::default(),
        RELAY,
    ))
    .unwrap();
    assert_eq!(board.len(), 1);
    assert_eq!(keys(&board[0]), ENTRY);
    let entry = json(&board[0]);
    assert_eq!(entry["key"], key.as_str());
    assert_eq!(entry["kind"], "ticket");
    assert_eq!(entry["repository"], "app");
    assert_eq!(entry["ticket"], "NXS-651");
    assert_eq!(entry["priority"], 2);
    assert_eq!(entry["state"], "open");
    assert_eq!(entry["turn"], "owner");
    assert_eq!(entry["head"], Value::Null);
    assert_eq!(entry["held"], Value::Null);
    assert_eq!(entry["goal"], Value::Null);
    assert_eq!(
        entry["entryLink"],
        format!("https://app.manufakt.io/coordination/{coordination}?entry={key}").as_str()
    );
    assert_eq!(
        keys(&board[0].created_by),
        ["kind", "name", "role", "memberKind"],
        "a Person, as the tickets' board has it"
    );
    assert_eq!(entry["createdBy"]["role"], "owner");
    assert_eq!(
        entry["createdBy"]["memberKind"], "device",
        "a person's device, so the page can write \"owner\" (NXS-676)"
    );

    let unsynced = block_on(board_of(
        &mut engine,
        coordination,
        &BoardQuery::default(),
        None,
    ))
    .unwrap();
    assert_eq!(json(&unsynced[0])["entryLink"], Value::Null);

    let filter: BoardQuery = serde_json::from_str(r#"{"all":true,"repository":"app"}"#).unwrap();
    let all = block_on(board_of(&mut engine, coordination, &filter, RELAY)).unwrap();
    assert_eq!(all.len(), 1);

    let none = block_on(board_of(
        &mut engine,
        repository,
        &BoardQuery::default(),
        RELAY,
    ))
    .unwrap();
    assert!(none.is_empty(), "a repository space has no board");
}

#[test]
fn board_entry_adds_the_thread_and_check_and_board_for_ticket_finds_the_ticket_s_entries() {
    let group = Group::new("owners-board-entry");
    let mut engine = group.engine();
    let key = post(&engine, "Pick an option");
    let coordination = space(&engine, SpaceKind::Coordination);

    let shown = block_on(board_entry_of(&mut engine, coordination, &key, RELAY))
        .unwrap()
        .expect("the entry");
    let mut with_thread: Vec<&str> = ENTRY.to_vec();
    with_thread.extend(["thread", "check"]);
    assert_eq!(keys(&shown), with_thread);
    let shown = json(&shown);
    assert_eq!(shown["thread"], Value::Array(Vec::new()));
    assert_eq!(shown["check"], Value::Null);

    let missing = block_on(board_entry_of(&mut engine, coordination, "zz.999", RELAY)).unwrap();
    assert!(
        missing.is_none(),
        "an entry the board does not hold is null"
    );

    let found = block_on(board_for_ticket_of(
        &mut engine,
        coordination,
        "app",
        "NXS-651",
        RELAY,
    ))
    .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(json(&found[0])["key"], key.as_str());
    let other = block_on(board_for_ticket_of(
        &mut engine,
        coordination,
        "app",
        "NXS-1",
        RELAY,
    ))
    .unwrap();
    assert!(other.is_empty());
}

#[test]
fn the_five_writes_answer_the_entry_as_a_person_s_device_changed_it() {
    let group = Group::new("owners-board-writes");
    let mut engine = group.engine();
    let key = post(&engine, "Pick an option");
    let coordination = space(&engine, SpaceKind::Coordination);
    let mut write = |write: BoardWrite| {
        json(&block_on(board_write(&mut engine, coordination, &key, write, RELAY)).unwrap())
    };

    let replied = write(BoardWrite::Reply {
        body: "Which one?".to_owned(),
    });
    assert_eq!(replied["turn"], "pm");
    assert_eq!(replied["replies"], 1);
    assert!(
        replied.get("thread").is_none(),
        "only boardEntry has a thread"
    );
    assert!(
        replied.get("check").is_none(),
        "only boardEntry has a check"
    );

    let prioritized = write(BoardWrite::Priority {
        priority: 0,
        reason: Some("Blocks G2".to_owned()),
    });
    assert_eq!(prioritized["priority"], 0);
    let done = write(BoardWrite::Done { comment: None });
    assert_eq!(done["state"], "done");
    let reopened = write(BoardWrite::Reopen {
        reason: "Not yet".to_owned(),
    });
    assert_eq!(reopened["state"], "open");
    let closed = write(BoardWrite::Close {
        reason: "Moot".to_owned(),
    });
    assert_eq!(closed["state"], "closed");
    let reply = BoardWrite::Reply {
        body: "Why closed?".to_owned(),
    };
    let item = block_on(board_write(&mut engine, coordination, &key, reply, RELAY)).unwrap();
    assert_eq!(keys(&item), ENTRY);
}

#[test]
fn repositories_lists_the_coordination_space_s_records_with_their_ticket_link() {
    let group = Group::new("owners-board-repositories");
    let mut engine = group.engine();
    let coordination = space(&engine, SpaceKind::Coordination);
    let repository = space(&engine, SpaceKind::Repository);
    let own = block_on(engine.repository()).unwrap();
    block_on(engine.repository_set_ticket_link(&own, "https://linear.app/nxs/issue/{ticket}"))
        .unwrap();

    let listed = block_on(repositories_of(&mut engine, coordination)).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(
        keys(&listed[0]),
        ["name", "space", "left", "ticketLink"],
        "the keys of nxs repository list, in its order"
    );
    assert_eq!(
        json(&listed[0]),
        serde_json::json!({
            "name": "app",
            "space": repository.to_string(),
            "left": false,
            "ticketLink": "https://linear.app/nxs/issue/{ticket}",
        })
    );
    let none = block_on(repositories_of(&mut engine, repository)).unwrap();
    assert!(
        none.is_empty(),
        "a repository space has no repository records"
    );
}

#[test]
fn goals_and_goal_read_the_coordination_space_s_goals_with_their_target_date() {
    let group = Group::new("owners-board-goals");
    let mut engine = group.engine();
    let coordination = space(&engine, SpaceKind::Coordination);
    let repository = space(&engine, SpaceKind::Repository);
    let added = block_on(engine.goal_add(NewGoal {
        coordination: true,
        consumer: Some("app".to_owned()),
        title: "Ship the board".to_owned(),
        reached_when: Some("The owner works from it".to_owned()),
        target_date: Some("2027-01-03".to_owned()),
        ..NewGoal::default()
    }))
    .unwrap();
    let dropped = block_on(engine.goal_add(NewGoal {
        coordination: true,
        consumer: Some("app".to_owned()),
        title: "An old plan".to_owned(),
        ..NewGoal::default()
    }))
    .unwrap();
    block_on(engine.goal_status(
        &dropped.key,
        StatusChange {
            status: GoalStatus::Dropped,
            place: None,
            comment: Some("Superseded".to_owned()),
        },
    ))
    .unwrap();

    let goals = block_on(goals_of(&mut engine, coordination)).unwrap();
    assert_eq!(goals.len(), 2, "every goal, as nxs goal list --all");
    assert_eq!(
        keys(&goals[0]),
        [
            "key",
            "title",
            "description",
            "reachedWhen",
            "targetDate",
            "status",
            "position",
            "statusAt",
            "statusBy",
            "statusComment",
            "owner",
            "consumer",
            "contributors",
            "movedTo",
            "movedFrom",
            "conflict",
        ]
    );
    let goal = json(&goals[0]);
    assert_eq!(goal["key"], added.key.as_str());
    assert_eq!(goal["targetDate"], "2027-01-03");
    assert_eq!(goal["status"], "later");
    assert_eq!(goal["consumer"], "app");
    assert_eq!(goal["contributors"], Value::Array(Vec::new()));

    let one = block_on(goal_of(&mut engine, coordination, &added.key))
        .unwrap()
        .expect("the goal");
    assert_eq!(json(&one)["targetDate"], "2027-01-03");
    let missing = block_on(goal_of(&mut engine, coordination, "zz.999")).unwrap();
    assert!(missing.is_none(), "a goal the space does not hold is null");
    let none = block_on(goals_of(&mut engine, repository)).unwrap();
    assert!(
        none.is_empty(),
        "a repository space holds no goals in the board's first step"
    );
}

#[test]
fn a_write_the_entry_s_state_does_not_allow_rejects_with_the_rfc_s_code() {
    let group = Group::new("owners-board-refused");
    let mut engine = group.engine();
    let key = post(&engine, "Pick an option");
    let coordination = space(&engine, SpaceKind::Coordination);
    let reopen = BoardWrite::Reopen {
        reason: "It is open".to_owned(),
    };
    let refused = block_on(board_write(&mut engine, coordination, &key, reopen, RELAY))
        .expect_err("an open entry cannot be reopened");
    let refused = failure(&refused);
    assert_eq!(refused.kind, "board-transition-not-allowed");
    assert_eq!(refused.code, Some("board_transition_not_allowed"));
    let text = serde_json::to_string(&refused).unwrap();
    assert!(
        text.contains(r#""code":"board_transition_not_allowed""#),
        "{text}"
    );
    let done = BoardWrite::Done { comment: None };
    let missing = block_on(board_write(
        &mut engine,
        coordination,
        "zz.999",
        done,
        RELAY,
    ))
    .expect_err("no such entry");
    let missing = failure(&missing);
    assert_eq!(missing.kind, "entry-not-found");
    assert_eq!(missing.code, Some("entry_not_found"));
}

async fn nowhere() -> Result<String, RelayError> {
    Err(RelayError::Unavailable)
}

/// The five writes, each on the entry `key`.
fn writes() -> [BoardWrite; 5] {
    [
        BoardWrite::Done { comment: None },
        BoardWrite::Reply {
            body: "Yes".to_owned(),
        },
        BoardWrite::Priority {
            priority: 1,
            reason: None,
        },
        BoardWrite::Reopen {
            reason: "Again".to_owned(),
        },
        BoardWrite::Close {
            reason: "Not needed".to_owned(),
        },
    ]
}

/// What a write on `space` rejects with, as the package names it.
fn refused_on(
    engine: &mut Engine,
    space: SpaceId,
    write: BoardWrite,
) -> nexus_flow_browser::Failure {
    let refused = block_on(board_write(engine, space, "ka.1", write, RELAY))
        .expect_err("a space that is no coordination space has no entry");
    failure(&refused)
}

#[test]
fn a_write_on_a_space_that_is_no_coordination_space_is_entry_not_found_without_cli_words() {
    let mut browser = block_on(Engine::open_in_memory(nowhere)).unwrap();
    let unheld: SpaceId = "00112233445566778899aabbccddeeff".parse().unwrap();
    let group = Group::new("owners-board-no-coordination");
    let mut device = group.engine();
    let repository = space(&device, SpaceKind::Repository);

    let mut refusals = Vec::new();
    for write in writes() {
        refusals.push(refused_on(&mut browser, unheld, write));
    }
    for write in writes() {
        refusals.push(refused_on(&mut device, repository, write));
    }
    for refused in refusals {
        assert_eq!(refused.kind, "entry-not-found", "{refused:?}");
        assert_eq!(refused.code, Some("entry_not_found"), "{refused:?}");
        for cli in ["nexus-flow.toml", "nxs "] {
            assert!(!refused.message.contains(cli), "{refused:?}");
        }
    }
}
