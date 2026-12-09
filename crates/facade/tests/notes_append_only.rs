//! RFC 0002, "Notes": `nxs` never changes a note's body. The seam's public functions are read
//! from its source: none of them names a note together with a verb that changes or deletes, and
//! the seam re-exports nothing of the store's write path, through which a caller could try one.
//! `Engine::ticket_note` adds a note and is the seam's only symbol that writes one.

use std::fs;
use std::path::{Path, PathBuf};

/// The verbs of a symbol that would change or delete an object.
const CHANGES: &[&str] = &[
    "set", "update", "edit", "change", "rewrite", "amend", "redact", "delete", "remove", "restore",
    "undelete", "erase", "replace", "patch",
];

/// The store's modules that write: re-exporting them would hand a caller the write path.
const WRITE_PATH: &[&str] = &["nexus_flow_store::write", "nexus_flow_store::write_once"];

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

/// The public symbols that would change or delete a note, in `source`.
fn violations(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in source.lines().map(str::trim) {
        if line.starts_with("pub use") {
            if WRITE_PATH.iter().any(|m| line.contains(m)) {
                found.push(line.to_owned());
            }
            continue;
        }
        let Some(rest) = line
            .strip_prefix("pub async fn ")
            .or_else(|| line.strip_prefix("pub fn "))
        else {
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        let words: Vec<&str> = name.split('_').collect();
        let note = words
            .iter()
            .any(|w| matches!(*w, "note" | "notes" | "body"));
        let change = words.iter().any(|w| CHANGES.contains(w));
        if note && change {
            found.push(name);
        }
    }
    found
}

#[test]
fn the_seam_has_no_symbol_that_changes_or_deletes_a_note() {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(!files.is_empty());
    let mut writes_a_note = false;
    for file in files {
        let source = fs::read_to_string(&file).unwrap();
        writes_a_note |= source.contains("pub async fn ticket_note(");
        assert_eq!(
            violations(&source),
            Vec::<String>::new(),
            "{} has a public symbol that changes or deletes a note",
            file.display()
        );
    }
    assert!(
        writes_a_note,
        "the seam adds a note with Engine::ticket_note"
    );
}

/// The check finds what it looks for, so its silence on the seam means something.
#[test]
fn the_check_finds_a_symbol_that_changes_or_deletes_a_note() {
    let planted = "
        impl Engine {
            pub async fn ticket_note_edit(&self) {}
            pub fn update_notes(&self) {}
            pub fn set_note_body(&self) {}
            pub async fn ticket_note(&self) {}
            pub fn set_relay(&self) {}
        }
        pub use nexus_flow_store::write::{Write, WriteError};
    ";
    assert_eq!(
        violations(planted),
        [
            "ticket_note_edit",
            "update_notes",
            "set_note_body",
            "pub use nexus_flow_store::write::{Write, WriteError};",
        ]
    );
}
