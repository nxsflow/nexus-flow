//! `Engine::status_notes`, `Engine::status_note` and `Engine::status_waiting` (RFC 0007,
//! "Derived state", "Reading notes", "What manufakt.io reads"): the seam's counterparts of `nxs
//! status list`, `show` and `waiting`, which manufakt.io reads. A corrected note is left out of a
//! list unless `all`, and `show` lists it under `corrected`; a `waits` line reads `open` now, from
//! the reader's own copy; a day with two uncorrected notes is ambiguous; and what waits for the
//! owner is the newest note's open `waits` lines and the owner's queue.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    Engine, Error, ItemKind, NewItem, NewStatusNote, NewTarget, NewTicket, NewWork, NoteKey,
    NoteRef, NoteTarget, StatusError, StatusFilter, StatusNote, TicketClose, WaitingNote,
};
use nexus_flow_store::space::init;

struct Repo {
    base: PathBuf,
    engine: Engine,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let engine = Repo::engine_in(&base, "repo");
        Repo { base, engine }
    }

    /// A repository in `name/` of the same device, whose data directory holds every space.
    fn engine_in(base: &std::path::Path, name: &str) -> Engine {
        let setup = options(&base.join("data"));
        fs::create_dir_all(base.join(name)).unwrap();
        block_on(init(&base.join(name), &setup.data, setup.keys.clone())).unwrap();
        block_on(Engine::open_with(&base.join(name), setup)).unwrap()
    }

    fn ticket(&self, kind: &str, title: &str) -> nexus_flow_facade::Ticket {
        block_on(self.engine.ticket_create(NewTicket {
            kind: kind.to_owned(),
            title: title.to_owned(),
            description: "Why".to_owned(),
            ..NewTicket::default()
        }))
        .unwrap()
    }

    fn write(&self, note: NewStatusNote) -> StatusNote {
        block_on(self.engine.status_write(note)).unwrap().note
    }

    fn notes(&self, filter: StatusFilter) -> Vec<String> {
        block_on(self.engine.status_notes(&filter))
            .unwrap()
            .into_iter()
            .map(|n| n.id)
            .collect()
    }

    fn show(&self, key: NoteKey) -> Result<StatusNote, Error> {
        block_on(self.engine.status_note(&key))
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// A note of `date`, gathered at `hour` o'clock UTC that day, headed `headline`.
fn note(date: &str, hour: u32, headline: &str, items: Vec<NewItem>) -> NewStatusNote {
    NewStatusNote {
        date: date.to_owned(),
        time_zone: "Europe/Berlin".to_owned(),
        since: format!("{date}T00:00:00Z"),
        until: format!("{date}T{hour:02}:00:00Z"),
        headline: headline.to_owned(),
        body: "What the template asks for.".to_owned(),
        items,
        ..NewStatusNote::default()
    }
}

fn line(kind: ItemKind, text: &str, target: Option<NewTarget>) -> NewItem {
    NewItem {
        kind,
        text: text.to_owned(),
        target,
    }
}

fn reference(note: &StatusNote) -> NoteRef {
    NoteRef {
        id: note.id.clone(),
        headline: note.headline.clone(),
    }
}

#[test]
fn a_corrected_note_is_left_out_unless_all_and_show_lists_it_under_corrected() {
    let repo = Repo::new("status-read-corrected");
    let older = repo.write(note("2026-12-07", 5, "The day before", vec![]));
    let first = repo.write(note("2026-12-08", 5, "First", vec![]));
    let mut fix = note("2026-12-08", 6, "Fixed", vec![]);
    fix.corrects = Some(first.id.clone());
    let fix = repo.write(fix);
    let mut again = note("2026-12-08", 7, "Fixed again", vec![]);
    again.corrects = Some(fix.id.clone());
    let again = repo.write(again);

    assert_eq!(
        repo.notes(StatusFilter::default()),
        [again.id.clone(), older.id.clone()],
        "the note of each day, newest day first"
    );
    assert_eq!(
        repo.notes(StatusFilter {
            all: true,
            ..StatusFilter::default()
        }),
        [
            again.id.clone(),
            fix.id.clone(),
            first.id.clone(),
            older.id.clone()
        ],
        "with all, corrected notes too"
    );
    let shown = repo.show(NoteKey::Id(again.id.clone())).unwrap();
    assert_eq!(shown.corrects, Some(reference(&fix)));
    assert_eq!(shown.corrected, [reference(&fix), reference(&first)]);
    assert_eq!(shown.corrected_by, None);
    let corrected = repo.show(NoteKey::Id(first.id.clone())).unwrap();
    assert_eq!(corrected.corrected_by, Some(reference(&fix)));
    assert_eq!(
        repo.show(NoteKey::Date("2026-12-08".to_owned()))
            .unwrap()
            .id,
        again.id
    );
    assert_eq!(repo.show(NoteKey::Newest).unwrap().id, again.id);
    let listed = block_on(repo.engine.status_notes(&StatusFilter::default())).unwrap();
    assert!(
        listed.iter().all(|n| n.corrected.is_empty()),
        "corrected is filled by show alone"
    );
}

#[test]
fn a_waits_line_on_a_ticket_closed_since_reads_not_open() {
    let repo = Repo::new("status-read-open");
    let asked = repo.ticket("question", "Which handle?");
    let fixed = repo.ticket("feature", "Fix the relay");
    block_on(repo.engine.ticket_work(
        &fixed.key,
        NewWork {
            artifact: Some("https://example.com/relay-fix".to_owned()),
            ..NewWork::default()
        },
    ))
    .unwrap();
    let decision_line = line(
        ItemKind::Changed,
        "Started",
        Some(NewTarget::Ticket(fixed.key.clone())),
    );
    repo.write(note(
        "2026-12-08",
        5,
        "Two questions",
        vec![
            decision_line,
            line(
                ItemKind::Waits,
                "The relay fix",
                Some(NewTarget::Ticket(fixed.key.clone())),
            ),
            line(
                ItemKind::Waits,
                "The handle",
                Some(NewTarget::Ticket(asked.key.clone())),
            ),
            line(ItemKind::Waits, "A call with the owner", None),
        ],
    ));
    block_on(repo.engine.ticket_close(
        &fixed.key,
        TicketClose {
            reason: "Fixed".to_owned(),
            ..TicketClose::default()
        },
    ))
    .unwrap();

    let shown = repo.show(NoteKey::Newest).unwrap();

    let read: Vec<(&str, &str, Option<bool>)> = shown
        .items
        .iter()
        .map(|i| (i.kind.name().unwrap(), i.text.as_str(), i.open))
        .collect();
    assert_eq!(
        read,
        [
            ("changed", "Started", None),
            ("waits", "The relay fix", Some(false)),
            ("waits", "The handle", Some(true)),
            ("waits", "A call with the owner", None),
        ]
    );
    let Some(NoteTarget::Ticket { status, done, .. }) = &shown.items[1].target else {
        panic!("{shown:?}");
    };
    assert_eq!((status.as_str(), *done), ("closed", Some(true)), "read now");

    let waiting = block_on(repo.engine.status_waiting(false)).unwrap();
    let texts: Vec<(&str, Option<&WaitingNote>)> = waiting
        .iter()
        .map(|w| (w.item.text.as_str(), w.note.as_ref()))
        .collect();
    assert_eq!(
        texts,
        [(
            "The handle",
            Some(&WaitingNote {
                id: shown.id.clone(),
                date: "2026-12-08".to_owned()
            })
        )],
        "the open waits lines; the question is named, so it is not listed twice"
    );
    assert_eq!(waiting[0].space, shown.space);
}

#[test]
fn waiting_lists_the_owners_queue_that_no_line_names() {
    let repo = Repo::new("status-read-queue");
    let asked = repo.ticket("question", "Which zone?");
    repo.write(note("2026-12-08", 5, "Nothing waits", vec![]));

    let waiting = block_on(repo.engine.status_waiting(false)).unwrap();

    assert_eq!(waiting.len(), 1, "{waiting:?}");
    assert_eq!(waiting[0].note, None);
    assert_eq!(waiting[0].item.kind, ItemKind::Waits);
    assert_eq!(waiting[0].item.text, "Which zone?");
    assert_eq!(waiting[0].item.open, Some(true));
    let Some(NoteTarget::Ticket { label, .. }) = &waiting[0].item.target else {
        panic!("{waiting:?}");
    };
    assert_eq!(label, &asked.key);
}

#[test]
fn a_day_with_two_uncorrected_notes_is_ambiguous() {
    let repo = Repo::new("status-read-ambiguous");
    let one = repo.write(note("2026-12-08", 5, "One", vec![]));
    let two = repo.write(note("2026-12-08", 6, "Two", vec![]));

    for key in [NoteKey::Date("2026-12-08".to_owned()), NoteKey::Newest] {
        match repo.show(key.clone()) {
            Err(Error::Status(StatusError::AmbiguousNote { date, notes })) => {
                assert_eq!(date, "2026-12-08");
                assert_eq!(notes, [reference(&two), reference(&one)], "{key:?}");
            }
            other => panic!("ambiguous_note for {key:?}, got {other:?}"),
        }
    }
    assert_eq!(repo.show(NoteKey::Id(one.id.clone())).unwrap().id, one.id);
    assert_eq!(
        repo.notes(StatusFilter::default()),
        [two.id.clone(), one.id.clone()],
        "a list shows both"
    );
}

#[test]
fn a_note_that_is_not_there_is_not_found() {
    let repo = Repo::new("status-read-missing");
    for key in [
        NoteKey::Newest,
        NoteKey::Date("2026-12-08".to_owned()),
        NoteKey::Id("0123456789abcdef0123456789abcdef".to_owned()),
        NoteKey::Id("no id".to_owned()),
    ] {
        match repo.show(key.clone()) {
            Err(Error::Status(e)) => assert_eq!(e.code(), "not_found", "{key:?}"),
            other => panic!("not_found for {key:?}, got {other:?}"),
        }
    }
}

#[test]
fn the_filter_selects_days_and_a_limit() {
    let repo = Repo::new("status-read-filter");
    let six = repo.write(note("2026-12-06", 5, "Six", vec![]));
    let seven = repo.write(note("2026-12-07", 5, "Seven", vec![]));
    let eight = repo.write(note("2026-12-08", 5, "Eight", vec![]));

    assert_eq!(
        repo.notes(StatusFilter {
            since: Some("2026-12-07".to_owned()),
            ..StatusFilter::default()
        }),
        [eight.id.clone(), seven.id.clone()]
    );
    assert_eq!(
        repo.notes(StatusFilter {
            until: Some("2026-12-07".to_owned()),
            ..StatusFilter::default()
        }),
        [seven.id.clone(), six.id.clone()]
    );
    assert_eq!(
        repo.notes(StatusFilter {
            limit: Some(1),
            ..StatusFilter::default()
        }),
        std::slice::from_ref(&eight.id)
    );
}

#[test]
fn a_pull_request_line_reads_the_state_of_its_work_link() {
    let repo = Repo::new("status-read-pr");
    let ticket = repo.ticket("feature", "Merged work");
    let url = "https://github.com/o/r/pull/12";
    block_on(repo.engine.ticket_work(
        &ticket.key,
        NewWork {
            pr: Some(url.to_owned()),
            branch: Some("work".to_owned()),
            state: Some("open".to_owned()),
            ..NewWork::default()
        },
    ))
    .unwrap();
    let other = "https://github.com/o/r/pull/13";
    repo.write(note(
        "2026-12-08",
        5,
        "Reviews",
        vec![
            line(
                ItemKind::Waits,
                "Review",
                Some(NewTarget::Pr(url.to_owned())),
            ),
            line(
                ItemKind::Waits,
                "Unrecorded",
                Some(NewTarget::Pr(other.to_owned())),
            ),
        ],
    ));
    block_on(repo.engine.ticket_work(
        &ticket.key,
        NewWork {
            pr: Some(url.to_owned()),
            state: Some("merged".to_owned()),
            ..NewWork::default()
        },
    ))
    .unwrap();

    let shown = repo.show(NoteKey::Newest).unwrap();

    let Some(NoteTarget::Pr { state, .. }) = &shown.items[0].target else {
        panic!("{shown:?}");
    };
    assert_eq!(state.as_deref(), Some("merged"));
    assert_eq!(
        shown.items[0].open,
        Some(false),
        "a merged PR waits no more"
    );
    let Some(NoteTarget::Pr { state, on_main, .. }) = &shown.items[1].target else {
        panic!("{shown:?}");
    };
    assert_eq!((state, on_main), (&None, &None), "no ticket records it");
    assert_eq!(shown.items[1].open, None);
}

#[test]
fn all_spaces_reads_the_notes_of_every_repository_the_member_holds() {
    let repo = Repo::new("status-read-all-spaces");
    let two = Repo::engine_in(&repo.base, "two");
    let mine = repo.write(note("2026-12-07", 5, "Mine", vec![]));
    let theirs = block_on(two.status_write(note(
        "2026-12-08",
        5,
        "Theirs",
        vec![line(ItemKind::Waits, "A question there", None)],
    )))
    .unwrap()
    .note;
    let asked = block_on(two.ticket_create(NewTicket {
        kind: "question".to_owned(),
        title: "Asked there".to_owned(),
        description: "Why".to_owned(),
        ..NewTicket::default()
    }))
    .unwrap();
    let mut answered = note("2026-12-09", 5, "Asked", vec![]);
    answered.items = vec![line(
        ItemKind::Waits,
        "Their question",
        Some(NewTarget::Ticket(asked.key.clone())),
    )];
    let asked_note = block_on(two.status_write(answered)).unwrap().note;
    drop(two);
    let setup = options(&repo.base.join("data"));
    let engine = block_on(Engine::open_with(&repo.base.join("repo"), setup)).unwrap();

    assert_eq!(
        repo.notes(StatusFilter::default()),
        std::slice::from_ref(&mine.id)
    );
    let every = block_on(engine.status_notes(&StatusFilter {
        all_spaces: true,
        ..StatusFilter::default()
    }))
    .unwrap();
    let read: Vec<(&str, &str)> = every
        .iter()
        .map(|n| (n.id.as_str(), n.space.as_str()))
        .collect();
    assert_eq!(
        read,
        [
            (asked_note.id.as_str(), asked_note.space.as_str()),
            (theirs.id.as_str(), theirs.space.as_str()),
            (mine.id.as_str(), mine.space.as_str()),
        ]
    );
    let Some(NoteTarget::Ticket { status, .. }) = &every[0].items[0].target else {
        panic!("{every:?}");
    };
    assert_eq!(
        status, "open",
        "a ticket of the other space is read from its copy"
    );
    assert_eq!(every[0].items[0].open, Some(true));

    let waiting = block_on(engine.status_waiting(true)).unwrap();
    let texts: Vec<(&str, &str)> = waiting
        .iter()
        .map(|w| (w.space.as_str(), w.item.text.as_str()))
        .collect();
    assert_eq!(
        texts,
        [(asked_note.space.as_str(), "Their question")],
        "the newest note of each space; the other space's queue is named by its line"
    );
}
