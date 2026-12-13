//! A line of a kind this version does not know, as a later version writes one (RFC 0007,
//! "`statusItem`": "an old reader shows an unknown kind as written"): `Engine::status_note` and
//! `Engine::status_notes` return it as `ItemKind::Unknown`, after the five kinds this version
//! knows, with its position, text and target as stored. Its name reads as `None`: NoCentralDB
//! reads an option its lock does not declare as unset. It never waits for the owner, and
//! `Engine::status_write` refuses to write it.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    Engine, Error, ItemKind, NewItem, NewStatusNote, NewTarget, NewTicket, NoteKey, NoteTarget,
    StatusFilter, StatusNote,
};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::status::line_of_a_later_kind;

struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let setup = options(&base.join("data"));
        block_on(init(&base.join("repo"), &setup.data, setup.keys)).unwrap();
        Repo { base }
    }

    fn engine(&self) -> Engine {
        block_on(Engine::open_with(&self.base.join("repo"), self.setup())).unwrap()
    }

    fn setup(&self) -> nexus_flow_facade::Options {
        options(&self.base.join("data"))
    }

    fn data(&self) -> &Path {
        &self.base
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.data());
    }
}

fn note(items: Vec<NewItem>) -> NewStatusNote {
    NewStatusNote {
        date: "2026-12-08".to_owned(),
        time_zone: "Europe/Berlin".to_owned(),
        since: "2026-12-08T00:00:00Z".to_owned(),
        until: "2026-12-08T05:00:00Z".to_owned(),
        headline: "A later kind".to_owned(),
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

/// A note with a `waits` line on an open question and a `changed` line, written by this version,
/// and two lines of the kind `shipped` a later version wrote into it: one on a pull request, one
/// on nothing.
fn written(repo: &Repo) -> StatusNote {
    let engine = repo.engine();
    let asked = block_on(engine.ticket_create(NewTicket {
        kind: "question".to_owned(),
        title: "Which handle?".to_owned(),
        description: "Why".to_owned(),
        ..NewTicket::default()
    }))
    .unwrap();
    let note = block_on(engine.status_write(note(vec![
        line(
            ItemKind::Waits,
            "The handle",
            Some(NewTarget::Ticket(asked.key.clone())),
        ),
        line(ItemKind::Changed, "CI was red", None),
    ])))
    .unwrap()
    .note;
    drop(engine);
    let setup = repo.setup();
    for (position, fields) in [
        (
            2,
            vec![
                ("text", "Shipped the relay"),
                ("label", "#7"),
                ("pr", "https://github.com/o/r/pull/7"),
            ],
        ),
        (1, vec![("text", "Shipped 0.7")]),
    ] {
        block_on(line_of_a_later_kind(
            &setup.data,
            setup.keys.clone(),
            &note.space,
            &note.id,
            "shipped",
            position,
            &fields,
        ));
    }
    note
}

#[test]
fn a_line_of_a_later_kind_reads_after_the_known_kinds_as_stored() {
    let repo = Repo::new("status-unknown-kind-show");
    let written = written(&repo);
    let engine = repo.engine();

    let shown = block_on(engine.status_note(&NoteKey::Id(written.id.clone()))).unwrap();

    let read: Vec<(ItemKind, u32, &str, Option<bool>)> = shown
        .items
        .iter()
        .map(|i| (i.kind.clone(), i.position, i.text.as_str(), i.open))
        .collect();
    assert_eq!(
        read,
        [
            (ItemKind::Changed, 1, "CI was red", None),
            (ItemKind::Waits, 1, "The handle", Some(true)),
            (ItemKind::Unknown(None), 1, "Shipped 0.7", None),
            (ItemKind::Unknown(None), 2, "Shipped the relay", None),
        ],
        "after the known kinds, by position; the name reads as unset"
    );
    assert_eq!(shown.items[2].target, None);
    assert_eq!(
        shown.items[3].target,
        Some(NoteTarget::Pr {
            url: "https://github.com/o/r/pull/7".to_owned(),
            label: "#7".to_owned(),
            state: None,
            on_main: None,
        }),
        "its target as any line's"
    );

    let listed = block_on(engine.status_notes(&StatusFilter::default())).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].items, shown.items, "a list reads the same lines");
}

#[test]
fn a_line_of_a_later_kind_never_waits_for_the_owner() {
    let repo = Repo::new("status-unknown-kind-waiting");
    written(&repo);
    let engine = repo.engine();

    let waiting = block_on(engine.status_waiting(false)).unwrap();

    let texts: Vec<&str> = waiting.iter().map(|w| w.item.text.as_str()).collect();
    assert_eq!(texts, ["The handle"]);
}

#[test]
fn a_line_of_an_unknown_kind_is_not_written() {
    let repo = Repo::new("status-unknown-kind-write");
    let engine = repo.engine();

    let refused = block_on(engine.status_write(note(vec![
        line(ItemKind::Changed, "CI was red", None),
        line(
            ItemKind::Unknown(Some("shipped".to_owned())),
            "Shipped 0.7",
            None,
        ),
    ])));

    let Err(Error::Status(e)) = refused else {
        panic!("a status refusal, got {refused:?}");
    };
    assert_eq!(e.code(), "unknown_kind");
    assert!(e.to_string().contains("items[1].kind"), "{e}");
    assert_eq!(
        block_on(engine.status_notes(&StatusFilter::default()))
            .unwrap()
            .len(),
        0,
        "nothing was written"
    );
}
