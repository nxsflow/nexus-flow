//! `Engine::status_write` (RFC 0007, "Writing a note", "Correcting a note", "The library seam"):
//! the seam's counterpart of `nxs status write` checks a note, computes its health again for the
//! note's period, and writes the note, its lines and its goals as one change; it returns the note
//! as stored, with the other notes of its day no note corrects. A refusal names its problem and
//! writes nothing. The role check against a coder session is in `crates/nxs/tests/status_write.rs`.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    Engine, Error, Health, HealthBasis, ItemKind, NewDecision, NewItem, NewStatusNote, NewTarget,
    NewTicket, NoteTarget, SecretPattern, SpaceKind, StatusError,
};
use nexus_flow_store::space::{self, init};

struct Repo {
    base: PathBuf,
    engine: Engine,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let setup = options(&base.join("data"));
        block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
        let engine = block_on(Engine::open_with(&base.join("repo"), setup)).unwrap();
        Repo { base, engine }
    }

    fn write(&self, note: NewStatusNote) -> Result<nexus_flow_facade::WrittenNote, Error> {
        block_on(self.engine.status_write(note))
    }

    fn refused(&self, note: NewStatusNote) -> StatusError {
        match self.write(note) {
            Err(Error::Status(e)) => e,
            other => panic!("a status refusal, got {other:?}"),
        }
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn note(headline: &str) -> NewStatusNote {
    NewStatusNote {
        date: "2026-12-08".to_owned(),
        time_zone: "Europe/Berlin".to_owned(),
        since: "2026-12-07T05:00:00Z".to_owned(),
        until: "2026-12-08T05:00:00Z".to_owned(),
        headline: headline.to_owned(),
        body: "What the template asks for.".to_owned(),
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

#[test]
fn an_engine_writes_a_note_with_its_lines_and_returns_it_as_stored() {
    let repo = Repo::new("status-write-lines");
    let ticket = block_on(repo.engine.ticket_create(NewTicket {
        kind: "feature".to_owned(),
        title: "Shipped".to_owned(),
        description: "Why".to_owned(),
        ..NewTicket::default()
    }))
    .unwrap();
    let decision = block_on(repo.engine.decision_add(NewDecision {
        title: "Notes are write-once".to_owned(),
        why: "A note is what was reported".to_owned(),
        instead_of: "Editing".to_owned(),
        topics: vec!["status".to_owned()],
        tickets: vec!["NXS-155".to_owned()],
        date: Some("2026-12-08".to_owned()),
        decided_by: Some("pm".to_owned()),
        ..NewDecision::default()
    }))
    .unwrap();
    let mut new = note("Shipped the write");
    new.items = vec![
        line(
            ItemKind::Waits,
            "Review",
            Some(NewTarget::Pr("https://github.com/o/r/pull/7".to_owned())),
        ),
        line(
            ItemKind::Changed,
            "Shipped",
            Some(NewTarget::Ticket(ticket.key.clone())),
        ),
        line(ItemKind::Changed, "CI was red", None),
        line(
            ItemKind::Decided,
            "Write-once",
            Some(NewTarget::Decision(decision.handle.clone())),
        ),
    ];

    let written = repo.write(new).unwrap();

    let stored = &written.note;
    assert!(written.same_day.is_empty());
    assert_eq!(stored.id.len(), 32);
    assert_eq!(stored.repository, None, "the checkout has no origin");
    assert!(!stored.author.is_empty(), "the writer's member id");
    assert_eq!(stored.health_computed, None);
    assert_eq!(stored.health_basis, Some(HealthBasis::NoCoordinationSpace));
    assert_eq!(
        stored.health, None,
        "no health given takes the computed one"
    );
    assert!(stored.goals.is_empty());
    assert_eq!(stored.headline, "Shipped the write");
    let lines: Vec<(&str, u32, &str)> = stored
        .items
        .iter()
        .map(|i| (i.kind.name().unwrap(), i.position, i.text.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            ("changed", 1, "Shipped"),
            ("changed", 2, "CI was red"),
            ("waits", 1, "Review"),
            ("decided", 1, "Write-once"),
        ]
    );
    assert_eq!(
        stored.items[0].target,
        Some(NoteTarget::Ticket {
            id: ticket.id.clone(),
            label: ticket.key.clone(),
            status: "open".to_owned(),
            done: Some(false),
            on_main: Some(false),
        })
    );
    assert_eq!(
        stored.items[2].target,
        Some(NoteTarget::Pr {
            url: "https://github.com/o/r/pull/7".to_owned(),
            label: "#7".to_owned(),
            state: None,
            on_main: None,
        })
    );
    assert_eq!(
        stored.items[3].target,
        Some(NoteTarget::Decision {
            id: decision.id.clone(),
            label: decision.handle.clone(),
            in_force: true,
        })
    );
}

#[test]
fn a_secret_in_any_text_is_refused_by_field_and_pattern() {
    let repo = Repo::new("status-write-secret");
    let token = format!("ghp_{}", "a".repeat(36));
    let mut new = note("Fine");
    new.items = vec![line(ItemKind::Blocked, &format!("Leaked {token}"), None)];

    let err = repo.refused(new);

    assert_eq!(err.code(), "secret_in_note");
    let StatusError::SecretInNote(secret) = &err else {
        panic!("{err:?}");
    };
    assert_eq!(secret.field, "items[0].text");
    assert_eq!(secret.pattern, SecretPattern::GitHubToken);
    assert!(!err.to_string().contains(&token), "never the match: {err}");
    let mut body = note("Fine");
    body.body = format!("see {token}");
    assert_eq!(repo.refused(body).code(), "secret_in_note");
}

#[test]
fn an_override_needs_a_reason_and_keeps_both_healths() {
    let repo = Repo::new("status-write-override");
    let mut new = note("Relay down");
    new.health = Some(Health::AtRisk);

    let err = repo.refused(new.clone());
    assert_eq!(err.code(), "health_override_needs_reason");

    new.health_why = Some("The relay was down for six hours".to_owned());
    let stored = repo.write(new).unwrap().note;
    assert_eq!(stored.health, Some(Health::AtRisk));
    assert_eq!(stored.health_computed, None);
    assert_eq!(
        stored.health_why.as_deref(),
        Some("The relay was down for six hours")
    );
}

#[test]
fn a_note_is_refused_in_a_coordination_space() {
    let base = scratch("status-write-coordination");
    let setup = options(&base.join("data"));
    let coordination = block_on(space::create(
        &setup.data,
        setup.keys.clone(),
        SpaceKind::Coordination,
    ))
    .unwrap();
    let engine = block_on(Engine::open_space_with(coordination, None, setup)).unwrap();

    let err = block_on(engine.status_write(note("Wrong place"))).unwrap_err();

    let Error::Status(err) = err else {
        panic!("{err:?}");
    };
    assert_eq!(err.code(), "not_a_repository_space");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_second_note_of_a_day_is_written_with_the_first_named() {
    let repo = Repo::new("status-write-second");
    let first = repo.write(note("First")).unwrap().note;

    let second = repo.write(note("Second")).unwrap();

    assert_eq!(second.same_day, std::slice::from_ref(&first.id));
    assert_ne!(second.note.id, first.id);
}

#[test]
fn a_correction_names_a_note_of_the_same_date() {
    let repo = Repo::new("status-write-corrects");
    let first = repo.write(note("First")).unwrap().note;
    let mut other_day = note("Another day");
    other_day.date = "2026-12-09".to_owned();
    other_day.corrects = Some(first.id.clone());
    assert_eq!(repo.refused(other_day).code(), "corrects_other_date");
    let mut unknown = note("Unknown");
    unknown.corrects = Some("00112233445566778899aabbccddeeff".to_owned());
    assert_eq!(repo.refused(unknown).code(), "unknown_note");

    let mut correction = note("First, corrected");
    correction.corrects = Some(first.id.clone());
    let written = repo.write(correction).unwrap();

    assert!(
        written.same_day.is_empty(),
        "the corrected note is not the day's"
    );
    let corrects = written.note.corrects.unwrap();
    assert_eq!(corrects.id, first.id);
    assert_eq!(corrects.headline, "First");
}

/// A change to a valid note.
type Change = fn(&mut NewStatusNote);

#[test]
fn a_note_that_breaks_a_rule_of_its_fields_is_refused() {
    let repo = Repo::new("status-write-fields");
    let cases: Vec<(Change, &str)> = vec![
        (|n| n.headline = String::new(), "empty"),
        (|n| n.headline = "a\nb".to_owned(), "not_one_line"),
        (|n| n.headline = "x".repeat(201), "too_long"),
        (|n| n.date = "2026-02-30".to_owned(), "not_a_date"),
        (
            |n| n.time_zone = "Mars/Olympus".to_owned(),
            "unknown_time_zone",
        ),
        (|n| n.since = "yesterday".to_owned(), "not_a_time"),
        (|n| n.since = n.until.clone(), "since_not_before_until"),
        (
            |n| n.items = vec![line(ItemKind::Works, &"y".repeat(201), None)],
            "too_long",
        ),
        (
            |n| {
                n.items = vec![line(
                    ItemKind::Works,
                    "PR",
                    Some(NewTarget::Pr("http://x/pull/1".to_owned())),
                )]
            },
            "not_an_https_url",
        ),
        (
            |n| {
                n.items = vec![line(
                    ItemKind::Works,
                    "T",
                    Some(NewTarget::Ticket("zz.99".to_owned())),
                )]
            },
            "unknown_target",
        ),
        (
            |n| {
                n.health = Some(Health::OnTrack);
                n.health_why = Some("a\nb".to_owned());
            },
            "not_one_line",
        ),
    ];
    for (change, code) in cases {
        let mut new = note("Fine");
        change(&mut new);
        assert_eq!(repo.refused(new.clone()).code(), code, "{new:?}");
    }
}
