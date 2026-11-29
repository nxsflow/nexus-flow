//! Mentions (RFC 0002, "Mentions"): a key cited in a ticket's description, design, completion
//! criterion or closing comment, or in a note on it, links the ticket of that key in the same
//! change, when the key stands alone as a word and a member of the space holds or held its tag.
//! A key that names no ticket stays text, and a later write of the same text links it; editing
//! the text never removes a mention. `show` lists the tickets that mention a ticket as
//! `mentioned_by`, and a [`TicketQuery`]'s `mentioning` lists them with `list`'s filters.

use nocentraldb::Value;

use super::create::{create, new, stored};
use crate::members::tests::{block_on, Repo, DEVICE_TAG};
use crate::opened::Opened;
use crate::tickets::keys::{Key, TICKETS};
use crate::tickets::mentions::keys_in;
use crate::tickets::{self, NewNote, NewTicket, Ticket, TicketClose, TicketQuery, TicketUpdate};

fn show(opened: &Opened, key: &str) -> Ticket {
    block_on(tickets::show(opened, key)).unwrap()
}

fn set(field: &str, value: &str) -> TicketUpdate {
    TicketUpdate {
        set: vec![(field.to_owned(), value.to_owned())],
        ..TicketUpdate::default()
    }
}

fn update(opened: &Opened, key: &str, update: TicketUpdate) -> Ticket {
    block_on(tickets::update(opened, key, update)).unwrap()
}

fn described(text: &str) -> NewTicket {
    NewTicket {
        description: text.to_owned(),
        ..new("feature", "Cites")
    }
}

/// Writes a ticket with the key `key` straight into the repository space, as one a sync could
/// bring, and returns its object id.
fn stored_with_key(opened: &Opened, key: &str) -> String {
    let (space, _) = &opened.spaces()[0];
    let mut id = None;
    block_on(opened.write(space, |w| {
        id = Some(w.create(
            TICKETS,
            [
                ("key", Value::from(key)),
                ("type", Value::from("chore")),
                ("title", Value::from("Arrived")),
                ("description", Value::from("From elsewhere")),
                ("status", Value::from("open")),
                ("createdAt", Value::from("2026-11-29T09:00:00Z")),
                ("updatedAt", Value::from("2026-11-29T09:00:00Z")),
            ],
        )?);
        Ok(())
    }))
    .unwrap();
    id.unwrap().to_string()
}

fn keys(texts: &[&str]) -> Vec<Key> {
    texts.iter().map(|t| t.parse().unwrap()).collect()
}

#[test]
fn a_key_counts_only_standing_alone_as_a_word() {
    let text = "See zy.1, (zy.2) and zy.3. Not xzy.4, a.zy.5, zy.06, zy.7x or zy.8_; \
                zy.9..zy.11 names its ends, and ab.12 its own tag.";

    assert_eq!(
        keys_in(text),
        keys(&["zy.1", "zy.2", "zy.3", "zy.9", "zy.11", "ab.12"])
    );
}

#[test]
fn create_links_the_keys_its_texts_cite_and_show_lists_both_ends() {
    let repo = Repo::new("mentions-create");
    let opened = repo.opened();
    let a = create(&opened, new("chore", "A"));
    let b = create(&opened, new("chore", "B"));
    let c = create(&opened, new("chore", "C"));

    let citing = create(
        &opened,
        NewTicket {
            design: Some(format!("Builds on {}.", b.key)),
            completion_criterion: Some(format!("{} still holds", c.key)),
            ..described(&format!("As {} says", a.key))
        },
    );

    assert_eq!(
        citing.mentions,
        [a.key.clone(), b.key.clone(), c.key.clone()]
    );
    for cited in [&a, &b, &c] {
        assert_eq!(
            show(&opened, &cited.key).mentioned_by,
            std::slice::from_ref(&citing.key)
        );
    }
}

#[test]
fn update_links_the_keys_its_texts_cite_and_never_removes_a_mention() {
    let repo = Repo::new("mentions-update");
    let opened = repo.opened();
    let a = create(&opened, new("chore", "A"));
    let b = create(&opened, new("chore", "B"));
    let ticket = create(&opened, new("feature", "Cites later"));

    update(
        &opened,
        &ticket.key,
        set("description", &format!("See {}", a.key)),
    );
    update(
        &opened,
        &ticket.key,
        set("dod", &format!("{} closes", b.key)),
    );
    let edited = update(&opened, &ticket.key, set("description", "No key any more"));

    assert_eq!(edited.mentions, [a.key.clone(), b.key.clone()]);
}

#[test]
fn an_unresolved_key_stays_text_and_a_later_write_of_the_same_text_links_it() {
    let repo = Repo::new("mentions-later");
    let opened = repo.opened();
    let text = format!("Waits for {DEVICE_TAG}.2");
    let ticket = create(&opened, described(&text));
    assert!(ticket.mentions.is_empty());
    let arrived = create(&opened, new("chore", "Arrives"));
    assert_eq!(arrived.key, format!("{DEVICE_TAG}.2"));

    let rewritten = update(&opened, &ticket.key, set("description", &text));

    assert_eq!(rewritten.description, text);
    assert_eq!(rewritten.mentions, [arrived.key]);
}

#[test]
fn a_tag_no_member_holds_or_held_links_nothing() {
    let repo = Repo::new("mentions-unknown-tag");
    let opened = repo.opened();
    stored_with_key(&opened, "qq.1");

    let ticket = create(&opened, described("Cites qq.1"));

    assert!(ticket.mentions.is_empty());
}

