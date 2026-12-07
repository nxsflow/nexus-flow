//! What the replay tests of one run share: a repository space to replay into, v1's ops in v1's
//! order, and a search of the space's local data.

#![allow(dead_code)]

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use nexus_flow_migrate::replay::flow::FlowReplay;
use nexus_flow_migrate::v1_reader::V1Op;
use nexus_flow_store::data_dir::{DataDir, Platform};
use nexus_flow_store::migration::replay::{self, Outcome, RunStart};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::{init, DeviceKeys};

pub fn block_on<F: Future>(future: F) -> F::Output {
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

/// A repository with its space, opened as the device, and the directory of its local data.
pub fn repository(test: &str) -> (Opened, PathBuf) {
    let base = std::env::temp_dir().join(format!("nxs-migrate-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("repo")).unwrap();
    let base = base.canonicalize().unwrap();
    let path: PathBuf = base.join("data");
    let data = {
        let path = path.clone();
        DataDir::resolve(Platform::Linux, move |name| {
            (name == "NXS_DATA_DIR").then(|| path.clone().into_os_string())
        })
        .unwrap()
    };
    let keys = || DeviceKeys::File(data.root().join("device.keys"));
    block_on(init(&base.join("repo"), &data, keys())).unwrap();
    let opened = block_on(opened::repository(&base.join("repo"), &data, keys())).unwrap();
    (opened, path)
}

/// The ops of v1's log, in v1's order.
pub fn v1_ops(ops: Vec<nexus_flow_core::model::Op>) -> Vec<V1Op> {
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

/// What a run moved.
pub struct Run {
    pub opened: Opened,
    pub data: PathBuf,
    pub run: String,
    pub replay: FlowReplay,
    /// Each op's outcome, by op id.
    pub outcomes: Vec<(String, Option<Outcome>)>,
}

impl Run {
    pub fn outcome(&self, op_id: &str) -> Option<Outcome> {
        self.outcomes.iter().find(|(id, _)| id == op_id).unwrap().1
    }
}

/// Replays `ops` into a new repository space.
pub fn run(test: &str, ops: &[V1Op]) -> Run {
    let (opened, data) = repository(test);
    let run = block_on(replay::start_run(
        &opened,
        RunStart {
            workspace: "stream".to_owned(),
            replica: "uuid ab".to_owned(),
            member: "0".repeat(64),
            started_at: "2026-12-01T00:00:00Z".to_owned(),
            ops: ops.len() as i64,
        },
    ))
    .unwrap();
    let mut replay = FlowReplay::new(&run, ops);
    let outcomes = ops
        .iter()
        .enumerate()
        .map(|(position, op)| {
            let outcome = block_on(replay.replay(&opened, op, position as i64)).unwrap();
            (op.op_id.clone(), outcome)
        })
        .collect();
    Run {
        opened,
        data,
        run,
        replay,
        outcomes,
    }
}

/// Whether any file under `dir` holds `needle`.
pub fn holds(dir: &Path, needle: &[u8]) -> bool {
    std::fs::read_dir(dir).unwrap().any(|entry| {
        let path = entry.unwrap().path();
        if path.is_dir() {
            holds(&path, needle)
        } else {
            let bytes = std::fs::read(&path).unwrap_or_default();
            bytes.windows(needle.len()).any(|w| w == needle)
        }
    })
}

/// `bytes` in base64url without padding, as a migration record's payload holds an op.
pub fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=chunk.len() {
            out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}
