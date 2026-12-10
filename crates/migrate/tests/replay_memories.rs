//! NXS-183: the move replays v1's memory ops as changes that write only their migration records,
//! then writes one decision per memory that is not forgotten, oldest memory first, by NEX-21's
//! mapping (RFC 0008, "Memories"; RFC 0003, "Migration"). A forgotten memory becomes no decision,
//! and is reported as `forgotten_memory`.

use std::collections::BTreeMap;
use std::future::Future;
use std::path::PathBuf;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use nexus_flow_core::store::Store;
use nexus_flow_migrate::replay::flow::FlowReplay;
use nexus_flow_migrate::replay::memories::{title, topic, ForgottenMemory, MemoryReplay, Moved};
use nexus_flow_migrate::v1_reader::V1Op;
use nexus_flow_store::data_dir::{DataDir, Platform};
use nexus_flow_store::decisions::{self, Decision, DecisionFilter};
use nexus_flow_store::migration::replay::{self, Outcome, RunStart};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::{init, DeviceKeys};
use nexus_memory::model::Scope;
use nexus_memory::store::MemoryStore;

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

/// A repository with its space, opened as the device.
fn repository(test: &str) -> Opened {
    let base = std::env::temp_dir().join(format!("nxs-migrate-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("repo")).unwrap();
    let base = base.canonicalize().unwrap();
    let path: PathBuf = base.join("data");
    let data = DataDir::resolve(Platform::Linux, move |name| {
        (name == "NXS_DATA_DIR").then(|| path.clone().into_os_string())
    })
    .unwrap();
    let keys = || DeviceKeys::File(data.root().join("device.keys"));
    block_on(init(&base.join("repo"), &data, keys())).unwrap();
    block_on(opened::repository(&base.join("repo"), &data, keys())).unwrap()
}

/// The ops of v1's log, in v1's order.
fn v1_ops(ops: Vec<nexus_flow_core::model::Op>) -> Vec<V1Op> {
    let mut ops: Vec<V1Op> = ops
        .into_iter()
        .map(|op| V1Op {
            op_id: op.op_id,
            lamport: op.lamport,
            site: op.site,
            domain: op.domain,
            target_kind: op.target_kind,
            target_id: op.target_id,
            field: op.field,
            op_type: op.op_type,
            value: op.value,
            author: Some(op.author),
            wall_clock: Some(op.wall_clock),
            key_id: op.key_id,
            sig: op.sig,
            provenance: "own".to_owned(),
        })
        .collect();
    ops.sort_by(|a, b| (a.lamport, a.site, &a.op_id).cmp(&(b.lamport, b.site, &b.op_id)));
    ops
}

/// What a run moved: the flow ops of `flow`, then the memory ops of `memory`.
struct Run {
    opened: Opened,
    run: String,
    moved: Moved,
    /// The keys of the moved tickets, by v1 id.
    keys: BTreeMap<String, String>,
    /// Each memory op's outcome, in order.
    outcomes: Vec<Option<Outcome>>,
    memory_ops: usize,
}

fn run(test: &str, flow: Option<&Store>, memory: &MemoryStore) -> Run {
    let opened = repository(test);
    let flow_ops = flow.map(|s| v1_ops(s.export())).unwrap_or_default();
    let memory_ops = v1_ops(memory.export());
    let run = block_on(replay::start_run(
        &opened,
        RunStart {
            workspace: "stream".to_owned(),
            replica: "uuid ab".to_owned(),
            member: "0".repeat(64),
            started_at: "2026-12-01T00:00:00Z".to_owned(),
            ops: (flow_ops.len() + memory_ops.len()) as i64,
        },
    ))
    .unwrap();
    let mut tickets = FlowReplay::new(&run, &flow_ops);
    let mut memories = MemoryReplay::new(&run);
    let mut position = 0;
    for op in &flow_ops {
        block_on(tickets.replay(&opened, op, position)).unwrap();
        position += 1;
    }
    let mut outcomes = Vec::new();
    for op in &memory_ops {
        outcomes.push(block_on(memories.replay(&opened, op, position)).unwrap());
        position += 1;
    }
    let moved = block_on(memories.finish(&opened, tickets.tickets())).unwrap();
    let keys = block_on(replay::moved(&opened, tickets.tickets()))
        .unwrap()
        .into_iter()
        .map(|(v1_id, ticket)| (v1_id, ticket.key))
        .collect();
    Run {
        opened,
        run,
        moved,
        keys,
        outcomes,
        memory_ops: memory_ops.len(),
    }
}

fn all_decisions(opened: &Opened) -> Vec<Decision> {
    block_on(decisions::list_full(opened, &DecisionFilter::default())).unwrap()
}

fn memory(day: &str) -> MemoryStore {
    let mut store = MemoryStore::open_in_memory(1);
    store.set_wall_clock(&format!("{day}T10:00:00Z"));
    store
}

#[test]
fn a_memory_without_introduction_takes_its_first_body_line_cut_to_200_characters() {
    let long_line = format!("{} tail-of-the-line", "word ".repeat(39));
    assert!(long_line.chars().count() > 200);
    let mut m = memory("2025-03-04");
    m.remember("long", &format!("{long_line}\nsecond line"), "ana");
    m.remember("short", "Use JWT for auth\n\nbecause sessions leak.", "ana");
    m.set_introduction("written", "Written line", "ana");
    m.remember("written", "body of written", "ana");
    let run = run("memories-title", None, &m);
    let titles: Vec<(String, String)> = all_decisions(&run.opened)
        .into_iter()
        .map(|d| (d.topics[0].clone(), d.title))
        .collect();
    let title = |topic: &str| {
        titles
            .iter()
            .find(|(t, _)| t == topic)
            .map(|(_, title)| title.clone())
            .unwrap_or_else(|| panic!("no decision for {topic}: {titles:?}"))
    };
    let long = title("long");
    assert!(long.chars().count() <= 200, "{long}");
    assert_eq!(
        long,
        "word ".repeat(39).trim_end(),
        "cut on a word boundary"
    );
    assert_eq!(title("short"), "Use JWT for auth");
    assert_eq!(title("written"), "Written line");
}

#[test]
fn a_memory_becomes_a_decision_by_nex_21s_mapping() {
    let mut flow = Store::open_in_memory(2);
    flow.set_wall_clock("2025-01-01T00:00:00Z");
    flow.create_item("ab.moved", "bug", "Crash", "ana");
    let mut m = memory("2025-03-04");
    m.remember("Auth.Tokens_v2", "Tokens expire after an hour.", "ana");
    m.set_category("Auth.Tokens_v2", "arch_rules", "bo");
    m.set_refs(
        "Auth.Tokens_v2",
        &["ab.gone".to_owned(), "ab.moved".to_owned()],
        "bo",
    );
    m.set_scope("Auth.Tokens_v2", Scope::Global, "bo");
    m.remember("plain", "Plain memory.", "ana");
    m.set_category("plain", "unsorted", "ana");
    let run = run("memories-mapping", Some(&flow), &m);
    let found = all_decisions(&run.opened);
    let tokens = found
        .iter()
        .find(|d| d.topics.contains(&"auth-tokens-v2".to_owned()))
        .expect("the memory's key is a topic");
    assert_eq!(tokens.title, "Tokens expire after an hour.");
    assert_eq!(tokens.body, "Tokens expire after an hour.");
    assert_eq!(tokens.date, "2025-03-04");
    assert_eq!(tokens.decided_by, "ana");
    assert_eq!(tokens.tickets, "no ticket");
    assert_eq!(tokens.why, "carried over from memory");
    assert_eq!(tokens.instead_of, "carried over from memory");
    assert_eq!(tokens.handle, "2025-03-04-no-ticket-auth-tokens-v2");
    assert_eq!(tokens.topics, ["arch-rules", "auth-tokens-v2"]);
    let about = |label: &str| -> Vec<String> {
        let filter = DecisionFilter {
            ticket: Some(label.to_owned()),
            ..DecisionFilter::default()
        };
        block_on(decisions::list_full(&run.opened, &filter))
            .unwrap()
            .into_iter()
            .map(|d| d.handle)
            .collect()
    };
    assert_eq!(
        about("ab.gone"),
        std::slice::from_ref(&tokens.handle),
        "an item that did not move is named by its v1 id"
    );
    assert_eq!(
        about(&run.keys["ab.moved"]),
        std::slice::from_ref(&tokens.handle),
        "a moved item is named by its ticket's key"
    );
    let plain = found
        .iter()
        .find(|d| d.topics.contains(&"plain".to_owned()))
        .expect("a second memory");
    assert_eq!(plain.topics, ["plain"], "the default category is no topic");
    assert_eq!(run.moved.decisions, ["Auth.Tokens_v2", "plain"]);
}

#[test]
fn memories_are_written_oldest_first_and_every_memory_op_writes_its_record_alone() {
    let mut m = memory("2025-03-04");
    m.remember("zeta", "First written.", "ana");
    m.remember("alpha", "Second written.", "ana");
    m.remember("zeta", "First written, reworded.", "ana");
    m.mark_migration("judged", "ana");
    let run = run("memories-order", None, &m);
    assert_eq!(run.moved.decisions, ["zeta", "alpha"]);
    let records = block_on(replay::records(&run.opened, &run.run)).unwrap();
    assert_eq!(records.len(), run.memory_ops, "one record per memory op");
    assert_eq!(records[0].item, "zeta");
    assert_eq!(records[0].kind, "fact/fact/set/body");
    assert_eq!(
        run.outcomes.last().unwrap(),
        &Some(Outcome::NoEffect),
        "v1's own mark folds into no memory"
    );
    let zeta = all_decisions(&run.opened)
        .into_iter()
        .find(|d| d.topics == ["zeta"])
        .unwrap();
    assert_eq!(zeta.body, "First written, reworded.");
}

#[test]
fn a_forgotten_then_restored_memory_becomes_a_decision_and_a_forgotten_one_is_reported() {
    let mut m = memory("2025-03-04");
    m.set_introduction("dropped", "We ship on Fridays", "ana");
    m.remember("dropped", "Ship on Fridays.", "ana");
    m.remember("restored", "Review every PR.", "ana");
    m.set_wall_clock("2025-03-05T09:00:00Z");
    m.forget("dropped", "bo");
    m.forget("restored", "bo");
    m.set_wall_clock("2025-03-06T09:00:00Z");
    m.remember("restored", "Review every PR, twice.", "cy");
    let run = run("memories-forgotten", None, &m);
    assert_eq!(run.moved.decisions, ["restored"]);
    let found = all_decisions(&run.opened);
    assert_eq!(found.len(), 1, "a forgotten memory is no decision");
    assert_eq!(found[0].body, "Review every PR, twice.");
    assert_eq!(found[0].date, "2025-03-06");
    assert_eq!(found[0].decided_by, "cy");
    assert_eq!(
        run.moved.forgotten,
        [ForgottenMemory {
            key: "dropped".to_owned(),
            introduction: Some("We ship on Fridays".to_owned()),
            body: "Ship on Fridays.".to_owned(),
            forgotten_at: "2025-03-05T09:00:00Z".to_owned(),
        }]
    );
    let records = block_on(replay::records(&run.opened, &run.run)).unwrap();
    assert_eq!(
        records.iter().filter(|r| r.item == "dropped").count(),
        3,
        "a forgotten memory's ops keep their records"
    );
}

#[test]
fn a_title_is_one_line_of_at_most_200_characters_and_a_topic_a_lowercase_tag() {
    let word = "x".repeat(250);
    assert_eq!(
        title(None, &word, "k"),
        "x".repeat(200),
        "a first word longer than 200 is cut inside it"
    );
    assert_eq!(
        title(Some("  "), "\n\n  body line  \nmore", "k"),
        "body line"
    );
    assert_eq!(title(Some("one\ntwo"), "body", "k"), "one");
    assert_eq!(title(None, "", "the-key"), "the-key");
    let umlauts = format!("{} ä", "ü".repeat(199));
    assert_eq!(
        title(None, &umlauts, "k"),
        "ü".repeat(199),
        "counted in characters"
    );
    assert_eq!(topic("f-0a1B2c"), Some("f-0a1b2c".to_owned()));
    assert_eq!(
        topic("Auth  Tokens__v2!"),
        Some("auth-tokens-v2".to_owned())
    );
    assert_eq!(topic("::"), None);
}
