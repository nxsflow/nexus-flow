//! RFC 0002, "Ticket ids": `nxs ticket branch <key>` prints the key, a hyphen, and a slug of the
//! title of at most 40 characters, with no person in it. The slug is the title's words in
//! lowercase, joined by `-`, cut on a word boundary; a letter outside ASCII is folded to its
//! ASCII letters where it has them and dropped where it has none, the same way every time.

use nexus_flow_store::tickets::branch::{branch_name, SLUG_MAX};

#[test]
fn the_branch_name_is_the_key_a_hyphen_and_the_slug_of_the_title() {
    assert_eq!(
        branch_name("ka.42", "Tickets in NoCentralDB"),
        "ka.42-tickets-in-nocentraldb"
    );
}

#[test]
fn every_character_that_is_no_letter_or_digit_separates_words() {
    assert_eq!(
        branch_name("ka.7", "  Fix `nxs sync --watch`: it hangs!  "),
        "ka.7-fix-nxs-sync-watch-it-hangs"
    );
}

#[test]
fn the_slug_is_cut_to_40_characters_on_a_word_boundary() {
    let name = branch_name(
        "ka.42",
        "Print a ticket's branch name with nxs ticket branch for every key",
    );
    assert_eq!(name, "ka.42-print-a-ticket-s-branch-name-with-nxs");
    let slug = name.strip_prefix("ka.42-").unwrap();
    assert!(slug.chars().count() <= SLUG_MAX);
    let exactly_40 = format!("{} {}", "a".repeat(19), "b".repeat(20));
    assert_eq!(
        branch_name("ka.1", &exactly_40),
        format!("ka.1-{}-{}", "a".repeat(19), "b".repeat(20)),
        "a slug of exactly 40 characters is not cut"
    );
    let one_more = format!("{exactly_40}c");
    assert_eq!(
        branch_name("ka.1", &one_more),
        format!("ka.1-{}", "a".repeat(19)),
        "a word that would end at 41 characters is left out whole"
    );
}

#[test]
fn a_first_word_longer_than_40_characters_is_cut_inside_it() {
    assert_eq!(
        branch_name("ka.1", &"x".repeat(50)),
        format!("ka.1-{}", "x".repeat(40))
    );
}

#[test]
fn a_latin_letter_with_a_mark_is_folded_to_its_ascii_letters() {
    assert_eq!(
        branch_name("ka.3", "Über die Größe: Ærø, Łódź, Œuvre, façade"),
        "ka.3-uber-die-grosse-aero-lodz-oeuvre-facade"
    );
}

#[test]
fn a_letter_without_ascii_letters_is_dropped_and_does_not_split_its_word() {
    assert_eq!(
        branch_name("ka.4", "Sync für 東京 and Δelta — done"),
        "ka.4-sync-fur-and-elta-done"
    );
}

#[test]
fn a_title_without_a_word_gives_the_key_alone() {
    assert_eq!(branch_name("ka.5", "東京 — !!"), "ka.5");
    assert_eq!(branch_name("ka.5", ""), "ka.5");
}

#[test]
fn the_same_key_and_title_always_give_the_same_name() {
    let title = "Ünïcödé — and ASCII, über alles";
    assert_eq!(branch_name("zy.9", title), branch_name("zy.9", title));
    assert_eq!(
        branch_name("zy.9", title),
        "zy.9-unicode-and-ascii-uber-alles"
    );
}
