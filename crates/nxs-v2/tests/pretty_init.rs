//! The pretty view of `nxs init`, `nxs factory install` and `nxs genesis create` (NXS-332, card
//! B7): in a terminal `init` prints a checklist, one line per part with its mark (`✓` done, `○`
//! open, `!` a warning) and the next step at the right as a command; the files are counted, and
//! listed with `-v`. `factory install` and `genesis create` alone print their own lines of it.

mod common;

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use common::{json, nxs, nxs_on, scratch, stderr, stdout};
use nxs_v2::{Outcome, Terminal};

/// A terminal `width` columns wide, with `NO_COLOR` set.
fn plain(width: usize) -> Terminal {
    Terminal::new(true, Some(width), |name| {
        (name == "NO_COLOR").then(|| OsString::from("1"))
    })
}

struct Scratch {
    base: PathBuf,
}

impl Scratch {
    fn new(test: &str) -> Scratch {
        Scratch {
            base: scratch(test),
        }
    }

    fn repo(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn on(&self, terminal: Terminal, args: &[&str]) -> Outcome {
        nxs_on(terminal, &self.base, &self.repo(), args)
    }

    fn nxs(&self, args: &[&str]) -> Outcome {
        nxs(&self.base, &self.repo(), args)
    }

    /// The space id and the account identity `nxs init` prints in JSON.
    fn ids(&self) -> (String, String) {
        let report = json(&self.nxs(&["init"]));
        (
            report["space"].as_str().unwrap().to_owned(),
            report["account_identity"].as_str().unwrap().to_owned(),
        )
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// `id` as the checklist shortens it: its first `head` and last `tail` characters around `…`.
fn short(id: &str, head: usize, tail: usize) -> String {
    format!("{}…{}", &id[..head], &id[id.len() - tail..])
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn init_prints_a_checklist_with_the_next_steps_at_the_right() {
    let dir = Scratch::new("pretty-init");

    let out = dir.on(plain(100), &["init"]);

    assert_eq!(out.code, 0, "{}", stderr(&out));
    let (space, identity) = dir.ids();
    assert_eq!(
        stdout(&out),
        format!(
            "nexus-flow is set up in this repository\n\
             \n  ✓ space       {} (created, in nexus-flow.toml)  → commit nexus-flow.toml\n\
             \x20 ○ sync        island — no relay set                    → nxs sync --relay <url>\n\
             \x20 ✓ factory     9 files written                          → commit factory/\n\
             \x20 ✓ genesis     2 files written                          → fill in factory/GENESIS.md\n\
             \x20 ! CODEOWNERS  none — no owner reviews changes to factory/\n\
             \x20 ! admin       this device is the space's only admin — add a second admin device\n\
             \n  account identity  {}  (for a relay's allowlist)\n",
            short(&space, 4, 4),
            short(&identity, 6, 2),
        )
    );
}

#[test]
fn init_run_again_finds_the_space_and_writes_nothing() {
    let dir = Scratch::new("pretty-init-again");
    dir.nxs(&["init"]);

    let text = stdout(&dir.on(plain(100), &["init"]));

    let (space, _) = dir.ids();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[2],
        format!(
            "  ✓ space       {} (already in nexus-flow.toml)",
            short(&space, 4, 4)
        ),
        "{text}"
    );
    assert!(lines.contains(&"  ✓ factory     nothing written"), "{text}");
    assert!(lines.contains(&"  ✓ genesis     nothing written"), "{text}");
    assert!(!text.contains("admin"), "{text}");
}

#[test]
fn verbose_init_prints_the_ids_in_full_and_lists_the_files() {
    let dir = Scratch::new("pretty-init-verbose");

    let text = stdout(&dir.on(plain(100), &["-v", "init"]));

    let (space, identity) = dir.ids();
    assert!(
        text.contains(&format!("  ✓ space       {space} (created")),
        "{text}"
    );
    assert!(
        text.contains(&format!("  account identity  {identity}  (for")),
        "{text}"
    );
    assert!(
        text.contains(
            "→ commit factory/\n\
             \x20               factory/CONFIG.md\n\
             \x20               factory/FACTORY.md\n"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "\x20               factory/GENESIS.md\n\
             \x20               factory/genesis-guide.md\n"
        ),
        "{text}"
    );
}

#[test]
fn init_in_colour_marks_done_green_and_warnings_yellow() {
    let dir = Scratch::new("pretty-init-colour");

    let text = stdout(&dir.on(Terminal::new(true, Some(100), |_| None), &["init"]));

    assert!(text.contains("  \x1b[32m✓\x1b[0m space  "), "{text}");
    assert!(text.contains("  ○ sync  "), "{text}");
    assert!(text.contains("  \x1b[33m!\x1b[0m CODEOWNERS  "), "{text}");
    assert!(
        text.contains("\x1b[2m→\x1b[0m nxs sync --relay <url>\n"),
        "{text}"
    );
}

#[test]
fn a_codeowners_file_that_leaves_paths_uncovered_is_a_warning_that_counts_them() {
    let dir = Scratch::new("pretty-init-codeowners");
    write(&dir.repo(), "CODEOWNERS", "/factory/roles/ @owner\n");

    let text = stdout(&dir.on(plain(100), &["init"]));
    let verbose = stdout(&dir.on(plain(100), &["-v", "init"]));

    assert!(
        text.contains(
            "  ! CODEOWNERS  8 paths without a code owner             → add rules to CODEOWNERS\n"
        ),
        "{text}"
    );
    assert!(
        verbose.contains("→ add rules to CODEOWNERS\n                factory/CONFIG.md\n"),
        "{verbose}"
    );
}

#[test]
fn a_codeowners_file_that_covers_the_factory_is_done() {
    let dir = Scratch::new("pretty-init-covered");
    write(&dir.repo(), "CODEOWNERS", "/factory/ @owner\n");

    let text = stdout(&dir.on(plain(100), &["init"]));

    assert!(
        text.contains("  ✓ CODEOWNERS  CODEOWNERS covers factory/\n"),
        "{text}"
    );
}

#[test]
fn factory_install_alone_prints_its_lines_of_the_checklist() {
    let dir = Scratch::new("pretty-factory");
    dir.nxs(&["init"]);
    fs::remove_dir_all(dir.repo().join("factory")).unwrap();

    let out = dir.on(plain(100), &["factory", "install"]);
    let again = dir.on(plain(100), &["factory", "install"]);

    assert_eq!(out.code, 0, "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "  ✓ factory     9 files written  → commit factory/\n\
         \x20 ! CODEOWNERS  none — no owner reviews changes to factory/\n"
    );
    assert_eq!(
        stdout(&again),
        "  ✓ factory     nothing written\n\
         \x20 ! CODEOWNERS  none — no owner reviews changes to factory/\n"
    );
}

#[test]
fn genesis_create_alone_prints_its_lines_of_the_checklist() {
    let dir = Scratch::new("pretty-genesis");
    dir.nxs(&["init"]);
    fs::remove_dir_all(dir.repo().join("factory")).unwrap();

    let out = dir.on(plain(100), &["genesis", "create"]);

    assert_eq!(out.code, 0, "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "  ✓ genesis     2 files written  → fill in factory/GENESIS.md\n\
         \x20 ! CODEOWNERS  none — no owner reviews changes to factory/GENESIS.md\n"
    );
}
