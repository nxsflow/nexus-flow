//! NXS-161: moving a request through its statuses by `nxs`'s rule (RFC 0009, "Status"). Three
//! repositories of one group share the device's database: `central-infra`, which created the
//! coordination space, and `app` and `web`, which joined it. `app` asks `central-infra`, so
//! `central-infra` is the receiving side, `app` the requesting side and `web` neither. Every row
//! of the transition table is allowed by its side, every other pair of status and transition is
//! refused with the status and the transition, a decline and a reopen need a reason, and each
//! transition writes one thread entry of kind `status` with the status it writes.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::requests::{
    self, NewRequest, RequestDetail, RequestError, RequestStatus, RequestTransition,
};
use nexus_flow_store::space::init;

use RequestStatus::{Accepted, Declined, Done, Open};
use RequestTransition::{Accept, Decline, Reopen};

/// The rows of RFC 0009's transition table, with the side that may take each: `true` for the
/// receiving side.
const TABLE: [(RequestStatus, RequestTransition, RequestStatus, bool); 6] = [
    (Open, Accept, Accepted, true),
    (Open, Decline, Declined, true),
    (Accepted, Decline, Declined, true),
    (Accepted, RequestTransition::Done, Done, true),
    (Declined, Reopen, Open, false),
    (Done, Reopen, Open, false),
];

/// A test's folder: the data directory, and the three repositories of the group beside it.
struct Group {
    base: PathBuf,
    data: DataDir,
}

impl Group {
    fn new(test: &str) -> Group {
        let base = scratch(test);
        let data = data_dir(&base.join("data"));
        for folder in ["infra", "app", "web"] {
            let repo = base.join(folder);
            fs::create_dir_all(&repo).unwrap();
            block_on(init(&repo, &data, keys(&data))).unwrap();
        }
        let mut infra =
            block_on(opened::repository(&base.join("infra"), &data, keys(&data))).unwrap();
        let created = block_on(requests::create(&mut infra, Some("central-infra"))).unwrap();
        drop(infra);
        for name in ["app", "web"] {
            let mut joining =
                block_on(opened::repository(&base.join(name), &data, keys(&data))).unwrap();
            block_on(requests::join(
                &mut joining,
                created.coordination,
                Some(name),
            ))
            .unwrap();
        }
        Group { base, data }
    }

    fn open(&self, folder: &str) -> Opened {
        block_on(opened::repository(
            &self.base.join(folder),
            &self.data,
            keys(&self.data),
        ))
        .unwrap()
    }

    /// A new request from `app` to `central-infra`; returns its key.
    fn request(&self) -> String {
        let app = self.open("app");
        let own = block_on(requests::own_repository(&app)).unwrap();
        let new = NewRequest {
            to: "central-infra".to_owned(),
            title: "A webhook endpoint for the billing provider".to_owned(),
            body: None,
            goal: None,
        };
        block_on(requests::create_request(&app, &own, new))
            .unwrap()
            .request
            .key
    }

    /// Takes `transition` on the request `key` as the repository of `folder`.
    fn take(
        &self,
        folder: &str,
        key: &str,
        transition: RequestTransition,
        text: Option<&str>,
    ) -> Result<RequestDetail, RequestError> {
        let opened = self.open(folder);
        let own = block_on(requests::own_repository(&opened)).unwrap();
        block_on(requests::transition_request(
            &opened, &own, key, transition, text,
        ))
    }

    fn show(&self, key: &str) -> RequestDetail {
        self.show_as("app", key)
    }

    /// The request `key` as the repository of `folder` sees it.
    fn show_as(&self, folder: &str, key: &str) -> RequestDetail {
        let opened = self.open(folder);
        let own = block_on(requests::own_repository(&opened)).unwrap();
        block_on(requests::show_request(&opened, &own, key)).unwrap()
    }

