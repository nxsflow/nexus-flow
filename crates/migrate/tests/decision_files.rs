//! NXS-184: the move reads a repository's `factory/decisions/` from the commit the base branch
//! points at and writes each file as one decision, older first, by RFC 0003's mapping
//! ("Migration"), with a migration record of `source` `file` that names its path and git blob
//! (RFC 0008, "The decision files"). A second run moves only the files without a record, and a
//! `Supersedes:` line that names a file the folder does not hold keeps its text in the body and is
//! reported as `unresolved_supersedes`.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::process::Command;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use nexus_flow_migrate::decision_files::{self, UnresolvedSupersedes};
use nexus_flow_store::data_dir::{DataDir, Platform};
use nexus_flow_store::decisions::{self, Decision, DecisionFilter};
use nexus_flow_store::migration::replay::{self, RunStart};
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

const DIR: &str = "factory/decisions";

/// A repository with its space, in a git repository on `main` with one commit, `Start`.
struct Repo {
    base: PathBuf,
    data: DataDir,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base =
            std::env::temp_dir().join(format!("nxs-decision-files-{test}-{}", std::process::id()));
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
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "--allow-empty", "-m", "Start"]);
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

    /// Writes each `(name, text)` into the decision folder and commits them on the branch checked
    /// out.
    fn commit_files(&self, files: &[(&str, &str)]) {
        let dir = self.path().join(DIR);
        std::fs::create_dir_all(&dir).unwrap();
        for (name, text) in files {
            std::fs::write(dir.join(name), text).unwrap();
        }
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", "Decisions"]);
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

/// Starts a run in the repository of `opened` and returns its object id.
fn run(opened: &Opened) -> String {
    block_on(replay::start_run(
        opened,
        RunStart {
            workspace: "stream".to_owned(),
            replica: "uuid ab".to_owned(),
            member: "0".repeat(64),
            started_at: "2026-12-03T00:00:00Z".to_owned(),
            ops: 0,
        },
    ))
    .unwrap()
}

/// Every decision of the repository space, in full, oldest first.
fn all(opened: &Opened) -> Vec<Decision> {
    block_on(decisions::list_full(opened, &DecisionFilter::default())).unwrap()
}

/// A decision file with the four required fields and `extra` lines after them.
fn file(date: &str, ticket: &str, title: &str, extra: &str) -> String {
    format!(
        "# {date} · {ticket} · {title}\n\n- Decided by: pm\n- Why: a reason\n- Instead of: another way\n- Topics: factory, git\n{extra}"
    )
}

const A: &str = "2026-11-10-NEX-1-the-first-call.md";
const B: &str = "2026-11-11-NEX-2-the-second-call.md";
const C: &str = "2026-11-12-NEX-3-the-third-call.md";

#[test]
fn a_file_only_on_an_unmerged_branch_is_not_moved() {
    let repo = Repo::new("unmerged");
    repo.commit_files(&[(A, &file("2026-11-10", "NEX-1", "The first call", ""))]);
    repo.git(&["checkout", "-q", "-b", "feature"]);
    repo.commit_files(&[(B, &file("2026-11-11", "NEX-2", "The second call", ""))]);
    let opened = repo.opened();
    let run = run(&opened);

    let moved = block_on(decision_files::move_files(&opened, &run, 0)).unwrap();

    assert_eq!(moved.files, vec![format!("{DIR}/{A}")]);
    let handles: Vec<String> = all(&opened).into_iter().map(|d| d.handle).collect();
    assert_eq!(handles, vec!["2026-11-10-NEX-1-the-first-call"]);
}

#[test]
fn a_second_run_moves_only_files_without_a_record() {
    let repo = Repo::new("second");
    repo.commit_files(&[(A, &file("2026-11-10", "NEX-1", "The first call", ""))]);
    let opened = repo.opened();
    let first = run(&opened);
    block_on(decision_files::move_files(&opened, &first, 0)).unwrap();
    repo.commit_files(&[(B, &file("2026-11-11", "NEX-2", "The second call", ""))]);
    let second = run(&opened);

    let moved = block_on(decision_files::move_files(&opened, &second, 0)).unwrap();

    assert_eq!(moved.files, vec![format!("{DIR}/{B}")]);
    let handles: Vec<String> = all(&opened).into_iter().map(|d| d.handle).collect();
    assert_eq!(
        handles,
        vec![
            "2026-11-10-NEX-1-the-first-call",
            "2026-11-11-NEX-2-the-second-call"
        ]
    );
    let records = block_on(replay::records(&opened, &second)).unwrap();
    assert_eq!(records.len(), 1);
    let blob = repo.git(&["rev-parse", &format!("main:{DIR}/{B}")]);
    assert_eq!(records[0].origin, format!("{DIR}/{B}"));
    assert_eq!(records[0].item, format!("{DIR}/{B}"));
    assert_eq!(records[0].kind, format!("decision-file:{blob}"));
}

#[test]
fn a_file_maps_to_a_decision_by_rfc_0003() {
    let repo = Repo::new("mapping");
    let text = "# 2026-11-10 · NEX-6 to NEX-8, NEX-12 · Ranges name every ticket\n\n\
                - Decided by: Carsten\n\
                - Why: a reason\n\
                - Note: kept as written\n\
                - Instead of: another way\n\
                - Topics: tickets, decisions\n\
                \n\
                The record.\n\nMore text.\n";
    repo.commit_files(&[("2026-11-10-NEX-6-ranges-name-every-ticket.md", text)]);
    let opened = repo.opened();
    let run = run(&opened);

    block_on(decision_files::move_files(&opened, &run, 0)).unwrap();

    let decision = all(&opened).remove(0);
    assert_eq!(decision.handle, "2026-11-10-NEX-6-ranges-name-every-ticket");
    assert_eq!(decision.date, "2026-11-10");
    assert_eq!(decision.tickets, "NEX-6 to NEX-8, NEX-12");
    assert_eq!(decision.title, "Ranges name every ticket");
    assert_eq!(decision.decided_by, "Carsten");
    assert_eq!(decision.why, "a reason");
    assert_eq!(decision.instead_of, "another way");
    assert_eq!(decision.topics, vec!["decisions", "tickets"]);
    assert_eq!(
        decision.body,
        "- Note: kept as written\n\nThe record.\n\nMore text."
    );
    let labels: Vec<&str> = decision.subjects.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(labels, vec!["NEX-6", "NEX-7", "NEX-8", "NEX-12"]);
    assert_eq!(decision.pr, None);
}

#[test]
fn a_supersession_links_the_older_decision_in_this_run_or_an_earlier_one() {
    let repo = Repo::new("supersedes");
    // The later file sorts first by name, but its decision supersedes the other: the move
    // writes the older one first.
    let older = "2026-11-10-NEX-9-zz-the-older-call.md";
    let newer = "2026-11-10-NEX-9-aa-the-newer-call.md";
    repo.commit_files(&[
        (older, &file("2026-11-10", "NEX-9", "Zz the older call", "")),
        (
            newer,
            &file(
                "2026-11-10",
                "NEX-9",
                "Aa the newer call",
                &format!("- Supersedes: {older}\n"),
            ),
        ),
    ]);
    let opened = repo.opened();
    let first = run(&opened);
    let moved = block_on(decision_files::move_files(&opened, &first, 0)).unwrap();
    assert_eq!(
        moved.files,
        vec![format!("{DIR}/{older}"), format!("{DIR}/{newer}")]
    );
    repo.commit_files(&[(
        C,
        &file(
            "2026-11-12",
            "NEX-3",
            "The third call",
            &format!("- Supersedes: {newer}\n"),
        ),
    )]);
    let second = run(&opened);
    let moved = block_on(decision_files::move_files(&opened, &second, 0)).unwrap();
    assert!(moved.unresolved.is_empty());

    let all = all(&opened);
    let by = |handle: &str| all.iter().find(|d| d.handle == handle).unwrap();
    let supersedes = |handle: &str| -> Vec<String> {
        by(handle)
            .supersedes
            .iter()
            .map(|l| l.handle.clone())
            .collect()
    };
    assert_eq!(
        supersedes("2026-11-10-NEX-9-aa-the-newer-call"),
        vec!["2026-11-10-NEX-9-zz-the-older-call"]
    );
    assert_eq!(
        supersedes("2026-11-12-NEX-3-the-third-call"),
        vec!["2026-11-10-NEX-9-aa-the-newer-call"]
    );
    assert!(!by("2026-11-10-NEX-9-zz-the-older-call").in_force);
    assert!(by("2026-11-12-NEX-3-the-third-call").in_force);
    assert!(!by("2026-11-12-NEX-3-the-third-call")
        .body
        .contains("Supersedes"));
}

#[test]
fn a_supersedes_naming_a_file_the_folder_does_not_hold_stays_in_the_body_and_is_reported() {
    let repo = Repo::new("unresolved");
    let line = "- Supersedes: 2026-11-01-NEX-0-gone.md";
    repo.commit_files(&[(
        A,
        &file(
            "2026-11-10",
            "NEX-1",
            "The first call",
            &format!("{line}\n"),
        ),
    )]);
    let opened = repo.opened();
    let run = run(&opened);

    let moved = block_on(decision_files::move_files(&opened, &run, 0)).unwrap();

    assert_eq!(
        moved.unresolved,
        vec![UnresolvedSupersedes {
            decision: "2026-11-10-NEX-1-the-first-call".to_owned(),
            names: "2026-11-01-NEX-0-gone.md".to_owned(),
        }]
    );
    let decision = all(&opened).remove(0);
    assert_eq!(decision.body, line);
    assert!(decision.supersedes.is_empty());
}

#[test]
fn every_file_of_this_repository_round_trips_to_its_heading() {
    let repo = Repo::new("this-repository");
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(DIR);
    let mut files: Vec<(String, String)> = std::fs::read_dir(&source)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let name = entry.file_name().to_string_lossy().into_owned();
            (name, std::fs::read_to_string(entry.path()).unwrap())
        })
        .collect();
    files.sort();
    let borrowed: Vec<(&str, &str)> = files
        .iter()
        .map(|(n, t)| (n.as_str(), t.as_str()))
        .collect();
    repo.commit_files(&borrowed);
    let opened = repo.opened();
    let run = run(&opened);

    let moved = block_on(decision_files::move_files(&opened, &run, 0)).unwrap();

    assert_eq!(moved.files.len(), files.len());
    let all = all(&opened);
    assert_eq!(all.len(), files.len());
    for (name, text) in &files {
        let handle = name.strip_suffix(".md").unwrap();
        let decision = all.iter().find(|d| d.handle == handle).unwrap();
        let heading = format!(
            "# {} · {} · {}",
            decision.date, decision.tickets, decision.title
        );
        assert_eq!(heading, text.lines().next().unwrap(), "{name}");
    }
}
