//! `nxs prime`'s usage part (RFC 0003, "`nxs prime`", "The usage"): one fixed text per module,
//! compiled into the binary, in the order nxs, factory, goals, tickets, decisions. Each text is the one in
//! that module's RFC under "In `nxs prime`", so these tests read the RFCs and hold the output
//! against them: a change to an RFC's text without the binary, or the reverse, is red.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{nxs, nxs_on, scratch, stdout};
use nxs::Terminal;
use serde_json::{json as value, Value};

/// The modules with a usage text, in RFC 0003's order, with the RFC that owns each text.
const MODULES: [(&str, &str); 5] = [
    ("nxs", "0001"),
    ("factory", "0013"),
    ("goals", "0005"),
    ("tickets", "0002"),
    ("decisions", "0003"),
];

fn rfc_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/rfc")
}

/// The usage text RFC `number` owns: the content of the ```text fence under its section
/// "In `nxs prime`", verbatim.
fn rfc_text(number: &str) -> String {
    let file = fs::read_dir(rfc_dir())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(&format!("{number}-"))
        })
        .unwrap_or_else(|| panic!("RFC {number} in docs/rfc"));
    let rfc = fs::read_to_string(&file).unwrap();
    let section = rfc
        .find("\n### In `nxs prime`\n")
        .unwrap_or_else(|| panic!("RFC {number} has a section \"In `nxs prime`\""));
    let rest = &rfc[section..];
    let start = rest.find("\n```text\n").expect("a text fence") + "\n```text\n".len();
    let end = rest[start..].find("\n```\n").expect("the fence's end");
    rest[start..start + end].to_owned()
}

struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let out = nxs(&base, &base.join("repo"), &["init"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        Repo { base }
    }

    fn nxs(&self, args: &[&str]) -> String {
        let out = nxs(&self.base, &self.base.join("repo"), args);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        stdout(&out)
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn prime_starts_with_the_usage_of_each_module_as_its_rfc_writes_it() {
    let repo = Repo::new("prime-usage-json");

    let text = repo.nxs(&["prime"]);

    assert!(text.starts_with("{\"usage\":["), "{text}");
    let expected: Vec<Value> = MODULES
        .iter()
        .map(|(module, rfc)| value!({ "module": module, "text": rfc_text(rfc) }))
        .collect();
    let prime: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(prime["usage"], Value::Array(expected));
    assert_eq!(prime["decisions"], value!([]));
}

#[test]
fn prime_in_markdown_starts_with_using_nxs_and_one_h2_per_module() {
    let repo = Repo::new("prime-usage-md");

    let md = repo.nxs(&["--md", "prime"]);

    let mut expected = String::from("# Using nxs\n\n");
    for (module, rfc) in MODULES {
        expected.push_str(&format!("## {module}\n\n{}\n\n", rfc_text(rfc)));
    }
    // A device gets the goals too (RFC 0013, "`nxs prime`"): here none, from the spaces.
    expected.push_str("# Goals\n\nNo goal is in focus.\n\n# Decisions in force\n");
    assert_eq!(md, expected);
}

#[test]
fn the_prime_screen_starts_with_using_nxs_and_each_modules_text() {
    let repo = Repo::new("prime-usage-screen");
    let terminal = Terminal::new(true, Some(100), |name| {
        (name == "NO_COLOR").then(|| "1".into())
    });

    let out = nxs_on(terminal, &repo.base, &repo.base.join("repo"), &["prime"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let mut expected = String::from("Using nxs\n\n");
    for (module, rfc) in MODULES {
        expected.push_str(&format!("{module}\n{}\n\n", rfc_text(rfc)));
    }
    expected.push_str("Goals\nNo goal is in focus.\n\nDecisions in force (0)\n");
    assert_eq!(stdout(&out), expected);
}
