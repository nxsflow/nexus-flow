//! RFC 0003, "Writing a decision" and "decisionsSubject": each ticket label is an RFC 0002 key,
//! such as `ka.42`, or a range of them, such as `ka.13..ka.23`, or a ticket id as today, such as
//! `NEX-22`, or a range of them, such as `NEX-6 to NEX-13` (NEX-207). A range names every ticket
//! in it.

use nexus_flow_store::decisions::labels::expand;
use nexus_flow_store::decisions::DecisionError;

#[test]
fn a_ticket_id_names_itself() {
    assert_eq!(expand("NEX-22").unwrap(), ["NEX-22"]);
}

#[test]
fn a_range_names_every_ticket_in_it() {
    assert_eq!(
        expand("NEX-6 to NEX-13").unwrap(),
        ["NEX-6", "NEX-7", "NEX-8", "NEX-9", "NEX-10", "NEX-11", "NEX-12", "NEX-13"]
    );
}

#[test]
fn a_key_names_itself() {
    assert_eq!(expand("ka.42").unwrap(), ["ka.42"]);
}

#[test]
fn a_range_of_keys_names_every_key_in_it() {
    assert_eq!(
        expand("ka.13..ka.16").unwrap(),
        ["ka.13", "ka.14", "ka.15", "ka.16"]
    );
}

#[test]
fn a_label_that_is_neither_is_refused_by_name() {
    for text in [
        "nex-22",
        "NEX",
        "NEX-",
        "22",
        "NEX-9, NEX-10",
        "NEX-13 to NEX-6",
        "NEX-6 to ABC-13",
        "no ticket",
        "",
        "ka.",
        "ka.07",
        "KA.7",
        "ka.16..ka.13",
        "ka.13..kb.16",
        "ka.13..",
        "ka.13 to ka.16",
    ] {
        assert_eq!(
            expand(text),
            Err(DecisionError::NotATicket {
                text: text.to_owned()
            }),
            "{text:?}"
        );
    }
}