#[test]
fn a_tag_a_removed_member_held_links() {
    let repo = Repo::new("mentions-held-tag");
    let agent = repo
        .add_tagged(&repo.agent("agent"), "coder", "ab")
        .unwrap();
    block_on(crate::members::remove(&repo.opened(), &agent.member)).unwrap();
    let opened = repo.opened();
    stored_with_key(&opened, "ab.1");

    let ticket = create(&opened, described("Cites ab.1"));

    assert_eq!(ticket.mentions, ["ab.1"]);
}

#[test]
fn a_ticket_does_not_mention_itself_and_a_shared_key_links_nothing() {
    let repo = Repo::new("mentions-self-shared");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Itself"));
    let shared = create(&opened, new("chore", "Shared"));
    stored_with_key(&opened, &shared.key);

    let updated = update(
        &opened,
        &ticket.key,
        set("description", &format!("{} and {}", ticket.key, shared.key)),
    );

    assert!(updated.mentions.is_empty());
}

#[test]
fn a_removal_by_hand_wins_over_the_text_of_the_same_update() {
    let repo = Repo::new("mentions-removal");
    let opened = repo.opened();
    let a = create(&opened, new("chore", "A"));
    let ticket = create(&opened, described(&format!("See {}", a.key)));

    let updated = update(
        &opened,
        &ticket.key,
        TicketUpdate {
            remove_mention: vec![a.key.clone()],
            ..set("description", &format!("Still {}", a.key))
        },
    );

    assert!(updated.mentions.is_empty());
}

#[test]
fn a_closing_comment_and_a_reopen_reason_link_their_keys() {
    let repo = Repo::new("mentions-close-reopen");
    let opened = repo.opened();
    let a = create(&opened, new("chore", "A"));
    let b = create(&opened, new("chore", "B"));
    let ticket = create(&opened, new("feature", "Closes"));

    let closed = block_on(tickets::close(
        &opened,
        &ticket.key,
        TicketClose {
            reason: format!("Folded into {}", a.key),
            resolution: Some("canceled".to_owned()),
            ..TicketClose::default()
        },
    ))
    .unwrap();
    assert_eq!(closed.mentions, std::slice::from_ref(&a.key));

    let reopened = block_on(tickets::reopen(
        &opened,
        &ticket.key,
        format!("{} needs it", b.key),
    ))
    .unwrap();
    assert_eq!(reopened.mentions, [a.key, b.key]);
}

#[test]
fn a_note_links_its_keys_in_its_change_and_leaves_the_ticket_as_it_was() {
    let repo = Repo::new("mentions-note");
    let opened = repo.opened();
    let a = create(&opened, new("chore", "A"));
    let ticket = create(&opened, new("feature", "Noted"));
    let before = stored(&opened, &ticket.id);
    let changes = opened.db().sync().current().unconfirmed;

    block_on(tickets::note(
        &opened,
        NewNote {
            ticket: ticket.key.clone(),
            body: format!("Answered in {}", a.key),
            ..NewNote::default()
        },
    ))
    .unwrap();

    let after = stored(&opened, &ticket.id);
    assert_eq!(opened.db().sync().current().unconfirmed, changes + 1);
    assert_eq!(show(&opened, &ticket.key).mentions, [a.key]);
    for field in ["updatedAt", "updatedBy"] {
        assert_eq!(
            after.get::<&str>(field).unwrap(),
            before.get::<&str>(field).unwrap()
        );
    }
}

#[test]
fn mentioning_lists_the_tickets_that_mention_one_with_lists_filters() {
    let repo = Repo::new("mentions-query");
    let opened = repo.opened();
    let cited = create(&opened, new("chore", "Cited"));
    let bug = create(
        &opened,
        NewTicket {
            kind: "bug".to_owned(),
            ..described(&format!("Breaks {}", cited.key))
        },
    );
    let feature = create(&opened, described(&format!("Needs {}", cited.key)));
    create(&opened, new("bug", "Cites nothing"));
    let query = |types: &[&str]| {
        let page = block_on(tickets::list(
            &opened,
            TicketQuery {
                mentioning: Some(cited.key.clone()),
                types: types.iter().map(|t| (*t).to_owned()).collect(),
                ..TicketQuery::default()
            },
        ))
        .unwrap();
        page.items.into_iter().map(|t| t.key).collect::<Vec<_>>()
    };

    assert_eq!(query(&[]), [bug.key.clone(), feature.key]);
    assert_eq!(query(&["bug"]), [bug.key]);
}

#[test]
fn mentioning_lists_closed_and_archived_mentioners_too_as_v1s_mention_by() {
    let repo = Repo::new("mentions-query-archived");
    let opened = repo.opened();
    let cited = create(&opened, new("chore", "Cited"));
    let archived = create(&opened, described(&format!("Cites {}", cited.key)));
    block_on(tickets::close(
        &opened,
        &archived.key,
        TicketClose {
            reason: "Not needed".to_owned(),
            resolution: Some("canceled".to_owned()),
            ..TicketClose::default()
        },
    ))
    .unwrap();
    block_on(tickets::archive(
        &opened,
        std::slice::from_ref(&archived.key),
    ))
    .unwrap();

    let page = block_on(tickets::list(
        &opened,
        TicketQuery {
            mentioning: Some(cited.key.clone()),
            ..TicketQuery::default()
        },
    ))
    .unwrap();

    assert_eq!(
        page.items.into_iter().map(|t| t.key).collect::<Vec<_>>(),
        [archived.key]
    );
}
