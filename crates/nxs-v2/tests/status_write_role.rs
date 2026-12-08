//! `nxs status write` and the writer's role (RFC 0007, "Writing a note"; NEX-68): a member whose
//! role record names `pm`, `owner` or `developer` writes a note, and a role session such as a
//! coder is refused with `status_writer_not_allowed`, writing nothing.
//!
//! The device adds pm, pm adds a coder session, and each syncs through the in-process test relay,
//! as in `prime_role.rs`. The sessions' commands run the `nxs-v2` binary in a process of its own.
//! Linux only, for that reason.

#![cfg(target_os = "linux")]

mod common;
mod prime_space;

use std::fs;

use prime_space::Space;
use serde_json::{json, Value};

fn note() -> Value {
    json!({
        "date": "2026-12-08",
        "time_zone": "UTC",
        "since": "2026-12-07T05:00:00Z",
        "until": "2026-12-08T05:00:00Z",
        "health": null,
        "headline": "Written by its role",
        "body": "",
        "items": []
    })
}

#[test]
fn pm_writes_a_note_and_a_coder_is_refused() {
    let space = Space::new("status-write-role");
    let coder = space.coder(Some(&space.ticket()));
    fs::write(space.base.join("repo/note.json"), note().to_string()).unwrap();

    let refused = space.output(Some(&coder), &["status", "write", "note.json"]);
    let written = space.ok(Some(&space.pm), &["status", "write", "note.json"]);

    assert!(!refused.status.success());
    let printed: Value = serde_json::from_slice(&refused.stdout).unwrap();
    assert_eq!(printed["error"]["kind"], json!("status_writer_not_allowed"));
    assert_eq!(written["headline"], json!("Written by its role"));
}
