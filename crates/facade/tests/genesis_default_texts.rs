//! NXS-135: the texts of the GENESIS template and the genesis guide (RFC 0004, "Installing the
//! template"). Both replace the placeholders NEX-133 shipped. The template keeps the mark directly
//! followed by its default rules, which `nxs merge-gate rules` reads without errors, and
//! `shipped.toml` lists the guide's hash after its placeholder's, so a repository that installed
//! the placeholder sees it as an earlier guide.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use nexus_flow_facade::genesis::{GUIDE, OWNER_RULES_MARK, SHIPPED, TEMPLATE};
use nexus_flow_facade::install::shipped::{sha256_lf, Shipped, State};
use nexus_flow_facade::merge_gate::Effect;
use nexus_flow_facade::Engine;

/// The placeholder guide NEX-133 shipped, as it was written.
const PLACEHOLDER_GUIDE: &str = "<!--
  PLACEHOLDER. This is not the genesis guide yet: its text is a default template the owner decides
  in its own ticket (NEX-135). `nxs genesis create` installs it as factory/genesis-guide.md and,
  with --update, replaces an earlier shipped version of it; it never touches a guide the team
  changed.
-->

# How to fill in GENESIS.md

GENESIS.md says what this product is, what we build, for whom, its principles, its no-gos and its
trade-offs. The owner writes it; agents read it before any work.

The list under the mark `<!-- nexus-flow: owner-rules -->` holds the rules on what comes back to
the owner. Keep the mark, and write one rule per item.
";

/// The template's default rules on what comes back to the owner, by how each one starts.
const DEFAULT_RULES: [&str; 5] = [
    "Anything a user sees first",
    "A change to a stored format",
    "Anything that cannot be undone",
    "Money",
    "Any change to this file",
];

#[test]
fn neither_text_is_a_placeholder() {
    for (name, text) in [("GENESIS.md", TEMPLATE), ("genesis-guide.md", GUIDE)] {
        assert!(
            !text.contains("PLACEHOLDER"),
            "{name} is still the placeholder:\n{text}"
        );
    }
}

#[test]
fn the_placeholder_is_the_guide_nex_133_shipped() {
    // The fixture must be the placeholder's bytes, or the next test proves nothing.
    assert_eq!(
        sha256_lf(PLACEHOLDER_GUIDE.as_bytes()),
        "178a36d65f21da7fc426579131ecd29cda4fc23d4ae45d2f7b10c6dc502c83bc"
    );
}

#[test]
fn the_placeholder_guide_is_an_earlier_guide_and_update_replaces_it() {
    let shipped = Shipped::parse(SHIPPED).unwrap();
    let old = PLACEHOLDER_GUIDE.as_bytes();

    assert_eq!(
        shipped.state("genesis-guide.md", Some(old), false),
        Some(State::OlderDefault)
    );
    assert_eq!(
        shipped.state("genesis-guide.md", Some(old), true),
        Some(State::Updated)
    );
    assert_eq!(
        shipped.current("genesis-guide.md"),
        Some(sha256_lf(GUIDE.as_bytes()).as_str())
    );
}

#[test]
fn the_template_has_a_section_for_each_part_of_a_genesis() {
    for heading in [
        "## What we build",
        "## Who it is for",
        "## Principles, in priority order",
        "## What it must never do",
        "## What we trade for what",
        "## Limits",
        "## What has to come back through me",
    ] {
        assert!(
            TEMPLATE.lines().any(|line| line == heading),
            "GENESIS.md has no {heading:?}"
        );
    }
}

#[test]
fn the_mark_stands_directly_before_the_list_in_the_last_section() {
    let lines: Vec<&str> = TEMPLATE.lines().collect();
    let marks: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i].trim() == OWNER_RULES_MARK)
        .collect();
    assert_eq!(marks.len(), 1, "one mark in GENESIS.md");
    let mark = marks[0];
    let section = lines.iter().rposition(|l| l.starts_with("## ")).unwrap();
    assert_eq!(lines[section], "## What has to come back through me");
    assert!(mark > section, "the mark is in the last section");
    assert!(
        lines[mark + 1].starts_with("- "),
        "the list starts on the line after the mark: {:?}",
        lines[mark + 1]
    );
}

#[test]
fn the_guide_explains_the_mark() {
    let flat = GUIDE.split_whitespace().collect::<Vec<_>>().join(" ");
    for phrase in [
        OWNER_RULES_MARK,
        "base branch",
        "every pull request",
        "CODEOWNERS",
    ] {
        assert!(flat.contains(phrase), "the guide does not say {phrase:?}");
    }
}

#[test]
fn the_texts_name_nothing_of_nexus_flows_own_genesis() {
    // Every team starts from these; nothing in them may be this repository's own product.
    let own = [
        "NEX-",
        "NXS-",
        "Linear",
        "cargo xtask",
        "Carsten",
        "cabcookie",
        "nocentraldb",
        "NoCentralDB",
        "manufakt",
        "Claude Code",
        "v1",
        "v2",
        "RFC 0",
    ];
    for (name, text) in [("GENESIS.md", TEMPLATE), ("genesis-guide.md", GUIDE)] {
        for word in own {
            assert!(!text.contains(word), "{name} names {word:?}");
        }
    }
}

// --- the template's rules through `nxs merge-gate rules` ------------------------------------------

const GATE: &str = "format = 1\ndefault = \"owner\"\nowners = [\"o\"]\nverdict_authors = [\"v\"]\n";

#[test]
fn merge_gate_rules_reads_the_template_s_default_rules() {
    let dir = repository("genesis-default-rules");
    Engine::genesis_create(&dir, false).unwrap();
    assert_eq!(
        fs::read_to_string(dir.join("factory/GENESIS.md")).unwrap(),
        TEMPLATE
    );
    fs::write(dir.join("factory/merge-gate/gate.toml"), GATE).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "genesis from the template"]);

    let report = Engine::merge_gate_rules(&dir, None).unwrap();

    assert!(report.readable(), "{:?}", report.errors);
    let rules: Vec<(&str, Effect, &str)> = report
        .rules
        .iter()
        .map(|r| (r.id.as_str(), r.effect, r.text.as_str()))
        .collect();
    assert_eq!(rules.len(), DEFAULT_RULES.len(), "{rules:#?}");
    for (i, ((id, effect, text), start)) in rules.iter().zip(DEFAULT_RULES).enumerate() {
        assert_eq!(*id, format!("genesis.{}", i + 1));
        assert_eq!(*effect, Effect::Owner);
        assert!(text.starts_with(start), "rule {} is {text:?}", i + 1);
    }
    fs::remove_dir_all(dir.parent().unwrap()).unwrap();
}

/// A fresh git repository for one test, on `main`, with a `nexus-flow.toml` whose base is `main`.
fn repository(test: &str) -> PathBuf {
    let parent = std::env::temp_dir().join(format!("nxs-seam-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&parent);
    let dir = parent.join("repo");
    fs::create_dir_all(dir.join("factory/merge-gate")).unwrap();
    let dir = dir.canonicalize().unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    fs::write(
        dir.join("nexus-flow.toml"),
        format!(
            "format = 1\n\n[space]\nrepository = \"{}\"\n\n[git]\nbase = \"main\"\n",
            "0".repeat(32)
        ),
    )
    .unwrap();
    dir
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}
