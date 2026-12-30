//! The pretty view of `nxs init`, `nxs factory install` and `nxs genesis create` (NXS-332, card
//! B7): in a terminal `init` prints a checklist, one line per part with its mark (`✓` done, `○`
//! open, `!` a warning) and the next step at the right as a command; the files are counted, and
//! listed with `-v`. `factory install` and `genesis create` alone print their own lines of it.

mod common;

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use common::{json, nxs, nxs_on, scratch, stderr, stdout};
use nxs::{Outcome, Terminal};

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
             \n  ✓ space          {} (created, in nexus-flow.toml)  → commit nexus-flow.toml\n\
             \x20 ○ sync           island — no relay set                    → nxs sync --relay <url>\n\
             \x20 ✓ factory space  8 parts and the workflow written         → commit .github/workflows/merge-gate.yml\n\
             \x20 ✓ factory        9 files written                          → commit factory/\n\
             \x20 ✓ genesis        2 files written                          → fill in factory/GENESIS.md\n\
             \x20 ✓ AGENTS.md      nxs prime line added                     → commit AGENTS.md\n\
             \x20 ✓ CLAUDE.md      imports AGENTS.md (created)              → commit CLAUDE.md\n\
             \x20 ! CODEOWNERS     none — no owner reviews changes to factory/\n\
             \x20 ! admin          this device is the space's only admin — add a second admin device\n\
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
            "  ✓ space          {} (already in nexus-flow.toml)",
            short(&space, 4, 4)
        ),
        "{text}"
    );
    assert!(
        lines.contains(&"  ✓ factory space  nothing written"),
        "{text}"
    );
    assert!(
        lines.contains(&"  ✓ factory        nothing written"),
        "{text}"
    );
    assert!(
        lines.contains(&"  ✓ genesis        nothing written"),
        "{text}"
    );
    assert!(
        lines.contains(&"  ✓ AGENTS.md      asks for nxs prime"),
        "{text}"
    );
    assert!(
        lines.contains(&"  ✓ CLAUDE.md      imports AGENTS.md"),
        "{text}"
    );
    assert!(!text.contains("admin"), "{text}");
}

#[test]
fn init_with_a_claude_md_of_its_own_adds_the_import_to_it() {
    let dir = Scratch::new("pretty-init-claude-md");
    write(&dir.repo(), "CLAUDE.md", "# Claude\n");

    let text = stdout(&dir.on(plain(100), &["init"]));

    assert!(
        text.contains(
            "  ✓ CLAUDE.md      imports AGENTS.md (added)                → commit CLAUDE.md\n"
        ),
        "{text}"
    );
}

#[test]
fn verbose_init_prints_the_ids_in_full_and_lists_the_files() {
    let dir = Scratch::new("pretty-init-verbose");

    let text = stdout(&dir.on(plain(100), &["-v", "init"]));

    let (space, identity) = dir.ids();
    assert!(
        text.contains(&format!("  ✓ space          {space} (created")),
        "{text}"
    );
    assert!(
        text.contains(&format!("  account identity  {identity}  (for")),
        "{text}"
    );
    assert!(
        text.contains(
            "→ commit factory/\n\
             \x20                  factory/CONFIG.md\n\
             \x20                  factory/FACTORY.md\n"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "\x20                  factory/GENESIS.md\n\
             \x20                  factory/genesis-guide.md\n"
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
            "  ! CODEOWNERS     8 paths without a code owner             → add rules to CODEOWNERS\n"
        ),
        "{text}"
    );
    assert!(
        verbose.contains("→ add rules to CODEOWNERS\n                   factory/CONFIG.md\n"),
        "{verbose}"
    );
}

#[test]
fn a_codeowners_file_that_covers_the_factory_is_done() {
    let dir = Scratch::new("pretty-init-covered");
    write(&dir.repo(), "CODEOWNERS", "/factory/ @owner\n");

    let text = stdout(&dir.on(plain(100), &["init"]));

    assert!(
        text.contains("  ✓ CODEOWNERS     CODEOWNERS covers factory/\n"),
        "{text}"
    );
}

#[test]
fn factory_install_alone_prints_its_lines_of_the_checklist() {
    let dir = Scratch::new("pretty-factory");
    dir.nxs(&["init"]);
    fs::remove_file(dir.repo().join(".github/workflows/merge-gate.yml")).unwrap();

    let out = dir.on(plain(100), &["factory", "install"]);
    let again = dir.on(plain(100), &["factory", "install"]);

    assert_eq!(out.code, 0, "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "  ✓ factory space  the workflow written  → commit .github/workflows/merge-gate.yml\n"
    );
    assert_eq!(stdout(&again), "  ✓ factory space  nothing written\n");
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

#[test]
fn one_file_written_is_counted_in_the_singular() {
    let dir = Scratch::new("pretty-genesis-one");
    dir.nxs(&["init"]);
    fs::remove_file(dir.repo().join("factory/GENESIS.md")).unwrap();

    let out = dir.on(plain(100), &["genesis", "create"]);

    assert_eq!(out.code, 0, "{}", stderr(&out));
    assert!(
        stdout(&out).starts_with("  ✓ genesis     1 file written  → "),
        "{}",
        stdout(&out)
    );
}

/// Runs git in `dir` without the machine's configuration; panics when git fails.
fn git(dir: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
}

#[test]
fn a_tracked_genesis_missing_from_the_tree_is_the_three_line_error_with_the_checklist() {
    const GENESIS: &str = "factory/GENESIS.md";
    for command in [&["init"][..], &["genesis", "create"][..]] {
        let dir = Scratch::new(&format!("pretty-tracked-{}", command.len()));
        let repo = dir.repo();
        git(&repo, &["init", "-q"]);
        if command[0] == "genesis" {
            assert_eq!(dir.nxs(&["init"]).code, 0);
        }
        write(&repo, GENESIS, "ours");
        git(&repo, &["add", GENESIS]);
        git(&repo, &["commit", "-q", "-m", "genesis"]);
        fs::remove_file(repo.join(GENESIS)).unwrap();

        let out = dir.on(plain(100), command);

        assert_eq!(out.code, 1, "{command:?}");
        assert_eq!(
            stderr(&out),
            "✗ factory/GENESIS.md is missing from the working tree but git still tracks it; \
             nothing was written\n\
             \x20 run git restore factory/GENESIS.md\n\
             \x20 [conflict]\n",
            "{command:?}"
        );
        assert!(
            // `init`'s checklist pads its names to "factory space", `genesis create`'s to
            // "CODEOWNERS".
            stdout(&out).contains(&format!(
                "  ! {}factory/GENESIS.md is missing but tracked in git",
                if command[0] == "init" {
                    "genesis        "
                } else {
                    "genesis     "
                }
            )),
            "{command:?}: {}",
            stdout(&out)
        );
    }
}
