//! NXS-185: a closed v1 item is `done` when a commit reachable from the base branch names its v1
//! id in its title, with a work link for each such commit, else `canceled` with its closing
//! comment kept (RFC 0008, "How the ops are replayed", "Closed items and their work"). The link
//! is a merged `pr` when the title ends in `(#n)` and `origin` is on GitHub, else a `branch` named
//! after the base branch; both carry the commit.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::process::Command;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use nexus_flow_core::store::Store;
use nexus_flow_migrate::closed_items;
use nexus_flow_migrate::replay::flow::FlowReplay;
use nexus_flow_migrate::v1_reader::V1Op;
use nexus_flow_store::data_dir::{DataDir, Platform};
use nexus_flow_store::migration::replay::{self, RunStart};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::{init, DeviceKeys};
use nexus_flow_store::tickets::{self, Ticket};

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

/// A repository with its space, in a git repository on `main` with one commit, `Start`, and with
/// `origin` at `origin` when one is given.
struct Repo {
    base: PathBuf,
    data: DataDir,
}

impl Repo {
    fn new(test: &str, origin: Option<&str>) -> Repo {
        let base = std::env::temp_dir().join(format!("nxs-closed-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("repo")).unwrap();
        let base = base.canonicalize().unwrap();
        let path = base.join("data");
        let data = DataDir::resolve(Platform::Linux, move |name| {
            (name == "NXS_DATA_DIR").then(|| path.clone().into_os_string())
        })
        .unwrap();
        let repo = Repo { base, data };
        block_on(init(&repo.path(), &repo.data, repo.keys())).unwrap();
        repo.git(&["init", "-q", "-b", "main"]);
        repo.commit("Start");
        if let Some(url) = origin {
            repo.git(&["remote", "add", "origin", url]);
        }
        repo
    }

    fn path(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn keys(&self) -> DeviceKeys {
        DeviceKeys::File(self.data.root().join("device.keys"))
    }

    fn opened(&self) -> Opened {
        block_on(opened::repository(&self.path(), &self.data, self.keys())).unwrap()
    }

    fn git(&self, args: &[&str]) -> String {
        git(&self.path(), args)
    }

    /// An empty commit titled `title` on the branch checked out; returns its object id.
    fn commit(&self, title: &str) -> String {
        self.git(&["commit", "-q", "--allow-empty", "-m", title]);
        self.git(&["rev-parse", "HEAD"])
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

/// Runs git in `dir`, without the machine's configuration, and returns its stdout, trimmed.
fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// The v1 log of one replica: each item created, and those in `closed` closed with a comment.
fn log(items: &[&str], closed: &[&str]) -> Vec<V1Op> {
    let mut store = Store::open_in_memory(1);
    store.set_wall_clock("2025-03-01T00:00:00Z");
    for id in items {
        store.create_item(id, "feature", &format!("Item {id}"), "dev");
    }
    for id in closed {
        store.set_field(id, "status", Some("closed".to_owned()), "dev");
        store.set_field(id, "closing_comment", Some(format!("Closed {id}")), "dev");
        store.set_field(
            id,
            "closed_at",
            Some("2025-03-02T00:00:00Z".to_owned()),
            "dev",
        );
    }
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

/// Replays `ops` into the repository of `opened`.
fn replay_all(opened: &Opened, ops: &[V1Op]) -> FlowReplay {
    let run = block_on(replay::start_run(
        opened,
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
    for (position, op) in ops.iter().enumerate() {
        block_on(replay.replay(opened, op, position as i64)).unwrap();
    }
    replay
}

/// The moved ticket of the v1 item `v1_id`, as `show` reads it.
fn shown(opened: &Opened, replay: &FlowReplay, v1_id: &str) -> Ticket {
    let moved = block_on(replay::moved(opened, replay.tickets())).unwrap();
    block_on(tickets::show(opened, &moved[v1_id].key)).unwrap()
}

#[test]
fn a_squash_title_on_github_gives_a_merged_pr_link() {
    let repo = Repo::new("pr", Some("git@github.com:acme/widgets.git"));
    let commit = repo.commit("6j6v.pzkb — fix the reader (#12)");
    let opened = repo.opened();
    let replay = replay_all(&opened, &log(&["6j6v.pzkb"], &["6j6v.pzkb"]));

    block_on(closed_items::resolve(&opened, replay.tickets())).unwrap();

    let ticket = shown(&opened, &replay, "6j6v.pzkb");
    assert_eq!(ticket.status, "closed");
    assert_eq!(ticket.resolution.as_deref(), Some("done"));
    assert_eq!(ticket.work.len(), 1, "{:?}", ticket.work);
    let link = &ticket.work[0];
    assert_eq!(link.kind, "pr");
    assert_eq!(
        link.url.as_deref(),
        Some("https://github.com/acme/widgets/pull/12")
    );
    assert_eq!(link.state.as_deref(), Some("merged"));
    assert_eq!(link.commit.as_deref(), Some(commit.as_str()));
    assert_eq!(link.on_main, Some(true));
    assert_eq!(ticket.derived.done, Some(true));
    assert_eq!(ticket.derived.on_main, Some(true));
}

#[test]
fn a_commit_without_a_pr_on_github_gives_a_branch_link_named_after_the_base() {
    let repo = Repo::new("branch", Some("https://github.com/acme/widgets.git"));
    let commit = repo.commit("6j6v.pzkb — fix the reader");
    let opened = repo.opened();
    let replay = replay_all(&opened, &log(&["6j6v.pzkb"], &["6j6v.pzkb"]));

    block_on(closed_items::resolve(&opened, replay.tickets())).unwrap();

    let ticket = shown(&opened, &replay, "6j6v.pzkb");
    assert_eq!(ticket.resolution.as_deref(), Some("done"));
    assert_eq!(ticket.work.len(), 1, "{:?}", ticket.work);
    let link = &ticket.work[0];
    assert_eq!(link.kind, "branch");
    assert_eq!(link.branch.as_deref(), Some("main"));
    assert_eq!(link.url, None);
    assert_eq!(link.commit.as_deref(), Some(commit.as_str()));
    assert_eq!(ticket.derived.on_main, Some(true));
}

#[test]
fn a_pr_title_off_github_gives_a_branch_link() {
    let repo = Repo::new(
        "off-github",
        Some("https://git.example.org/acme/widgets.git"),
    );
    repo.commit("6j6v.pzkb — fix the reader (#12)");
    let opened = repo.opened();
    let replay = replay_all(&opened, &log(&["6j6v.pzkb"], &["6j6v.pzkb"]));

    block_on(closed_items::resolve(&opened, replay.tickets())).unwrap();

    let ticket = shown(&opened, &replay, "6j6v.pzkb");
    assert_eq!(ticket.resolution.as_deref(), Some("done"));
    let kinds: Vec<&str> = ticket.work.iter().map(|l| l.kind.as_str()).collect();
    assert_eq!(kinds, ["branch"]);
}

#[test]
fn each_commit_that_names_the_v1_id_gives_a_link() {
    let repo = Repo::new("two", Some("git@github.com:acme/widgets.git"));
    repo.commit("6j6v.pzkb — first part (#12)");
    repo.commit("6j6v.pzkb: second part");
    let opened = repo.opened();
    let replay = replay_all(&opened, &log(&["6j6v.pzkb"], &["6j6v.pzkb"]));

    block_on(closed_items::resolve(&opened, replay.tickets())).unwrap();

    let ticket = shown(&opened, &replay, "6j6v.pzkb");
    let mut kinds: Vec<&str> = ticket.work.iter().map(|l| l.kind.as_str()).collect();
    kinds.sort();
    assert_eq!(kinds, ["branch", "pr"]);
}

#[test]
fn a_closed_item_no_commit_names_is_canceled_with_its_comment_kept() {
    let repo = Repo::new("canceled", Some("git@github.com:acme/widgets.git"));
    repo.commit("x6j6v.pzkb names no v1 id (#3)");
    repo.git(&["checkout", "-q", "-b", "elsewhere"]);
    repo.commit("6j6v.pzkb — on a branch not merged (#4)");
    repo.git(&["checkout", "-q", "main"]);
    let opened = repo.opened();
    let replay = replay_all(&opened, &log(&["6j6v.pzkb"], &["6j6v.pzkb"]));

    block_on(closed_items::resolve(&opened, replay.tickets())).unwrap();

    let ticket = shown(&opened, &replay, "6j6v.pzkb");
    assert_eq!(ticket.status, "closed");
    assert_eq!(ticket.resolution.as_deref(), Some("canceled"));
    assert_eq!(ticket.closing_comment.as_deref(), Some("Closed 6j6v.pzkb"));
    assert!(ticket.work.is_empty(), "{:?}", ticket.work);
    assert_eq!(ticket.derived.done, Some(false));
}

#[test]
fn an_item_that_is_not_closed_gets_no_resolution_and_no_work() {
    let repo = Repo::new("open", Some("git@github.com:acme/widgets.git"));
    repo.commit("6j6v.pzkb — named while open (#12)");
    let opened = repo.opened();
    let replay = replay_all(&opened, &log(&["6j6v.pzkb"], &[]));

    block_on(closed_items::resolve(&opened, replay.tickets())).unwrap();

    let ticket = shown(&opened, &replay, "6j6v.pzkb");
    assert_eq!(ticket.status, "open");
    assert_eq!(ticket.resolution, None);
    assert!(ticket.work.is_empty(), "{:?}", ticket.work);
}

#[test]
fn a_second_pass_writes_nothing_more() {
    let repo = Repo::new("again", Some("git@github.com:acme/widgets.git"));
    repo.commit("6j6v.pzkb — fix the reader (#12)");
    let opened = repo.opened();
    let replay = replay_all(
        &opened,
        &log(&["6j6v.pzkb", "6j6v.qqqq"], &["6j6v.pzkb", "6j6v.qqqq"]),
    );

    block_on(closed_items::resolve(&opened, replay.tickets())).unwrap();
    block_on(closed_items::resolve(&opened, replay.tickets())).unwrap();

    let done = shown(&opened, &replay, "6j6v.pzkb");
    assert_eq!(done.work.len(), 1, "{:?}", done.work);
    let canceled = shown(&opened, &replay, "6j6v.qqqq");
    assert_eq!(canceled.resolution.as_deref(), Some("canceled"));
}

#[test]
fn a_checkout_git_cannot_read_is_refused_and_nothing_is_written() {
    let repo = Repo::new("no-git", None);
    std::fs::remove_dir_all(repo.path().join(".git")).unwrap();
    let opened = repo.opened();
    let replay = replay_all(&opened, &log(&["6j6v.pzkb"], &["6j6v.pzkb"]));

    let result = block_on(closed_items::resolve(&opened, replay.tickets()));

    assert!(
        matches!(result, Err(closed_items::ClosedError::NoGit)),
        "{result:?}"
    );
    let ticket = shown(&opened, &replay, "6j6v.pzkb");
    assert_eq!(ticket.resolution, None);
}
