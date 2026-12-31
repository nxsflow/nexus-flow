//! NXS-343: `Engine::usage()` on the seam (RFC 0003, "`nxs prime`", "The usage"; decided by the
//! owner on NXS-343, option (a)). It returns the usage text of each module, compiled into the
//! library, in RFC 0003's order, without opening a database. Each text is held against its RFC's
//! section "In `nxs prime`", so a change to one without the other is red.

use std::fs;
use std::path::Path;

use nexus_flow_facade::{Engine, ModuleUsage};

/// The modules with a usage text, in RFC 0003's order, with the RFC that owns each text.
const MODULES: [(&str, &str); 5] = [
    ("nxs", "0001"),
    ("factory", "0013"),
    ("goals", "0005"),
    ("tickets", "0002"),
    ("decisions", "0003"),
];

/// The content of the `text` fence under RFC `number`'s section "In `nxs prime`", verbatim.
fn rfc_text(number: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/rfc");
    let file = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(&format!("{number}-"))
        })
        .unwrap_or_else(|| panic!("RFC {number} in docs/rfc"));
    let rfc = fs::read_to_string(file).unwrap();
    let section = rfc
        .find("\n### In `nxs prime`\n")
        .unwrap_or_else(|| panic!("RFC {number} has a section \"In `nxs prime`\""));
    let rest = &rfc[section..];
    let start = rest.find("\n```text\n").expect("a text fence") + "\n```text\n".len();
    let end = rest[start..].find("\n```\n").expect("the fence's end");
    rest[start..start + end].to_owned()
}

#[test]
fn usage_returns_each_modules_text_as_its_rfc_writes_it_without_a_database() {
    let usage: &'static [ModuleUsage] = Engine::usage();

    let modules: Vec<&str> = usage.iter().map(|m| m.module).collect();
    assert_eq!(modules, ["nxs", "factory", "goals", "tickets", "decisions"]);
    for (module, (name, rfc)) in usage.iter().zip(MODULES) {
        assert_eq!(module.module, name);
        assert_eq!(module.text, rfc_text(rfc), "the text of {name}, RFC {rfc}");
    }
}

#[test]
fn the_frame_tells_pm_to_show_the_challenged_words_at_once_and_only_to_that_person() {
    // NXS-649: a session that joins through manufakt.io's page showed the two words only when the
    // person asked for them.
    let frame = Engine::usage()
        .iter()
        .find(|m| m.module == "nxs")
        .expect("the frame's text")
        .text;

    let line = frame
        .lines()
        .find(|l| l.contains("challenged"))
        .unwrap_or_else(|| panic!("a line on the challenged event: {frame}"));
    assert!(line.contains("nxs session request-pairing"), "{line}");
    assert!(line.contains("at once, unasked"), "{line}");
    assert!(
        line.contains("only to the person you are talking with"),
        "{line}"
    );
}
