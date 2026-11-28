//! Linking work to a ticket (RFC 0002, "Work links"): `work` adds a PR, a branch or an artifact,
//! or updates the link of the ticket with the same URL or branch, and returns the ticket with its
//! work links as `show` reads them; a PR is recorded `open` until a state is given.

use nocentraldb::{Object, Value};

use super::create::{create, new};
use crate::members::tests::{block_on, Repo, DEVICE_TAG};
use crate::opened::Opened;
use crate::tickets::keys::KeyError;
use crate::tickets::{self, NewWork, Ticket, TicketError, WorkLink};

/// The work collection.
const WORK: &str = "ticketsWork";

/// A PR at `url`.
pub(super) fn pr(url: &str) -> NewWork {
    NewWork {
        pr: Some(url.to_owned()),
        ..NewWork::default()
    }
}

/// Links `work` to the ticket `key`.
pub(super) fn link(opened: &Opened, key: &str, work: NewWork) -> Ticket {
    block_on(tickets::work(opened, key, work)).unwrap()
}

/// The stored work links of the ticket `id`.
pub(super) fn stored(opened: &Opened, id: &str) -> Vec<Object> {
    let (space, _) = &opened.spaces()[0];
    let id: nocentraldb::ObjectId = id.parse().unwrap();
    block_on(opened.find(space, WORK, "byTicket", vec![Value::from(id)])).unwrap()
}

fn text(object: &Object, field: &str) -> Option<String> {
    object.get::<&str>(field).unwrap().map(str::to_owned)
}

#[test]
fn a_pr_is_linked_with_its_branch_state_and_commit() {
    let repo = Repo::new("ticket-work-pr");
    let opened = repo.opened();
    let me = repo.list().remove(0).member;
    let ticket = create(&opened, new("feature", "Linked"));
    let work = NewWork {
        branch: Some("zy.1-linked".to_owned()),
        state: Some("merged".to_owned()),
        commit: Some("0123abcd".to_owned()),
        ..pr("https://github.com/o/r/pull/7")
    };

    let linked = link(&opened, &ticket.key, work);

    let created_at = linked.work[0].created_at.clone();
    assert!(created_at.is_some());
    assert_eq!(
        linked.work,
        [WorkLink {
            kind: "pr".to_owned(),
            url: Some("https://github.com/o/r/pull/7".to_owned()),
            branch: Some("zy.1-linked".to_owned()),
            state: Some("merged".to_owned()),
            commit: Some("0123abcd".to_owned()),
            on_main: None,
            created_at,
        }]
    );
    let objects = stored(&opened, &ticket.id);
    assert_eq!(objects.len(), 1);
    assert_eq!(text(&objects[0], "createdBy"), Some(me));
    assert_eq!(linked.status, "open");
    assert_eq!(
        block_on(tickets::show(&opened, &ticket.key)).unwrap(),
        linked
    );
}

#[test]
fn a_pr_without_a_state_is_recorded_open() {
    let repo = Repo::new("ticket-work-pr-open");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Linked"));

    let linked = link(&opened, &ticket.key, pr("https://github.com/o/r/pull/7"));

    assert_eq!(linked.work[0].state.as_deref(), Some("open"));
    assert_eq!(linked.work[0].branch, None);
}

#[test]
fn a_second_call_with_the_same_url_updates_the_link_and_keeps_what_it_does_not_give() {
    let repo = Repo::new("ticket-work-update");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Linked"));
    let url = "https://github.com/o/r/pull/7";
    let first = NewWork {
        branch: Some("zy.1-linked".to_owned()),
        ..pr(url)
    };
    let created = link(&opened, &ticket.key, first);

    let merged = NewWork {
        state: Some("merged".to_owned()),
        commit: Some("0123abcd".to_owned()),
        ..pr(url)
    };
    let updated = link(&opened, &ticket.key, merged);

    assert_eq!(stored(&opened, &ticket.id).len(), 1);
    assert_eq!(
        updated.work,
        [WorkLink {
            state: Some("merged".to_owned()),
            commit: Some("0123abcd".to_owned()),
            ..created.work[0].clone()
        }]
    );
}

