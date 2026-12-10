//! NXS-181: the move replays v1's item, edge and label ops as one change per op, and after the
//! last op the repository space holds what v1's fold holds (RFC 0008, "How the ops are
//! replayed"). The logs are generated: several v1 replicas write concurrently, add and remove
//! edges and labels, and merge at random points, as `nxf-relay` merged them.

use std::collections::BTreeSet;
use std::future::Future;
use std::path::PathBuf;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use nexus_flow_core::model::EdgeKind;
use nexus_flow_core::store::Store;
use nexus_flow_migrate::replay::flow::FlowReplay;
use nexus_flow_migrate::replay::fold::{Fold, ItemState, Value};
use nexus_flow_migrate::v1_reader::V1Op;
use nexus_flow_store::data_dir::{DataDir, Platform};
use nexus_flow_store::migration::replay::{self, Field, MovedTicket, Outcome, RunStart};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::{init, DeviceKeys};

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

/// A pseudo-random sequence, so that a failing seed can be run again.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

const KINDS: [EdgeKind; 4] = [
    EdgeKind::Dep,
    EdgeKind::ContributesTo,
    EdgeKind::Mentions,
    EdgeKind::Parent,
];

/// The ops of a log that `replicas` v1 replicas wrote in `steps` steps, merging at random, in
/// v1's order.
fn generated(seed: u64, replicas: usize, steps: usize) -> Vec<V1Op> {
    let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let mut stores: Vec<Store> = (1..=replicas as i64)
        .map(|site| {
            let mut store = Store::open_in_memory(site);
            store.set_wall_clock(&format!("2025-01-0{site}T00:00:00Z"));
            store
        })
        .collect();
    let mut items: Vec<Vec<String>> = vec![Vec::new(); replicas];
    for step in 0..steps {
        let r = rng.below(replicas);
        let author = format!("dev{r}");
        let store = &mut stores[r];
        store.set_wall_clock(&format!("2025-02-01T00:{:02}:{:02}Z", step / 60, step % 60));
        let known = &items[r];
        let pick = |rng: &mut Rng| known[rng.below(known.len())].clone();
        match rng.below(10) {
            0 | 1 if known.len() < 8 || rng.below(4) == 0 => {
                let id = format!("s{r}.{step}");
                let ty = ["bug", "feature", "epic", "chore"][rng.below(4)];
                store.create_item(&id, ty, &format!("Title {step}"), &author);
                items[r].push(id);
            }
            _ if known.is_empty() => {}
            2 => {
                let id = pick(&mut rng);
                let field =
                    ["title", "status", "priority", "assignee", "description"][rng.below(5)];
                let value = match field {
                    "status" => ["open", "in_progress", "closed"][rng.below(3)].to_owned(),
                    "priority" => format!("P{}", rng.below(5)),
                    _ => format!("{field} {step}"),
                };
                store.set_field(&id, field, Some(value), &author);
            }
            3 | 4 => {
                let (from, to) = (pick(&mut rng), pick(&mut rng));
                if from != to {
                    store.add_edge(&from, &to, KINDS[rng.below(4)], &author);
                }
            }
            5 => {
                let (from, to) = (pick(&mut rng), pick(&mut rng));
                store.remove_edge(&from, &to, KINDS[rng.below(4)], &author);
            }
            6 => {
                let id = pick(&mut rng);
                store.add_label(&id, ["rfc", "ui", "bug"][rng.below(3)], &author);
            }
            7 => {
                let id = pick(&mut rng);
                store.remove_label(&id, ["rfc", "ui", "bug"][rng.below(3)], &author);
            }
            8 if rng.below(5) == 0 => {
                let id = pick(&mut rng);
                store.delete_item(&id, &author);
            }
            _ => {
                let other = rng.below(replicas);
                if other != r {
                    let ops = stores[other].export();
                    stores[r].apply(&ops);
                    let seen = items[other].clone();
                    for id in seen {
                        if !items[r].contains(&id) {
                            items[r].push(id);
                        }
                    }
                }
            }
        }
    }
    let mut all = Store::open_in_memory(99);
    for store in &stores {
        all.apply(&store.export());
    }
    let mut ops: Vec<V1Op> = all
        .export()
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

fn start(opened: &Opened, ops: usize) -> String {
    block_on(replay::start_run(
        opened,
        RunStart {
            workspace: "stream".to_owned(),
            replica: "uuid ab".to_owned(),
            member: "0".repeat(64),
            started_at: "2026-12-01T00:00:00Z".to_owned(),
            ops: ops as i64,
        },
    ))
    .unwrap()
}

/// Replays `ops` into the repository of `opened`, and returns the replay and each op's outcome.
fn replay_all(opened: &Opened, ops: &[V1Op]) -> (FlowReplay, Vec<Option<Outcome>>) {
    let run = start(opened, ops.len());
    let mut replay = FlowReplay::new(&run, ops);
    let outcomes = ops
        .iter()
        .enumerate()
        .map(|(position, op)| block_on(replay.replay(opened, op, position as i64)).unwrap())
        .collect();
    (replay, outcomes)
}

/// What v1's fold holds for an item, as the space can hold it: links only to items v1 holds.
fn expected(fold: &Fold, id: &str) -> ItemState {
    let items: BTreeSet<String> = fold.items().into_iter().collect();
    let mut state = fold.state(id).unwrap();
    let keep = |set: &mut BTreeSet<String>| set.retain(|to| items.contains(to));
    keep(&mut state.depends_on);
    keep(&mut state.contributes_to);
    keep(&mut state.mentions);
    state.parent = state.parent.filter(|p| items.contains(p));
    state
}

/// What the space holds for a moved ticket, in the fold's terms.
fn space_state(ticket: &MovedTicket) -> ItemState {
    let mut state = ItemState::default();
    for (name, value) in &ticket.fields {
        let name: &'static str = Box::leak(name.clone().into_boxed_str());
        let value = match value {
            Field::Text(t) => Value::Text(t.clone()),
            Field::Int(n) => Value::Int(*n),
        };
        state.fields.insert(name, value);
    }
    state.parent = ticket.parent.clone();
    state.depends_on = ticket.depends_on.clone();
    state.contributes_to = ticket.contributes_to.clone();
    state.mentions = ticket.mentions.clone();
    state.labels = ticket.labels.clone();
    state.deleted = ticket.deleted;
    state
}

#[test]
fn on_generated_logs_the_space_equals_v1s_fold() {
    for seed in 1..=12u64 {
        let ops = generated(seed, 3, 120);
        let opened = repository(&format!("replay-property-{seed}"));
        let (replay, outcomes) = replay_all(&opened, &ops);
        let mut fold = Fold::new();
        for op in &ops {
            fold.step(op).unwrap();
        }
        let space = block_on(replay::moved(&opened, replay.tickets())).unwrap();
        let items = fold.items();
        assert_eq!(
            space.keys().cloned().collect::<Vec<_>>(),
            items,
            "seed {seed}: one ticket per v1 item"
        );
        for id in &items {
            assert_eq!(
                space_state(&space[id]),
                expected(&fold, id),
                "seed {seed}: the ticket of {id}"
            );
        }
        assert!(
            outcomes.iter().all(Option::is_some),
            "seed {seed}: every generated op is an item, edge or label op"
        );
    }
}

#[test]
fn an_op_with_no_effect_still_writes_its_record() {
    let mut a = Store::open_in_memory(1);
    a.set_wall_clock("2025-01-01T00:00:00Z");
    a.create_item("ab.1", "bug", "Crash", "ana");
    a.add_label("ab.1", "rfc", "ana");
    a.add_label("ab.1", "rfc", "ana");
    let ops: Vec<V1Op> = generated_from(&a);
    let opened = repository("replay-no-effect");
    let (replay, outcomes) = replay_all(&opened, &ops);
    assert_eq!(outcomes.last().unwrap(), &Some(Outcome::NoEffect));
    let records = block_on(replay::records(&opened, replay.run())).unwrap();
    assert_eq!(records.len(), ops.len(), "one record per op");
    assert_eq!(records.last().unwrap().outcome, Outcome::NoEffect);
}

#[test]
fn the_oldest_item_gets_the_first_key_of_the_writers_tag() {
    let mut a = Store::open_in_memory(1);
    a.set_wall_clock("2025-01-01T00:00:00Z");
    a.create_item("ab.zz", "bug", "Oldest", "ana");
    a.create_item("ab.aa", "bug", "Second", "ana");
    a.create_item("ab.mm", "bug", "Third", "ana");
    let ops = generated_from(&a);
    let opened = repository("replay-oldest-key");
    let (replay, _) = replay_all(&opened, &ops);
    let space = block_on(replay::moved(&opened, replay.tickets())).unwrap();
    let key = |id: &str| space[id].key.clone();
    let tag = key("ab.zz").split('.').next().unwrap().to_owned();
    assert_eq!(key("ab.zz"), format!("{tag}.1"));
    assert_eq!(key("ab.aa"), format!("{tag}.2"));
    assert_eq!(key("ab.mm"), format!("{tag}.3"));
}

/// The ops one v1 store wrote, in v1's order.
fn generated_from(store: &Store) -> Vec<V1Op> {
    let mut ops: Vec<V1Op> = store
        .export()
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
