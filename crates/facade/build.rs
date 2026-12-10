//! Embeds the curated release notes, `release-notes/X.Y.Z.md` at the repository root (NXS-359),
//! as a table of `(X.Y.Z, text)` that `release_notes::Notes::embedded` reads (NXS-415). A file
//! added for a new version is picked up by the next build without a code change.

use std::fmt::Write as _;
use std::path::Path;
use std::{env, fs};

fn main() {
    let manifest = env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let dir = Path::new(&manifest).join("../../release-notes");
    println!("cargo:rerun-if-changed={}", dir.display());

    let mut files: Vec<(String, String)> = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries {
            let path = entry.expect("release-notes/ lists").path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let Some(version) = name.strip_suffix(".md") else {
                continue;
            };
            if !is_plain_version(version) {
                continue;
            }
            println!("cargo:rerun-if-changed={}", path.display());
            let path = path.canonicalize().expect("a notes file resolves");
            files.push((version.to_owned(), path.display().to_string()));
        }
    }
    files.sort();

    let mut table = String::from("&[\n");
    for (version, path) in &files {
        writeln!(table, "    ({version:?}, include_str!({path:?})),").unwrap();
    }
    table.push(']');
    let out = Path::new(&env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("release_notes.rs");
    fs::write(out, table).expect("OUT_DIR is writable");
}

/// `X.Y.Z`, three numbers.
fn is_plain_version(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}
