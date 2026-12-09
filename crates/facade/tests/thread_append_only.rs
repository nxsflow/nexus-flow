//! NXS-160, RFC 0009, "The thread": a thread entry is never changed after it is written, and `nxs`
//! offers no command that edits or deletes one. The seam's public functions are read from its
//! source: none of them names a thread, an entry or a comment together with a verb that changes or
//! deletes, and the seam re-exports nothing of the store's write path. `Engine::request_comment`
//! and `Engine::request_transition` add an entry (NXS-161), and neither changes one.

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

/// The public symbols that would change or delete a thread entry, in `source`.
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
        let entry = words.iter().any(|w| {
            matches!(
                *w,
                "thread" | "threads" | "entry" | "entries" | "comment" | "comments"
            )
        });
        let change = words.iter().any(|w| CHANGES.contains(w));
        if entry && change {
            found.push(name);
        }
    }
    found
}

#[test]
fn the_seam_has_no_symbol_that_changes_or_deletes_a_thread_entry() {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(!files.is_empty());
    let mut writes_an_entry = false;
    for file in files {
        let source = fs::read_to_string(&file).unwrap();
        writes_an_entry |= source.contains("pub async fn request_comment(");
        assert_eq!(
            violations(&source),
            Vec::<String>::new(),
            "{} has a public symbol that changes or deletes a thread entry",
            file.display()
        );
    }
    assert!(
        writes_an_entry,
        "the seam adds a thread entry with Engine::request_comment"
    );
}

/// The check finds what it looks for, so its silence on the seam means something.
#[test]
fn the_check_finds_a_symbol_that_changes_or_deletes_a_thread_entry() {
    let planted = "
        impl Engine {
            pub async fn request_comment_edit(&self) {}
            pub fn delete_thread_entry(&self) {}
            pub fn update_comments(&self) {}
            pub async fn request_comment(&self) {}
            pub async fn request_create(&self) {}
        }
        pub use nexus_flow_store::write::{Write, WriteError};
    ";
    assert_eq!(
        violations(planted),
        [
            "request_comment_edit",
            "delete_thread_entry",
            "update_comments",
            "pub use nexus_flow_store::write::{Write, WriteError};",
        ]
    );
}
