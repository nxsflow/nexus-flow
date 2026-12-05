//! NXS-333, card B10: `nxs request list` and `show` in a terminal. `list` groups the requests
//! into incoming and outgoing; `show` prints a header line, the title, the body, and a hint to link
//! a ticket while none is linked.

mod common;

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use common::{json, nxs, nxs_on, scratch, stdout};
use nxs_v2::Terminal;

/// A terminal 100 columns wide, with `NO_COLOR` set.
fn terminal() -> Terminal {
    Terminal::new(true, Some(100), |name| {
        (name == "NO_COLOR").then(|| OsString::from("1"))
    })
}

/// Two repositories of one group, run by one device: `infra`, named `central-infra`, which
/// created the coordination space, and `app`, which joined it.
struct Group {
    base: PathBuf,
}

impl Group {
    fn new(test: &str) -> Group {
        let group = Group {
            base: scratch(test),
        };
        for folder in ["infra", "app"] {
            fs::create_dir_all(group.base.join(folder)).unwrap();
            let out = group.nxs(folder, &["init"]);
            assert_eq!(out.code, 0, "{}", stdout(&out));
        }
        let created = group.nxs(
            "infra",
            &["space", "create-coordination", "--name", "central-infra"],
        );
        let coordination = json(&created)["coordination"].as_str().unwrap().to_owned();
        let joined = group.nxs(
            "app",
            &["space", "join-coordination", &coordination, "--name", "app"],
        );
        assert_eq!(joined.code, 0, "{}", stdout(&joined));
        group
    }

    fn nxs(&self, folder: &str, args: &[&str]) -> nxs_v2::Outcome {
        nxs(&self.base, &self.base.join(folder), args)
    }

    fn pretty(&self, folder: &str, args: &[&str]) -> String {
        let out = nxs_on(terminal(), &self.base, &self.base.join(folder), args);
        assert_eq!(out.code, 0, "{}", common::stderr(&out));
        stdout(&out)
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn list_and_show_print_for_a_person() {
    let group = Group::new("pretty-request");
    let created = group.nxs(
        "app",
        &[
            "request",
            "create",
            "--to",
            "central-infra",
            "--title",
            "A webhook endpoint",
            "--body",
            "POST /hooks, signed.",
        ],
    );
    assert_eq!(created.code, 0, "{}", stdout(&created));
    let key = json(&created)["key"].as_str().unwrap().to_owned();

    let outgoing = group.pretty("app", &["request", "list"]);
    let incoming = group.pretty("infra", &["request", "list"]);
    let shown = group.pretty("app", &["request", "show", &key]);

    assert_eq!(
        outgoing,
        format!("Outgoing\n  {key}  app → central-infra  ○ open  A webhook endpoint  just now\n")
    );
    assert!(incoming.starts_with("Incoming\n"), "{incoming}");
    assert_eq!(
        shown,
        format!(
            "{key}  app → central-infra  ○ open\nA webhook endpoint\n\nPOST /hooks, signed.\n\nlink one: nxs request link {key} <ticket>\n"
        )
    );
}
