//! `init` writes the line asking for `nxs prime` into the repository's `AGENTS.md`, and the
//! import of `AGENTS.md` into its `CLAUDE.md` (RFC 0001, "Creating and finding a space"): each
//! line only when no line of the file is that line yet, each file created with only its line when
//! there is none, nothing else in either file changed, no marker, and v1's managed block left as it
//! is. A second `init` changes neither file.

mod common;

use std::fs;
use std::path::Path;

use common::{block_on, options, scratch};
use nexus_flow_facade::install::agents_md::{AgentsMd, ClaudeMd, IMPORT_LINE, PRIME_LINE};
use nexus_flow_facade::{init_with, Init};

const PRIME: &str = "Run `nxs prime` at the start of every session and after every context compaction, and read its whole output.";

fn init(base: &Path) -> Init {
    block_on(init_with(&base.join("repo"), options(&base.join("data")))).unwrap()
}

fn read(repo: &Path, file: &str) -> String {
    fs::read_to_string(repo.join(file)).unwrap()
}

#[test]
fn the_lines_are_the_ones_the_rfc_gives() {
    assert_eq!(PRIME_LINE, PRIME);
    assert_eq!(IMPORT_LINE, "@AGENTS.md");
}

#[test]
fn init_without_either_file_creates_both_with_only_their_line() {
    let base = scratch("agents-md-none");
    let repo = base.join("repo");

    let report = init(&base);

    assert_eq!(read(&repo, "AGENTS.md"), format!("{PRIME}\n"));
    assert_eq!(read(&repo, "CLAUDE.md"), "@AGENTS.md\n");
    assert_eq!(report.agents_md, AgentsMd::Added);
    assert_eq!(report.claude_md, ClaudeMd::Created);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn init_appends_each_line_and_changes_nothing_else_in_the_files() {
    let base = scratch("agents-md-append");
    let repo = base.join("repo");
    let agents = "# Agents\n\nRead the factory first.\n\n<!-- BEGIN NEXUS v:1 -->\nv1's rules\n<!-- END NEXUS -->\n";
    let claude = "# Claude\n\nBe brief.\n";
    fs::write(repo.join("AGENTS.md"), agents).unwrap();
    fs::write(repo.join("CLAUDE.md"), claude).unwrap();

    let report = init(&base);

    assert_eq!(read(&repo, "AGENTS.md"), format!("{agents}{PRIME}\n"));
    assert_eq!(read(&repo, "CLAUDE.md"), format!("{claude}@AGENTS.md\n"));
    assert_eq!(report.agents_md, AgentsMd::Added);
    assert_eq!(report.claude_md, ClaudeMd::Added);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn init_ends_a_last_line_without_a_newline_before_it_appends() {
    let base = scratch("agents-md-no-newline");
    let repo = base.join("repo");
    fs::write(repo.join("AGENTS.md"), "# Agents").unwrap();
    fs::write(repo.join("CLAUDE.md"), "# Claude").unwrap();

    init(&base);

    assert_eq!(read(&repo, "AGENTS.md"), format!("# Agents\n{PRIME}\n"));
    assert_eq!(read(&repo, "CLAUDE.md"), "# Claude\n@AGENTS.md\n");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn init_run_twice_changes_neither_file_the_second_time() {
    let base = scratch("agents-md-twice");
    let repo = base.join("repo");
    fs::write(repo.join("AGENTS.md"), "# Agents\n").unwrap();
    init(&base);
    let agents = read(&repo, "AGENTS.md");
    let claude = read(&repo, "CLAUDE.md");

    let report = init(&base);

    assert_eq!(read(&repo, "AGENTS.md"), agents);
    assert_eq!(read(&repo, "CLAUDE.md"), claude);
    assert_eq!(report.agents_md, AgentsMd::Present);
    assert_eq!(report.claude_md, ClaudeMd::Present);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_line_anywhere_in_the_file_is_present_and_the_file_is_left_as_it_is() {
    let base = scratch("agents-md-present");
    let repo = base.join("repo");
    let agents = format!("# Agents\r\n{PRIME}\r\nMore rules.\r\n");
    let claude = "@AGENTS.md\n\n# Claude\n";
    fs::write(repo.join("AGENTS.md"), &agents).unwrap();
    fs::write(repo.join("CLAUDE.md"), claude).unwrap();

    let report = init(&base);

    assert_eq!(read(&repo, "AGENTS.md"), agents);
    assert_eq!(read(&repo, "CLAUDE.md"), claude);
    assert_eq!(report.agents_md, AgentsMd::Present);
    assert_eq!(report.claude_md, ClaudeMd::Present);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_line_that_only_contains_the_text_is_not_the_line() {
    let base = scratch("agents-md-inside");
    let repo = base.join("repo");
    let agents = format!("- {PRIME}\n");
    let claude = "See @AGENTS.md\n";
    fs::write(repo.join("AGENTS.md"), &agents).unwrap();
    fs::write(repo.join("CLAUDE.md"), claude).unwrap();

    let report = init(&base);

    assert_eq!(read(&repo, "AGENTS.md"), format!("{agents}{PRIME}\n"));
    assert_eq!(read(&repo, "CLAUDE.md"), format!("{claude}@AGENTS.md\n"));
    assert_eq!(report.agents_md, AgentsMd::Added);
    assert_eq!(report.claude_md, ClaudeMd::Added);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn init_from_a_subfolder_writes_the_files_at_the_repository_root() {
    let base = scratch("agents-md-nested");
    let repo = base.join("repo");
    init(&base);
    let nested = repo.join("src");
    fs::create_dir_all(&nested).unwrap();

    block_on(init_with(&nested, options(&base.join("data")))).unwrap();

    assert!(!nested.join("AGENTS.md").exists());
    assert!(!nested.join("CLAUDE.md").exists());
    assert_eq!(read(&repo, "AGENTS.md"), format!("{PRIME}\n"));
    fs::remove_dir_all(&base).unwrap();
}

/// A `CLAUDE.md` that is a link to `AGENTS.md` already gives Claude Code `AGENTS.md`: appending
/// `@AGENTS.md` to it would make `AGENTS.md` import itself, so `init` leaves it and reports it as
/// present.
#[cfg(unix)]
#[test]
fn a_claude_md_that_links_to_agents_md_is_present_and_not_written_through() {
    let base = scratch("agents-md-link");
    let repo = base.join("repo");
    fs::write(repo.join("AGENTS.md"), "# Agents\n").unwrap();
    std::os::unix::fs::symlink("AGENTS.md", repo.join("CLAUDE.md")).unwrap();

    let report = init(&base);

    assert_eq!(read(&repo, "AGENTS.md"), format!("# Agents\n{PRIME}\n"));
    assert!(fs::symlink_metadata(repo.join("CLAUDE.md"))
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(report.agents_md, AgentsMd::Added);
    assert_eq!(report.claude_md, ClaudeMd::Present);
    fs::remove_dir_all(&base).unwrap();
}