    /// A new request brought to `status` by allowed transitions; returns its key.
    fn request_in(&self, status: RequestStatus) -> String {
        let key = self.request();
        let path: &[(&str, RequestTransition, Option<&str>)] = match status {
            Open => &[],
            Accepted => &[("infra", Accept, None)],
            Declined => &[("infra", Decline, Some("Out of scope"))],
            Done => &[
                ("infra", Accept, None),
                ("infra", RequestTransition::Done, None),
            ],
        };
        for (folder, transition, text) in path {
            self.take(folder, &key, *transition, *text).unwrap();
        }
        assert_eq!(self.show(&key).request.status, status);
        key
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// The folder of the side that may take `transition`.
fn side(receiving: bool) -> &'static str {
    if receiving {
        "infra"
    } else {
        "app"
    }
}

#[test]
fn every_row_of_the_table_is_allowed_and_writes_one_status_entry() {
    let group = Group::new("request-status-rows");

    for (from, transition, to, receiving) in TABLE {
        let key = group.request_in(from);
        let before = group.show(&key).thread.len();
        let text = format!("Reason for {} from {from}", transition.as_str());

        let moved = group
            .take(side(receiving), &key, transition, Some(&text))
            .unwrap_or_else(|e| panic!("{from} by {}: {e}", transition.as_str()));

        assert_eq!(
            moved.request.status,
            to,
            "{from} by {}",
            transition.as_str()
        );
        assert_eq!(moved.thread.len(), before + 1);
        let entry = moved.thread.last().unwrap();
        assert_eq!(entry.kind, "status");
        assert_eq!(entry.status, Some(to));
        assert_eq!(entry.body, text);
        assert_eq!(entry.author, moved.request.opened_by);
        assert_eq!(
            &entry.at[..19],
            &moved.request.status_at[..19],
            "the entry and the status are written at one instant"
        );
        assert_eq!(moved.request.comments, 0, "a status entry is no comment");
        assert_eq!(group.show_as(side(receiving), &key), moved);
    }
}

#[test]
fn accept_and_done_take_an_optional_comment() {
    let group = Group::new("request-status-comment");
    let key = group.request();

    let accepted = group.take("infra", &key, Accept, None).unwrap();
    let done = group
        .take(
            "infra",
            &key,
            RequestTransition::Done,
            Some("Shipped in v3"),
        )
        .unwrap();

    assert_eq!(accepted.thread.last().unwrap().body, "");
    assert_eq!(done.thread.len(), 2);
    assert_eq!(done.thread[0].status, Some(Accepted));
    assert_eq!(done.thread[1].status, Some(Done));
    assert_eq!(done.thread[1].body, "Shipped in v3");
}

#[test]
fn every_other_pair_of_status_and_transition_is_refused_and_writes_nothing() {
    let group = Group::new("request-status-pairs");
    let mut refused = 0;

    for status in RequestStatus::ALL {
        let key = group.request_in(status);
        let before = group.show(&key);
        for transition in RequestTransition::ALL {
            let row = TABLE
                .iter()
                .find(|(from, t, _, _)| *from == status && *t == transition);
            if row.is_some() {
                continue;
            }
            let receiving = TABLE.iter().any(|(_, t, _, r)| *t == transition && *r);
            let err = group
                .take(side(receiving), &key, transition, Some("Because"))
                .unwrap_err();

            let RequestError::TransitionNotAllowed {
                status: refused_status,
                transition: refused_transition,
                ..
            } = err
            else {
                panic!("{status} by {}: {err:?}", transition.as_str());
            };
            assert_eq!(refused_status, status);
            assert_eq!(refused_transition, transition);
            assert!(err.to_string().contains(status.as_str()), "{err}");
            assert!(err.to_string().contains(transition.as_str()), "{err}");
            assert_eq!(group.show(&key), before, "a refusal writes nothing");
            refused += 1;
        }
    }
    assert_eq!(refused, 16 - TABLE.len());
}

#[test]
fn a_transition_by_the_other_side_or_by_neither_is_refused_and_writes_nothing() {
    let group = Group::new("request-status-sides");

    for (from, transition, _, receiving) in TABLE {
        let key = group.request_in(from);
        let before = group.show(&key);
        let other = side(!receiving);
        for folder in [other, "web"] {
            let err = group
                .take(folder, &key, transition, Some("Because"))
                .unwrap_err();

            let RequestError::TransitionNotAllowed {
                status,
                transition: refused,
                ..
            } = err
            else {
                panic!("{from} by {} from {folder}: {err:?}", transition.as_str());
            };
            assert_eq!((status, refused), (from, transition));
            let side = if receiving { "receiving" } else { "requesting" };
            assert!(err.to_string().contains(side), "{err}");
            assert_eq!(group.show(&key), before, "a refusal writes nothing");
        }
    }
}

#[test]
fn a_decline_or_a_reopen_without_a_reason_is_refused_and_writes_nothing() {
    let group = Group::new("request-status-reason");
    let open = group.request();
    let declined = group.request_in(Declined);

    for (folder, key, transition) in [("infra", &open, Decline), ("app", &declined, Reopen)] {
        let before = group.show(key);
        for reason in [None, Some(""), Some("  \n")] {
            let err = group.take(folder, key, transition, reason).unwrap_err();

            assert!(
                matches!(err, RequestError::Missing { field: "reason" }),
                "{} with {reason:?}: {err:?}",
                transition.as_str()
            );
            assert_eq!(group.show(key), before, "a refusal writes nothing");
        }
    }
}

#[test]
fn a_transition_names_its_request_by_key_or_object_id_and_refuses_an_unknown_one() {
    let group = Group::new("request-status-resolve");
    let key = group.request();
    let id = group.show(&key).request.id;

    let accepted = group.take("infra", &id, Accept, None).unwrap();
    let unknown = group.take("infra", "zz.9", Accept, None).unwrap_err();

    assert_eq!(accepted.request.key, key);
    assert_eq!(accepted.request.status, Accepted);
    assert!(
        matches!(unknown, RequestError::RequestNotFound { ref request } if request == "zz.9"),
        "{unknown:?}"
    );
}

#[test]
fn a_transition_prints_as_its_verb() {
    assert_eq!(
        RequestTransition::ALL.map(RequestTransition::as_str),
        ["accept", "decline", "done", "reopen"]
    );
}
