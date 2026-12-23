//! Pretty terminal output (NXS-330): `nxs` prints for whoever reads it. With stdout a terminal it
//! prints a screen for a person; otherwise JSON, byte for byte as before. `--md` and `--json` win
//! over a terminal. An error in a terminal goes to stderr in three lines: what failed, what to do,
//! and its code. Colour is off with `NO_COLOR` or `TERM=dumb`.

mod common;

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use common::{nxs, nxs_on, scratch, stderr, stdout};
use nxs::Terminal;

/// A terminal 100 columns wide, in an environment that sets `vars`.
fn terminal(vars: &'static [(&'static str, &'static str)]) -> Terminal {
    Terminal::new(true, Some(100), move |name| {
        vars.iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| OsString::from(v))
    })
}

/// A scratch folder with a `repo/` and no `nexus-flow.toml` above it.
fn bare(test: &str) -> (PathBuf, PathBuf) {
    let base = scratch(test);
    let repo = base.join("repo");
    (base, repo)
}

/// The failure, the hint and the code of the error `nxs account identity` prints in `repo`.
fn no_workspace(repo: &std::path::Path) -> (String, String) {
    (
        format!(
            "no nexus-flow.toml in {} or any folder above it",
            repo.display()
        ),
        "run nxs sync at the repository's root to find or create its space, or nxs init to work without a relay".to_owned(),
    )
}

#[test]
fn an_error_in_a_terminal_is_three_lines_on_stderr() {
    let (base, repo) = bare("pretty-error");

    let out = nxs_on(terminal(&[]), &base, &repo, &["account", "identity"]);

    let (failure, hint) = no_workspace(&repo);
    assert_eq!(out.code, 1);
    assert!(out.stdout.is_empty(), "{}", stdout(&out));
    assert_eq!(
        stderr(&out),
        format!(
            "\x1b[31m✗ {failure}\x1b[0m\n  \x1b[2m{hint}\x1b[0m\n  \x1b[2m[no_workspace]\x1b[0m\n"
        )
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn an_error_without_a_hint_prints_its_message_as_the_first_line() {
    let (base, repo) = bare("pretty-error-no-hint");
    fs::write(repo.join("nexus-flow.toml"), "format = 2\n").unwrap();

    let out = nxs_on(Terminal::new(true, None, |_| None), &base, &repo, &["init"]);

    assert_eq!(out.code, 1);
    let text = stderr(&out);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(
        lines[0].starts_with("\x1b[31m✗ ") && lines[0].contains("format 2"),
        "{text}"
    );
    assert_eq!(lines[1], "  \x1b[2m[validation]\x1b[0m");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn without_a_terminal_the_error_is_the_json_object_as_before() {
    let (base, repo) = bare("pretty-no-terminal");

    let out = nxs_on(
        Terminal::new(false, None, |_| None),
        &base,
        &repo,
        &["account", "identity"],
    );

    assert_eq!(out, nxs(&base, &repo, &["account", "identity"]));
    assert!(stdout(&out).starts_with("{\"error\":{\"kind\":\"no_workspace\""));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn json_wins_over_a_terminal() {
    let (base, repo) = bare("pretty-json");

    let out = nxs_on(
        terminal(&[]),
        &base,
        &repo,
        &["account", "identity", "--json"],
    );

    assert_eq!(out, nxs(&base, &repo, &["account", "identity"]));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn md_wins_over_a_terminal() {
    let (base, repo) = bare("pretty-md");

    let out = nxs_on(
        terminal(&[]),
        &base,
        &repo,
        &["--md", "account", "identity"],
    );

    assert_eq!(out, nxs(&base, &repo, &["--md", "account", "identity"]));
    assert!(stderr(&out).starts_with("error: "), "{}", stderr(&out));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn json_and_md_together_are_a_usage_error() {
    let (base, repo) = bare("pretty-both");

    let out = nxs(&base, &repo, &["--md", "--json", "account", "identity"]);

    assert_eq!(out.code, 1);
    assert!(stderr(&out).starts_with("error: "), "{}", stderr(&out));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_command_without_a_pretty_view_prints_its_markdown_in_a_terminal() {
    let (base, repo) = bare("pretty-fallback");
    let init = nxs(&base, &repo, &["init"]);
    assert_eq!(init.code, 0, "{}", stdout(&init));

    let out = nxs_on(terminal(&[]), &base, &repo, &["account", "identity"]);

    assert_eq!(out.code, 0, "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        stdout(&nxs(&base, &repo, &["--md", "account", "identity"]))
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn verbose_is_a_global_flag_and_leaves_json_as_it_is() {
    let (base, repo) = bare("pretty-verbose");

    let short = nxs(&base, &repo, &["-v", "account", "identity"]);
    let long = nxs(&base, &repo, &["account", "identity", "--verbose"]);

    assert_eq!(short, nxs(&base, &repo, &["account", "identity"]));
    assert_eq!(long, short);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn no_color_turns_colour_off() {
    let (base, repo) = bare("pretty-no-color");

    let out = nxs_on(
        terminal(&[("NO_COLOR", "1")]),
        &base,
        &repo,
        &["account", "identity"],
    );

    let (failure, hint) = no_workspace(&repo);
    assert_eq!(
        stderr(&out),
        format!("✗ {failure}\n  {hint}\n  [no_workspace]\n")
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_dumb_terminal_has_no_colour() {
    let (base, repo) = bare("pretty-dumb");

    let out = nxs_on(
        terminal(&[("TERM", "dumb")]),
        &base,
        &repo,
        &["account", "identity"],
    );

    assert!(!stderr(&out).contains('\x1b'), "{}", stderr(&out));
    assert!(stderr(&out).starts_with("✗ "), "{}", stderr(&out));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_usage_error_in_a_terminal_is_printed_for_a_person() {
    let (base, repo) = bare("pretty-usage");

    let out = nxs_on(terminal(&[]), &base, &repo, &["no-such-command"]);

    assert_eq!(out.code, 1);
    assert!(out.stdout.is_empty(), "{}", stdout(&out));
    assert!(stderr(&out).starts_with("\x1b[31m✗ "), "{}", stderr(&out));
    assert!(
        stderr(&out).ends_with("  \x1b[2m[validation]\x1b[0m\n"),
        "{}",
        stderr(&out)
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn the_width_is_columns_when_set_else_the_terminals_else_100() {
    let columns = |value: &'static str| move |name: &str| (name == "COLUMNS").then(|| value.into());

    assert_eq!(Terminal::width(columns("72"), Some(120)), Some(72));
    assert_eq!(Terminal::width(|_| None, Some(120)), Some(120));
    assert_eq!(Terminal::width(columns("wide"), Some(120)), Some(120));
    assert_eq!(Terminal::width(columns("0"), None), None);
    assert_eq!(
        Terminal::new(true, Terminal::width(|_| None, None), |_| None).width,
        100
    );
}
