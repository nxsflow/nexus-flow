//! When a work link's state was set (RFC 0002, "Work links"): `work` writes `stateAt`, the
//! instant it sets a PR's `state`, whether the writer gives the state or a new PR is recorded
//! `open`, and leaves it as it was when it sets no state (NEX-255).

use nocentraldb::{Object, Value};

use super::create::{create, new};
use super::work::{link, pr, stored};
use crate::members::tests::{block_on, Repo};
use crate::opened::Opened;
use crate::tickets::NewWork;

const URL: &str = "https://github.com/o/r/pull/7";

fn text(object: &Object, field: &str) -> Option<String> {
    object.get::<&str>(field).unwrap().map(str::to_owned)
}

/// Writes `value` into the field `field` of the stored work link `object`.
fn set(opened: &Opened, object: &Object, field: &str, value: &str) {
    let (space, _) = &opened.spaces()[0];
    block_on(opened.write(space, |w| {
        w.update("ticketsWork", object.id(), [(field, Value::from(value))])?;
        Ok(())
    }))
    .unwrap();
}

#[test]
fn a_new_pr_records_when_its_state_was_set_and_a_branch_records_none() {
    let repo = Repo::new("ticket-work-state-at-new");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Linked"));

    link(&opened, &ticket.key, pr(URL));
    link(
        &opened,
        &ticket.key,
        NewWork {
            branch: Some("zy.1-linked".to_owned()),
            ..NewWork::default()
        },
    );

    let objects = stored(&opened, &ticket.id);
    let pr = objects
        .iter()
        .find(|o| text(o, "kind").as_deref() == Some("pr"));
    let pr = pr.expect("the PR is linked");
    assert_eq!(text(pr, "stateAt"), text(pr, "createdAt"));
    let branch = objects
        .iter()
        .find(|o| text(o, "kind").as_deref() == Some("branch"));
    assert_eq!(text(branch.expect("the branch is linked"), "stateAt"), None);
}

#[test]
fn an_update_sets_state_at_only_when_it_sets_the_state() {
    let repo = Repo::new("ticket-work-state-at-update");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Linked"));
    link(&opened, &ticket.key, pr(URL));
    let earlier = "2000-01-01T00:00:00Z";
    set(&opened, &stored(&opened, &ticket.id)[0], "stateAt", earlier);

    link(
        &opened,
        &ticket.key,
        NewWork {
            commit: Some("0123abcd".to_owned()),
            ..pr(URL)
        },
    );
    let kept = text(&stored(&opened, &ticket.id)[0], "stateAt");
    assert_eq!(kept.as_deref(), Some(earlier), "no state was given");

    link(
        &opened,
        &ticket.key,
        NewWork {
            state: Some("merged".to_owned()),
            ..pr(URL)
        },
    );
    let object = &stored(&opened, &ticket.id)[0];
    let set_now = text(object, "stateAt").expect("the state was set");
    let linked = text(object, "createdAt").unwrap();
    assert!(set_now >= linked, "{set_now} is before the link, {linked}");
}
