//! The pages of `tickets::list` (RFC 0002, "Commands, JSON and the seam", `list`): a limit cuts
//! the list and says how long it is; with `paginate` each page hands out a token for the next,
//! until the last. A token answers from the list as it is now: when the list changed since, or
//! the token is none this query handed out, the first page answers with `restarted`. The cache
//! of the pages lives under `derived/<member id>/`, and deleting it changes no answer (RFC 0001,
//! "Derived state"). The page is v1's `NextPage`, with the position of its first ticket in the
//! whole list (the owner, NEX-256).

mod common;

use std::fs;

use common::block_on;
use common::checkout::Checkout;
use nexus_flow_store::opened::Opened;
use nexus_flow_store::tickets::{self, NextPage, Ticket, TicketError, TicketQuery};

fn page(opened: &Opened, query: TicketQuery) -> NextPage {
    block_on(tickets::list(opened, query)).unwrap()
}

fn keys(page: &NextPage) -> Vec<&str> {
    page.items.iter().map(|t| t.key.as_str()).collect()
}

fn paged(limit: usize, token: Option<&str>) -> TicketQuery {
    TicketQuery {
        limit: Some(limit),
        paginate: true,
        token: token.map(str::to_owned),
        ..TicketQuery::default()
    }
}

/// A space with five tickets, `ka.1` to `ka.5` in its own tag.
fn five(test: &str) -> (Checkout, Opened, Vec<Ticket>) {
    let checkout = Checkout::new(test);
    let opened = checkout.opened();
    let tickets = (1..=5)
        .map(|n| checkout.ticket(&opened, &format!("Ticket {n}")))
        .collect();
    (checkout, opened, tickets)
}

fn of(tickets: &[Ticket]) -> Vec<&str> {
    tickets.iter().map(|t| t.key.as_str()).collect()
}

#[test]
fn a_limit_alone_cuts_the_list_and_says_how_long_it_is() {
    let (_checkout, opened, tickets) = five("pages-limit");

    let head = page(
        &opened,
        TicketQuery {
            limit: Some(2),
            ..TicketQuery::default()
        },
    );
    let whole = page(&opened, TicketQuery::default());

    assert_eq!(keys(&head), of(&tickets[..2]));
    assert_eq!(head.total, 5);
    assert_eq!(head.next_token, None, "a token needs paginate");
    assert_eq!(head.start, 0);
    assert_eq!(keys(&whole), of(&tickets));
    assert_eq!((whole.total, whole.next_token), (5, None));
}

#[test]
fn each_page_hands_out_the_token_of_the_next_until_the_last() {
    let (_checkout, opened, tickets) = five("pages-walk");

    let first = page(&opened, paged(2, None));
    let second = page(&opened, paged(2, first.next_token.as_deref()));
    let third = page(&opened, paged(2, second.next_token.as_deref()));

    assert_eq!(keys(&first), of(&tickets[..2]));
    assert_eq!(keys(&second), of(&tickets[2..4]));
    assert_eq!(keys(&third), of(&tickets[4..]));
    assert!(first.next_token.is_some() && second.next_token.is_some());
    assert_eq!(third.next_token, None, "the last page");
    assert_eq!(
        (first.start, second.start, third.start),
        (0, 2, 4),
        "where each page starts in the whole list"
    );
    assert!([&first, &second, &third]
        .iter()
        .all(|p| p.total == 5 && !p.restarted));
}

#[test]
fn the_page_cache_lives_under_derived_and_deleting_it_changes_no_answer() {
    let (checkout, opened, _) = five("pages-cache");
    let first = page(&opened, paged(2, None));
    let token = first.next_token.clone().unwrap();
    let derived = checkout.data.root().join("derived");
    let members: Vec<_> = fs::read_dir(&derived)
        .expect("the first page wrote the cache under derived/")
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(members.len(), 1, "one member's folder: {members:?}");
    assert!(
        members[0].len() == 64 && members[0].bytes().all(|b| b.is_ascii_hexdigit()),
        "derived/<member id>/: {members:?}"
    );
    let cached = page(&opened, paged(2, Some(&token)));

    fs::remove_dir_all(&derived).unwrap();

    assert_eq!(page(&opened, paged(2, Some(&token))), cached);
    assert_eq!(page(&opened, paged(2, None)), first);
}

#[test]
fn a_token_answers_the_first_page_again_when_the_list_changed_or_it_is_none_of_this_query() {
    let (checkout, opened, tickets) = five("pages-restart");
    let first = page(&opened, paged(2, None));
    let token = first.next_token.clone().unwrap();

    let other = page(
        &opened,
        TicketQuery {
            status: Some("open".to_owned()),
            ..paged(2, Some(&token))
        },
    );
    let garbage = page(&opened, paged(2, Some("no token")));
    let added = checkout.ticket(&opened, "Ticket 6");
    let changed = page(&opened, paged(2, Some(&token)));

    assert!(other.restarted, "a token of another query");
    assert_eq!(keys(&other), of(&tickets[..2]));
    assert!(garbage.restarted);
    assert_eq!(keys(&garbage), of(&tickets[..2]));
    assert!(changed.restarted, "the list holds a ticket more");
    assert_eq!(changed.start, 0, "a restart answers the first page");
    assert_eq!(keys(&changed), of(&tickets[..2]));
    assert_eq!(changed.total, 6);
    assert!(changed.next_token.is_some());
    assert!(!page(&opened, paged(2, changed.next_token.as_deref())).restarted);
    assert!(keys(&page(&opened, paged(10, None))).contains(&added.key.as_str()));
}

#[test]
fn a_token_without_paginate_and_paginate_without_a_limit_are_refused() {
    let (_checkout, opened, _) = five("pages-refused");
    let refused = |query| block_on(tickets::list(&opened, query)).unwrap_err();

    for query in [
        TicketQuery {
            token: Some("x.2".to_owned()),
            limit: Some(2),
            ..TicketQuery::default()
        },
        TicketQuery {
            paginate: true,
            ..TicketQuery::default()
        },
        TicketQuery {
            paginate: true,
            limit: Some(0),
            ..TicketQuery::default()
        },
    ] {
        assert!(
            matches!(refused(query.clone()), TicketError::Paging { .. }),
            "{query:?}"
        );
    }
}
