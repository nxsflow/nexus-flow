//! The goals and decisions in the browser package (RFC 0013, "The browser package"), tested
//! natively: `goals(spaceId)` and `goal(spaceId, key)` of a repository space and of a coordination
//! space, each its own goals, `decisions(spaceId, filter?)` and `decision(spaceId, handle)` of a
//! repository space, and `TicketItem.goals`, the goals a ticket serves, resolved in the
//! coordination space. Each answers the RFC's TypeScript shape in camel case, members by tag and
//! role. A coordination goal names its `consumer` (NXS-640).

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use nexus_flow_browser::{decision, decisions, goal, goals, read_of, DecisionsFilter};
use nexus_flow_facade::{
    DataDir, DeviceKeys, Engine, GoalPlace, NewDecision, NewGoal, NewReference, NewTicket, Options,
    SpaceId, SpaceKind,
};
use nexus_flow_store::data_dir::Platform;
use nexus_flow_store::space::init;
use serde_json::{json, Value};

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

fn scratch(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nxs-browser-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("repo")).unwrap();
    dir.canonicalize().unwrap()
}

fn options(path: &Path) -> Options {
    let root = path.to_path_buf();
    let data = DataDir::resolve(Platform::Linux, move |name| {
        (name == "NXS_DATA_DIR").then(|| root.clone().into_os_string())
    })
    .unwrap();
    let keys = DeviceKeys::File(data.root().join("device.keys"));
    Options { data, keys }
}

fn json_of<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap()
}

/// A repository with its coordination space, two goals, a ticket that serves the one in focus,
/// and two decisions, the later superseding the earlier.
struct Repo {
    base: PathBuf,
    engine: Engine,
    repository: SpaceId,
    coordination: SpaceId,
    focus: String,
    later: String,
    superseded: String,
    current: String,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let repo = base.join("repo");
        let setup = options(&base.join("data"));
        block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
        let mut engine = block_on(Engine::open_with(&repo, setup.clone())).unwrap();
        block_on(engine.coordination_create(Some("app"))).unwrap();
        drop(engine);
        let engine = block_on(Engine::open_with(&repo, setup)).unwrap();
        let focus = block_on(engine.goal_add(NewGoal {
            title: "Ship the factory".to_owned(),
            description: Some("Why it matters.".to_owned()),
            reached_when: Some("It ships.".to_owned()),
            focus: Some(GoalPlace::Last),
            coordination: true,
            consumer: Some("app".to_owned()),
            ..NewGoal::default()
        }))
        .unwrap()
        .key;
        let later = block_on(engine.goal_add(NewGoal {
            title: "Later".to_owned(),
            coordination: true,
            consumer: Some("app".to_owned()),
            ..NewGoal::default()
        }))
        .unwrap()
        .key;
        let ticket = block_on(engine.ticket_create(NewTicket {
            kind: "feature".to_owned(),
            title: "Serves the goal".to_owned(),
            description: "Why it exists".to_owned(),
            ..NewTicket::default()
        }))
        .unwrap()
        .key;
        block_on(engine.ticket_ref(
            &ticket,
            NewReference {
                kind: "serves".to_owned(),
                target: focus.clone(),
                ..NewReference::default()
            },
        ))
        .unwrap();
        let decide = |title: &str, date: &str, supersedes: Vec<String>| NewDecision {
            title: title.to_owned(),
            why: "Because it holds".to_owned(),
            instead_of: "The option not taken".to_owned(),
            topics: vec!["factory".to_owned()],
            tickets: vec!["NXS-641".to_owned()],
            date: Some(date.to_owned()),
            decided_by: Some("pm".to_owned()),
            supersedes,
            ..NewDecision::default()
        };
        let superseded = block_on(engine.decision_add(decide("First", "2026-12-27", vec![])))
            .unwrap()
            .handle;
        let current =
            block_on(engine.decision_add(decide("Second", "2026-12-28", vec![superseded.clone()])))
                .unwrap()
                .handle;
        let held = block_on(engine.listed_spaces()).unwrap();
        let of = |kind| held.iter().find(|s| s.kind == Some(kind)).unwrap().space;
        Repo {
            base,
            repository: of(SpaceKind::Repository),
            coordination: of(SpaceKind::Coordination),
            engine,
            focus,
            later,
            superseded,
            current,
        }
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn the_goals_of_a_coordination_space_come_in_focus_first() {
    let mut repo = Repo::new("browser-goals");
    let coordination = repo.coordination;

    let listed = json_of(&block_on(goals(&mut repo.engine, coordination)).unwrap());

    let keys: Vec<&str> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, [repo.focus.as_str(), repo.later.as_str()]);
    let first = &listed[0];
    assert_eq!(first["title"], "Ship the factory");
    assert_eq!(first["description"], "Why it matters.");
    assert_eq!(first["reachedWhen"], "It ships.");
    assert_eq!(first["status"], "focus");
    assert_eq!(first["position"], 1);
    assert_eq!(first["statusBy"]["kind"], "member");
    assert_eq!(first["statusBy"]["role"], "owner");
    assert_eq!(first["owner"], Value::Null);
    assert_eq!(first["consumer"], "app");
    assert_eq!(first["contributors"], json!([]));
    assert_eq!(first["movedTo"], Value::Null);
    assert_eq!(first["movedFrom"], Value::Null);
    assert_eq!(first["conflict"], false);
    assert_eq!(listed[1]["position"], Value::Null);

