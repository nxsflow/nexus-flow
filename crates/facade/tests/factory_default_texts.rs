//! NXS-140: the texts of the factory's shipped defaults (RFC 0006, "Installing the shipped
//! defaults"; RFC 0007, "The template"). `FACTORY.md`, `CONFIG.md`, `roles/pm.md`,
//! `roles/coder.md` and `status-note.md` replace the placeholders NEX-137 shipped, and
//! `shipped.toml` lists each text's hash after its placeholder's, so a repository that installed a
//! placeholder sees it as an earlier default.
//!
//! NXS-636 (RFC 0013, "The default factory holds for any repository"): every shipped part names
//! nothing of nexus-flow's own factory and no path under `factory/`, since the rules live in the
//! factory space; the roles name the commands that read them, and carry a `prime` block
//! (NXS-609).

use std::fs;
use std::path::{Path, PathBuf};

use nexus_flow_facade::install::factory::Defaults;
use nexus_flow_facade::install::shipped::{sha256_lf, State};

/// The five defaults whose text this ticket decides.
const TEXTS: [&str; 5] = [
    "CONFIG.md",
    "FACTORY.md",
    "roles/coder.md",
    "roles/pm.md",
    "status-note.md",
];

/// The line every placeholder of NEX-137 opened with.
const PLACEHOLDER_MARK: &str = "<!-- nexus-flow: placeholder.";

/// The placeholders NEX-137 shipped at each path, as they were written.
fn placeholder(path: &str) -> String {
    let head = "<!-- nexus-flow: placeholder. The owner decides this default's text (NEX-140); \
                until then nexus-flow ships this placeholder. -->\n\n";
    let body = match path {
        "CONFIG.md" => {
            "# Config\n\nThe values this team fills in: the owner, the tracker, the lanes, the \
             base branch, the gate command and the merge rule.\n"
        }
        "FACTORY.md" => {
            "# Factory\n\nHow work moves: the life of a ticket, what pm does, and the rules for \
             every role.\n"
        }
        "roles/coder.md" => {
            "# Role: coder\n\nA coding agent on exactly one ticket, test first, until its pull \
             request is merged.\n"
        }
        "roles/pm.md" => {
            "# Role: pm\n\nThe gate between the tracker and the coding agents: hands out \
             tickets, reviews, never writes code.\n"
        }
        "status-note.md" => {
            "# Status note\n\nThe daily note's template; RFC 0007 designs its content.\n"
        }
        other => panic!("no placeholder for {other}"),
    };
    format!("{head}{body}")
}

/// The shipped defaults in nexus-flow's source tree.
fn template(path: &str) -> String {
    let file: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../templates/factory")
        .join(path);
    fs::read_to_string(&file).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn the_placeholders_are_the_texts_nex_137_shipped() {
    // The fixtures above must be the placeholders' bytes, or the next test proves nothing: their
    // hashes are the first ones shipped.toml lists for each path.
    let shipped = Defaults::embedded().shipped().clone();
    for path in TEXTS {
        let hash = sha256_lf(placeholder(path).as_bytes());
        assert_eq!(
            shipped.state(path, Some(placeholder(path).as_bytes()), false),
            if shipped.current(path) == Some(hash.as_str()) {
                Some(State::Current)
            } else {
                Some(State::OlderDefault)
            },
            "{path}: the fixture is a version shipped.toml lists"
        );
    }
}

#[test]
fn no_shipped_default_is_a_placeholder() {
    for path in TEXTS {
        let text = template(path);
        assert!(
            !text.contains(PLACEHOLDER_MARK),
            "{path} is still the placeholder:\n{text}"
        );
    }
}

#[test]
fn a_placeholder_is_an_earlier_default_and_update_replaces_it() {
    let defaults = Defaults::embedded();
    let shipped = defaults.shipped();
    for path in TEXTS {
        let old = placeholder(path);
        assert_eq!(
            shipped.state(path, Some(old.as_bytes()), false),
            Some(State::OlderDefault),
            "{path}"
        );
        assert_eq!(
            shipped.state(path, Some(old.as_bytes()), true),
            Some(State::Updated),
            "{path}"
        );
        assert_eq!(
            shipped.current(path),
            Some(sha256_lf(template(path).as_bytes()).as_str()),
            "{path}: shipped.toml's current hash is the text's"
        );
    }
}

#[test]
fn the_status_note_asks_the_writer_not_to_name_customers_or_third_parties() {
    let text = template("status-note.md");
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains("Do not name customers or third parties"),
        "status-note.md:\n{text}"
    );
    assert!(flat.contains("point at the ticket instead"), "{flat}");
    assert!(flat.contains("secrets"), "{flat}");
}

