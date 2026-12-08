//! NXS-186: a run that stopped after any change is carried on from the op after `last`, with the
//! fold of the ops before it rebuilt from the log, and gives the same space as a run that never
//! stopped (RFC 0008, "A second run, and a run that stopped"). The logs are generated: several
//! v1 replicas write items, edges, labels and notes concurrently, redact notes, and merge.

mod replay_run;

use std::collections::BTreeMap;

use nexus_flow_core::model::EdgeKind;
use nexus_flow_core::store::Store;
use nexus_flow_migrate::replay::flow::FlowReplay;
use nexus_flow_migrate::v1_reader::V1Op;
use nexus_flow_store::migration::replay::{self, MovedTicket, RunStart, StoredRecord};
use nexus_flow_store::opened::Opened;
use replay_run::{block_on, repository, v1_ops};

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

const KINDS: [EdgeKind; 3] = [EdgeKind::Dep, EdgeKind::Mentions, EdgeKind::Parent];

/// The ops of a log two v1 replicas wrote in `steps` steps, merging at random, in v1's order.
fn generated(seed: u64, steps: usize) -> Vec<V1Op> {
    let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let mut stores: Vec<Store> = (1..=2)
        .map(|site| {
            let mut store = Store::open_in_memory(site);
            store.set_wall_clock(&format!("2025-01-0{site}T00:00:00Z"));
            store
        })
        .collect();
    let mut items: Vec<Vec<String>> = vec![Vec::new(); 2];
    let mut notes: Vec<Vec<String>> = vec![Vec::new(); 2];
    for step in 0..steps {
        let r = rng.below(2);
        let author = format!("dev{r}");
        let store = &mut stores[r];
        store.set_wall_clock(&format!("2025-02-01T00:{:02}:{:02}Z", step / 60, step % 60));
        let known = items[r].clone();
        let pick = |rng: &mut Rng| known[rng.below(known.len())].clone();
        match rng.below(9) {
            0 if known.len() < 6 => {
                let id = format!("s{r}.{step}");
                store.create_item(&id, "bug", &format!("Title {step}"), &author);
                items[r].push(id);
            }
            _ if known.is_empty() => {
                let id = format!("s{r}.{step}");
                store.create_item(&id, "feature", &format!("Title {step}"), &author);
                items[r].push(id);
            }
            1 => {
                let id = pick(&mut rng);
                let field = ["title", "status", "priority"][rng.below(3)];
                let value = match field {
                    "status" => ["open", "in_progress", "closed"][rng.below(3)].to_owned(),
                    "priority" => format!("P{}", rng.below(5)),
                    _ => format!("{field} {step}"),
                };
                store.set_field(&id, field, Some(value), &author);
            }
            2 => {
                let (from, to) = (pick(&mut rng), pick(&mut rng));
                if from != to {
                    store.add_edge(&from, &to, KINDS[rng.below(3)], &author);
                }
            }
            3 => {
                let (from, to) = (pick(&mut rng), pick(&mut rng));
                store.remove_edge(&from, &to, KINDS[rng.below(3)], &author);
            }
            4 => {
                let id = pick(&mut rng);
                store.add_label(&id, ["rfc", "ui"][rng.below(2)], &author);
            }
            5 => {
                let id = pick(&mut rng);
                let note = store.add_note(&id, &format!("Note {step}"), &author);
                notes[r].push(note);
            }
            6 if !notes[r].is_empty() => {
                let note = notes[r][rng.below(notes[r].len())].clone();
                store.redact_note(&note, &author);
            }
            7 if rng.below(4) == 0 => {
                let id = pick(&mut rng);
                store.delete_item(&id, &author);
            }
            _ => {
                let other = 1 - r;
                let ops = stores[other].export();
                stores[r].apply(&ops);
                for id in items[other].clone() {
                    if !items[r].contains(&id) {
                        items[r].push(id);
                    }
                }
                for note in notes[other].clone() {
                    if !notes[r].contains(&note) {
                        notes[r].push(note);
                    }
                }
            }
        }
    }
    let mut all = Store::open_in_memory(99);
    for store in &stores {
        all.apply(&store.export());
    }
    v1_ops(all.export())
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

/// What the space holds after a run, with each key's tag left out: two spaces mint with tags of
/// their own.
#[derive(Debug, PartialEq, Eq)]
struct Space {
    tickets: BTreeMap<String, MovedTicket>,
    notes: BTreeMap<String, Vec<(String, String, String)>>,
    records: Vec<StoredRecord>,
    last: Option<i64>,
}

fn space(opened: &Opened, run: &str) -> Space {
    let resumed = block_on(replay::resume(opened, run)).unwrap();
    let mut tickets = block_on(replay::moved(opened, &resumed.tickets)).unwrap();
    for ticket in tickets.values_mut() {
        ticket.key = ticket.key.split_once('.').unwrap().1.to_owned();
    }
    let notes = block_on(replay::notes_by_ticket(opened, &resumed.tickets))
        .unwrap()
        .into_iter()
        .map(|(item, notes)| {
            let mut notes: Vec<_> = notes
                .into_iter()
                .map(|n| (n.body, n.created_at, n.created_by))
                .collect();
            // Notes of the same time come in the order of their object ids, which differ.
            notes.sort();
            (item, notes)
        })
        .collect();
    Space {
        tickets,
        notes,
        records: block_on(replay::records(opened, run)).unwrap(),
        last: resumed.last,
    }
}

/// Replays `ops` into a new repository without a stop.
fn uninterrupted(test: &str, ops: &[V1Op]) -> Space {
    let (opened, _) = repository(test);
    let run = start(&opened, ops.len());
    let mut replay = FlowReplay::new(&run, ops);
    for (position, op) in ops.iter().enumerate() {
        block_on(replay.replay(&opened, op, position as i64)).unwrap();
    }
    space(&opened, &run)
}

/// Replays `ops` into a new repository, stops after `stop` changes, and carries the run on with a
/// replay that knows nothing of the first one but the log and the space.
fn stopped_and_carried_on(test: &str, ops: &[V1Op], stop: usize) -> Space {
    let (opened, _) = repository(test);
    let run = start(&opened, ops.len());
    {
        let mut first = FlowReplay::new(&run, ops);
        for (position, op) in ops.iter().enumerate().take(stop) {
            block_on(first.replay(&opened, op, position as i64)).unwrap();
        }
    }
    let (mut replay, next) = block_on(FlowReplay::carry_on(&opened, &run, ops)).unwrap();
    assert_eq!(next, stop as i64, "it carries on from the op after `last`");
    for (position, op) in ops.iter().enumerate().skip(stop) {
        block_on(replay.replay(&opened, op, position as i64)).unwrap();
    }
    space(&opened, &run)
}

#[test]
fn a_run_stopped_after_any_change_and_carried_on_gives_the_same_space() {
    for seed in 1..=3u64 {
        let ops = generated(seed, 30);
        let whole = uninterrupted(&format!("carry-on-whole-{seed}"), &ops);
        assert_eq!(whole.last, Some(ops.len() as i64 - 1));
        for stop in 0..=ops.len() {
            let carried = stopped_and_carried_on(&format!("carry-on-{seed}-{stop}"), &ops, stop);
            assert_eq!(carried, whole, "seed {seed}, stopped after {stop} changes");
        }
    }
}
