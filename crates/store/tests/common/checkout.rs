//! A checkout with its own local git, for the tests of "on main" (RFC 0002, "Derived state"): a
//! repository space created in `repo/`, a git repository there on the base branch `main` with no
//! remote, and the git commands the tests build its history with. Every git call ignores the
//! machine's git configuration.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::init;
use nexus_flow_store::tickets::{self, NewTicket, NewWork, Ticket};
use nocentraldb::{ObjectId, Value};

use super::{block_on, data_dir, keys, scratch};

pub struct Checkout {
    pub base: PathBuf,
    pub data: DataDir,
    pub space: SpaceId,
}

impl Checkout {
    /// A repository space in `repo/`, which is a git repository on `main` with no remote and one
    /// commit, `Start`.
    pub fn new(test: &str) -> Checkout {
        let base = scratch(test);
        let data = data_dir(&base.join("data"));
        let report = block_on(init(&base.join("repo"), &data, keys(&data))).unwrap();
        let checkout = Checkout {
            space: report.space.parse().unwrap(),
            base,
            data,
        };
        checkout.git(&["init", "-q", "-b", "main"]);
        checkout.commit("Start");
        checkout
    }

    pub fn repo(&self) -> PathBuf {
        self.base.join("repo")
    }

    /// The repository's spaces, with the checkout `repo/`.
    pub fn opened(&self) -> Opened {
        block_on(opened::repository(
            &self.repo(),
            &self.data,
            keys(&self.data),
        ))
        .unwrap()
    }

    /// The repository space opened by id, without a checkout.
    pub fn without_checkout(&self) -> Opened {
        block_on(opened::space(
            self.space,
            None,
            &self.data,
            keys(&self.data),
        ))
        .unwrap()
    }

    /// Runs git in `repo/` and returns its stdout, trimmed; panics when git fails.
    pub fn git(&self, args: &[&str]) -> String {
        git(&self.repo(), args)
    }

    /// An empty commit titled `title` on the branch checked out; returns its object id.
    pub fn commit(&self, title: &str) -> String {
        self.git(&["commit", "-q", "--allow-empty", "-m", title]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// A ticket with `title`, created through `opened`.
    pub fn ticket(&self, opened: &Opened, title: &str) -> Ticket {
        block_on(tickets::create(
            opened,
            NewTicket {
                kind: "feature".to_owned(),
                title: title.to_owned(),
                description: "Why it exists".to_owned(),
                ..NewTicket::default()
            },
        ))
        .unwrap()
    }

    /// Closes the ticket `id` as `resolution`, as `nxs ticket close` will (NEX-113).
    pub fn close(&self, opened: &Opened, id: &str, resolution: &str) {
        let id: ObjectId = id.parse().unwrap();
        block_on(opened.write(&self.space, |w| {
            w.update(
                "ticketsTicket",
                id,
                [
                    ("status", Value::from("closed")),
                    ("resolution", Value::from(resolution)),
                    ("closedAt", Value::from("2026-11-28T09:00:00Z")),
                ],
            )?;
            Ok(())
        }))
        .unwrap();
    }

    /// A ticket with `title`, closed as done.
    pub fn done(&self, opened: &Opened, title: &str) -> Ticket {
        let ticket = self.ticket(opened, title);
        self.close(opened, &ticket.id, "done");
        ticket
    }

    /// Links `work` to the ticket `key`.
    pub fn link(&self, opened: &Opened, key: &str, work: NewWork) -> Ticket {
        block_on(tickets::work(opened, key, work)).unwrap()
    }

    /// A ticket with `title` that depends on each of `deps`, created through `opened`.
    pub fn dependent(&self, opened: &Opened, title: &str, deps: &[&Ticket]) -> Ticket {
        block_on(tickets::create(
            opened,
            NewTicket {
                kind: "feature".to_owned(),
                title: title.to_owned(),
                description: "Why it exists".to_owned(),
                depends_on: deps.iter().map(|t| t.key.clone()).collect(),
                ..NewTicket::default()
            },
        ))
        .unwrap()
    }

    /// Adds `on` to the dependencies of the ticket `id`, as `nxs ticket update --add-dep` will
    /// (NEX-112).
    pub fn add_dep(&self, opened: &Opened, id: &str, on: &str) {
        let id: ObjectId = id.parse().unwrap();
        let on: ObjectId = on.parse().unwrap();
        block_on(opened.write(&self.space, |w| {
            w.update("ticketsTicket", id, [("dependsOn", Value::add([on]))])?;
            Ok(())
        }))
        .unwrap();
    }

    /// Writes `value` to the field `field` of the ticket `id`, as a command that sets it will.
    pub fn set(&self, opened: &Opened, id: &str, field: &str, value: &str) {
        let id: ObjectId = id.parse().unwrap();
        block_on(opened.write(&self.space, |w| {
            w.update("ticketsTicket", id, [(field, Value::from(value))])?;
            Ok(())
        }))
        .unwrap();
    }

    /// Deletes the ticket `id`.
    pub fn delete(&self, opened: &Opened, id: &str) {
        let id: ObjectId = id.parse().unwrap();
        block_on(opened.write(&self.space, |w| {
            w.delete("ticketsTicket", id)?;
            Ok(())
        }))
        .unwrap();
    }

    /// The ticket `key` as `show` reads it through `opened`.
    pub fn show(&self, opened: &Opened, key: &str) -> Ticket {
        block_on(tickets::show(opened, key)).unwrap()
    }
}

impl Drop for Checkout {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// Runs git in `dir`, without the machine's configuration, and returns its stdout, trimmed;
/// panics when git fails.
pub fn git(dir: &Path, args: &[&str]) -> String {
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

/// A work link of the PR at `url`.
pub fn pr(url: &str) -> NewWork {
    NewWork {
        pr: Some(url.to_owned()),
        ..NewWork::default()
    }
}

/// A work link of the branch `name` alone.
pub fn branch(name: &str) -> NewWork {
    NewWork {
        branch: Some(name.to_owned()),
        ..NewWork::default()
    }
}

/// A work link of the artifact at `url`.
pub fn artifact(url: &str) -> NewWork {
    NewWork {
        artifact: Some(url.to_owned()),
        ..NewWork::default()
    }
}