#[test]
fn a_branch_is_matched_by_its_name_and_an_artifact_by_its_url() {
    let repo = Repo::new("ticket-work-branch-artifact");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Linked"));
    let branch = || NewWork {
        branch: Some("zy.1-linked".to_owned()),
        ..NewWork::default()
    };
    let artifact = || NewWork {
        artifact: Some("https://example.com/post".to_owned()),
        ..NewWork::default()
    };

    link(&opened, &ticket.key, branch());
    link(&opened, &ticket.key, artifact());
    link(&opened, &ticket.key, branch());
    let linked = link(&opened, &ticket.key, artifact());

    assert_eq!(stored(&opened, &ticket.id).len(), 2);
    let kinds: Vec<_> = linked.work.iter().map(|w| w.kind.as_str()).collect();
    assert_eq!(kinds, ["branch", "artifact"]);
    assert_eq!(linked.work[0].branch.as_deref(), Some("zy.1-linked"));
    assert_eq!(linked.work[0].url, None);
    assert_eq!(linked.work[0].state, None);
    assert_eq!(
        linked.work[1].url.as_deref(),
        Some("https://example.com/post")
    );
}

#[test]
fn the_same_url_on_another_ticket_is_a_link_of_its_own() {
    let repo = Repo::new("ticket-work-other-ticket");
    let opened = repo.opened();
    let one = create(&opened, new("feature", "One"));
    let two = create(&opened, new("feature", "Two"));
    let url = "https://github.com/o/r/pull/7";

    link(&opened, &one.key, pr(url));
    link(&opened, &two.key, pr(url));

    assert_eq!(stored(&opened, &one.id).len(), 1);
    assert_eq!(stored(&opened, &two.id).len(), 1);
}

#[test]
fn a_work_link_is_refused_unless_it_names_one_piece_of_work_with_fields_that_fit() {
    let repo = Repo::new("ticket-work-refused");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Linked"));
    let url = || Some("https://github.com/o/r/pull/7".to_owned());
    let refused = |work: NewWork| block_on(tickets::work(&opened, &ticket.key, work));

    assert_eq!(refused(NewWork::default()), Err(TicketError::NoWork));
    let both = NewWork {
        artifact: url(),
        ..pr("https://github.com/o/r/pull/8")
    };
    assert_eq!(refused(both), Err(TicketError::NoWork));
    let branch_with_artifact = NewWork {
        artifact: url(),
        branch: Some("b".to_owned()),
        ..NewWork::default()
    };
    assert_eq!(
        refused(branch_with_artifact),
        Err(TicketError::NotForWork {
            field: "branch",
            kind: "artifact"
        })
    );
    for (field, work) in [
        (
            "state",
            NewWork {
                branch: Some("b".to_owned()),
                state: Some("open".to_owned()),
                ..NewWork::default()
            },
        ),
        (
            "commit",
            NewWork {
                artifact: url(),
                commit: Some("0123abcd".to_owned()),
                ..NewWork::default()
            },
        ),
    ] {
        assert!(
            matches!(refused(work), Err(TicketError::NotForWork { field: f, .. }) if f == field),
            "{field}"
        );
    }
    let state = NewWork {
        state: Some("done".to_owned()),
        ..pr("https://github.com/o/r/pull/7")
    };
    assert_eq!(
        refused(state),
        Err(TicketError::NotAWorkState {
            text: "done".to_owned()
        })
    );
    for commit in ["xyz1234", "abc", ""] {
        let work = NewWork {
            commit: Some(commit.to_owned()),
            ..pr("https://github.com/o/r/pull/7")
        };
        assert_eq!(
            refused(work),
            Err(TicketError::NotACommit {
                text: commit.to_owned()
            }),
            "{commit}"
        );
    }
    for blank in [" ", "a\nb"] {
        assert_eq!(
            refused(pr(blank)),
            Err(TicketError::NotOneLine {
                field: "pr",
                text: blank.to_owned()
            }),
            "{blank:?}"
        );
    }
    assert!(stored(&opened, &ticket.id).is_empty());
}

#[test]
fn work_on_an_unknown_ticket_is_key_not_found() {
    let repo = Repo::new("ticket-work-unknown");
    let opened = repo.opened();

    let refused = block_on(tickets::work(
        &opened,
        &format!("{DEVICE_TAG}.4"),
        pr("https://github.com/o/r/pull/7"),
    ));

    assert_eq!(
        refused,
        Err(TicketError::Key(KeyError::KeyNotFound {
            key: format!("{DEVICE_TAG}.4")
        }))
    );
}