    let one = json_of(&block_on(goal(&mut repo.engine, coordination, &repo.later)).unwrap());
    assert_eq!(one["title"], "Later");
    assert_eq!(
        json_of(&block_on(goal(&mut repo.engine, coordination, "zz.9")).unwrap()),
        Value::Null
    );
    let repository = repo.repository;
    assert!(
        block_on(goals(&mut repo.engine, repository))
            .unwrap()
            .is_empty(),
        "the repository space holds none of the coordination's goals"
    );
}

#[test]
fn the_goals_of_a_repository_space_are_its_own() {
    let mut repo = Repo::new("browser-repository-goals");
    let own = block_on(repo.engine.goal_add(NewGoal {
        title: "Ship the beta".to_owned(),
        focus: Some(GoalPlace::Last),
        ..NewGoal::default()
    }))
    .unwrap();
    let (repository, coordination) = (repo.repository, repo.coordination);

    let listed = json_of(&block_on(goals(&mut repo.engine, repository)).unwrap());
    let shared = json_of(&block_on(goals(&mut repo.engine, coordination)).unwrap());
    let one = json_of(&block_on(goal(&mut repo.engine, repository, &own.key)).unwrap());

    let titles = |listed: &Value| -> Vec<String> {
        listed
            .as_array()
            .unwrap()
            .iter()
            .map(|g| g["title"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(titles(&listed), ["Ship the beta"]);
    assert_eq!(listed[0]["position"], 1);
    assert_eq!(listed[0]["consumer"], Value::Null);
    assert_eq!(titles(&shared), ["Ship the factory", "Later"]);
    assert_eq!(one["title"], "Ship the beta");
    assert_eq!(
        json_of(&block_on(goal(&mut repo.engine, coordination, &own.id)).unwrap()),
        Value::Null,
        "the coordination does not hold the repository's goal"
    );
}

#[test]
fn a_ticket_shows_the_goal_it_serves() {
    let mut repo = Repo::new("browser-ticket-goals");

    let board = json_of(&block_on(read_of(&mut repo.engine, repo.repository)).unwrap());

    let ticket = &board["unassigned"][0];
    assert_eq!(
        ticket["goals"],
        json!([{
            "key": repo.focus,
            "title": "Ship the factory",
            "status": "focus",
            "space": "coordination",
            "movedFrom": null,
        }])
    );
}

/// NXS-640: a moved goal names the coordination goal it became, that goal the repository goal it
/// came from and its contributors, and a ticket that served the repository goal shows the
/// coordination goal, through `movedFrom`.
#[test]
fn a_moved_goal_is_followed_and_the_coordination_goal_names_where_it_came_from() {
    let mut repo = Repo::new("browser-moved-goals");
    let own = block_on(repo.engine.goal_add(NewGoal {
        title: "Ship the beta".to_owned(),
        ..NewGoal::default()
    }))
    .unwrap();
    let ticket = block_on(repo.engine.ticket_create(NewTicket {
        title: "Release notes".to_owned(),
        kind: "feature".to_owned(),
        description: "Why it exists".to_owned(),
        ..NewTicket::default()
    }))
    .unwrap()
    .key;
    block_on(repo.engine.ticket_ref(
        &ticket,
        NewReference {
            kind: "serves".to_owned(),
            target: own.id.clone(),
            ..NewReference::default()
        },
    ))
    .unwrap();
    let moved = block_on(
        repo.engine
            .goal_move(&own.id, Some("app"), &["app".to_owned()]),
    )
    .unwrap();
    let (repository, coordination) = (repo.repository, repo.coordination);

    let old = json_of(&block_on(goal(&mut repo.engine, repository, &own.id)).unwrap());
    let new = json_of(&block_on(goal(&mut repo.engine, coordination, &moved.id)).unwrap());
    let board = json_of(&block_on(read_of(&mut repo.engine, repository)).unwrap());

    assert_eq!(old["status"], "moved");
    assert_eq!(
        old["movedTo"],
        json!({ "key": moved.key, "title": "Ship the beta" })
    );
    assert_eq!(new["contributors"], json!(["app"]));
    assert_eq!(
        new["movedFrom"],
        json!({ "repository": "app", "key": own.key })
    );
    let served = board["unassigned"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["key"] == ticket.as_str())
        .unwrap();
    assert_eq!(
        served["goals"],
        json!([{
            "key": moved.key,
            "title": "Ship the beta",
            "status": "later",
            "space": "coordination",
            "movedFrom": { "repository": "app", "key": own.key },
        }])
    );
}

#[test]
fn the_decisions_are_listed_as_the_index_and_one_is_read_in_full() {
    let mut repo = Repo::new("browser-decisions");
    let repository = repo.repository;

    let all = json_of(&block_on(decisions(&mut repo.engine, repository, None)).unwrap());
    let handles: Vec<&str> = all
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["handle"].as_str().unwrap())
        .collect();
    assert_eq!(handles, [repo.superseded.as_str(), repo.current.as_str()]);
    let first = &all[0];
    assert_eq!(first["inForce"], false);
    assert_eq!(first["supersededBy"][0]["handle"], repo.current);
    assert_eq!(first["tickets"], "NXS-641");
    assert_eq!(first["why"], "Because it holds", "NXS-680");
    assert_eq!(first["decidedBy"], "pm", "NXS-680");
    assert!(
        first.get("insteadOf").is_none(),
        "an index line, not the decision in full"
    );

    let filter = DecisionsFilter {
        current: Some(true),
        topic: Some("factory".to_owned()),
        ..DecisionsFilter::default()
    };
    let current = block_on(decisions(&mut repo.engine, repository, Some(filter))).unwrap();
    assert_eq!(current.len(), 1);
    let since = DecisionsFilter {
        since: Some("2026-12-28".to_owned()),
        ..DecisionsFilter::default()
    };
    assert_eq!(
        block_on(decisions(&mut repo.engine, repository, Some(since)))
            .unwrap()
            .len(),
        1
    );

    let full = json_of(&block_on(decision(&mut repo.engine, repository, &repo.current)).unwrap());
    assert_eq!(full["title"], "Second");
    assert_eq!(full["why"], "Because it holds");
    assert_eq!(full["insteadOf"], "The option not taken");
    assert_eq!(full["decidedBy"], "pm");
    assert_eq!(full["inForce"], true);
    assert_eq!(full["supersedes"][0]["handle"], repo.superseded);
    assert_eq!(full["topics"], json!(["factory"]));
    assert_eq!(full["author"]["kind"], "member");
    assert_eq!(full["subjects"][0]["label"], "NXS-641");
    assert_eq!(
        json_of(&block_on(decision(&mut repo.engine, repository, "2026-01-01-nothing")).unwrap()),
        Value::Null
    );
}

/// This repository's decisions, from `factory/decisions/`, as `NewDecision`s: the heading's date,
/// tickets and title, the four fields and the handle's slug from the file name. A ticket part
/// that is no list of tickets, such as a range or `no ticket`, is left out.
fn this_repository_s_decisions() -> Vec<NewDecision> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../factory/decisions");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .collect();
    files.sort();
    files
        .iter()
        .filter_map(|path| {
            let text = fs::read_to_string(path).unwrap();
            let heading = text.lines().next()?.strip_prefix("# ")?;
            let mut parts = heading.splitn(3, " · ");
            let (date, tickets, title) = (parts.next()?, parts.next()?, parts.next()?);
            let field = |name: &str| {
                text.lines()
                    .find_map(|l| l.strip_prefix(&format!("- {name}: ")))
                    .map(str::to_owned)
            };
            let tickets = tickets
                .split(", ")
                .filter(|t| t.starts_with("NXS-") && t[4..].chars().all(|c| c.is_ascii_digit()))
                .map(str::to_owned)
                .collect();
            let stem = path.file_stem()?.to_str()?;
            Some(NewDecision {
                title: title.chars().take(200).collect(),
                why: field("Why").unwrap_or_else(|| "Why.".to_owned()),
                instead_of: field("Instead of").unwrap_or_default(),
                topics: field("Topics")
                    .map(|t| t.split(", ").map(str::to_owned).collect())
                    .unwrap_or_else(|| vec!["factory".to_owned()]),
                tickets,
                decided_by: field("Decided by"),
                date: Some(date.to_owned()),
                slug: Some(stem.get(11..)?.to_lowercase()),
                ..NewDecision::default()
            })
        })
        .collect()
}

/// NXS-680: `decisions(spaceId)` with this repository's decisions, timed. Run it with
/// `cargo test -p nexus-flow-browser --test goals_decisions -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a test"]
fn the_index_of_this_repository_s_decisions_timed() {
    let base = scratch("browser-decisions-timed");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    let mut engine = block_on(Engine::open_with(&repo, setup)).unwrap();
    let all = this_repository_s_decisions();
    let mut added = 0;
    for new in all {
        let title = new.title.clone();
        match block_on(engine.decision_add(new)) {
            Ok(_) => added += 1,
            Err(e) => println!("left out {title}: {e}"),
        }
    }
    let space = block_on(engine.listed_spaces())
        .unwrap()
        .iter()
        .find(|s| s.kind == Some(SpaceKind::Repository))
        .unwrap()
        .space;
    let mut times = Vec::new();
    let mut bytes = 0;
    for _ in 0..11 {
        let started = std::time::Instant::now();
        let index = block_on(decisions(&mut engine, space, None)).unwrap();
        times.push(started.elapsed());
        assert_eq!(index.len(), added);
        bytes = serde_json::to_vec(&index).unwrap().len();
    }
    times.sort();
    println!(
        "TIMED decisions={added} median={:?} min={:?} max={:?} json_bytes={bytes}",
        times[5], times[0], times[10]
    );
    let _ = fs::remove_dir_all(&base);
}