/// Every text the defaults ship, the merge gate's workflow included.
const EVERY_PART: [&str; 9] = [
    "CONFIG.md",
    "FACTORY.md",
    "roles/coder.md",
    "roles/pm.md",
    "status-note.md",
    "merge-gate/gate.toml",
    "merge-gate/prompt.md",
    "merge-gate/verdict.schema.json",
    "merge-gate/github-workflow.yml",
];

#[test]
fn the_defaults_name_nothing_of_nexus_flows_own_factory() {
    // Every team installs these; nothing in them may be this repository's own way of working.
    let own = [
        "NEX-",
        "NXS-",
        "Linear",
        "cargo xtask",
        "Carsten",
        "cabcookie",
        "nocentraldb",
        "Claude Code",
        "v2",
        "RFC 0",
        "Europe/Berlin",
        "manufakt",
        "Claude Docs",
        "skip-changes",
        "promotion-check",
        "release/",
    ];
    for path in EVERY_PART {
        let text = template(path);
        for word in own {
            assert!(!text.contains(word), "{path} names {word:?}");
        }
    }
}

#[test]
fn no_default_names_a_path_under_factory() {
    // NXS-544: the rules live in the factory space, not in files a session could read.
    for path in EVERY_PART {
        let text = template(path);
        assert!(
            !text.contains("factory/"),
            "{path} names a path under factory/"
        );
    }
}

#[test]
fn the_roles_name_the_commands_that_read_the_rules() {
    for role in ["roles/pm.md", "roles/coder.md"] {
        let text = template(role);
        for command in [
            "nxs prime",
            "nxs factory show factory",
            "nxs factory show config",
            "nxs factory propose",
        ] {
            assert!(text.contains(command), "{role} does not name {command}");
        }
    }
    let pm = template("roles/pm.md");
    assert!(pm.contains("nxs factory show status-note"));
    assert!(pm.contains("nxs factory show merge-gate-prompt"));
    let factory = template("FACTORY.md");
    for command in ["nxs factory propose", "nxs factory accept"] {
        assert!(
            factory.contains(command),
            "FACTORY.md does not name {command}"
        );
    }
}

#[test]
fn the_roles_carry_a_prime_block() {
    // NXS-609: without one, a fresh install's `nxs prime` has no genesis or goals part.
    use nexus_flow_store::members::prime_block::{parse, PrimeMode, PrimeTickets};
    let pm = parse("roles/pm.md", &template("roles/pm.md"))
        .unwrap()
        .expect("pm has a prime block");
    assert_eq!(pm.genesis, Some(PrimeMode::Full));
    assert_eq!(pm.goals, Some(PrimeMode::Full));
    assert!(matches!(pm.tickets, Some(PrimeTickets::Next { .. })));
    let coder = parse("roles/coder.md", &template("roles/coder.md"))
        .unwrap()
        .expect("coder has a prime block");
    assert_eq!(coder.genesis, Some(PrimeMode::Pointer));
    assert_eq!(coder.goals, Some(PrimeMode::Pointer));
    assert_eq!(coder.tickets, Some(PrimeTickets::Own));
}

#[test]
fn no_default_holds_html() {
    // A factory text in the space holds no HTML (NOC-588): the store refuses it.
    for path in EVERY_PART {
        if path.ends_with(".md") {
            let text = template(path);
            assert_eq!(
                nexus_flow_store::factory::text::html_line(&text),
                None,
                "{path} holds HTML"
            );
        }
    }
}

#[test]
fn pms_role_tells_it_to_show_the_challenged_words_at_once_and_only_to_that_person() {
    // NXS-649: pm joined through manufakt.io's page showed the two words only when asked.
    let pm = template("roles/pm.md");

    let passage = pm
        .split("\n\n")
        .find(|p| p.contains("`challenged`"))
        .unwrap_or_else(|| panic!("a passage on the challenged event"));
    assert!(passage.contains("nxs session request-pairing"), "{passage}");
    assert!(passage.contains("at once, unasked"), "{passage}");
    assert!(passage.contains("only to the person"), "{passage}");
}
