//! NXS-333, G1: `nxs merge-gate rules` in a terminal prints the commit, the settings aligned and
//! each rule with its text under it.

use std::ffi::OsString;
use std::fs;
use std::process::Command;

use nxs_v2::Terminal;

const GENESIS: &str =
    "# GENESIS\n\n<!-- nexus-flow: owner-rules -->\n\n- Anything a user sees first.\n";
const GATE: &str = "format = 1\ndefault = \"owner\"\nowners = [\"cabcookie\"]\nverdict_authors = [\"nexusflow-ug\"]\n\n[[rule]]\nid = \"decided-design\"\neffect = \"pm\"\ntext = \"Only decisions the owner made.\"\n";

#[test]
fn rules_print_for_a_person_in_a_terminal() {
    let path = std::env::temp_dir().join(format!("nxs-v2-pretty-gate-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(path.join("factory/merge-gate")).unwrap();
    let path = path.canonicalize().unwrap();
    fs::write(
        path.join("nexus-flow.toml"),
        "format = 1\n\n[space]\nrepository = \"0123456789abcdef0123456789abcdef\"\n",
    )
    .unwrap();
    fs::write(path.join("factory/GENESIS.md"), GENESIS).unwrap();
    fs::write(path.join("factory/merge-gate/gate.toml"), GATE).unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&path)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "rules"]);
    let head = git(&["rev-parse", "HEAD"]);
    let terminal = Terminal::new(true, Some(100), |name| {
        (name == "NO_COLOR").then(|| OsString::from("1"))
    });

    let out = nxs_v2::run_in(
        terminal,
        ["nxs", "merge-gate", "rules", "--base", "main"],
        &path,
        || panic!("nxs merge-gate rules opens no database"),
    );

    assert_eq!(out.code, 0, "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        text.starts_with(&format!(
            "rules at {}\n\n  default          owner\n  owners           cabcookie\n  verdict authors  nexusflow-ug\n",
            &head[..7]
        )),
        "{text}"
    );
    assert!(
        text.contains("\ndecided-design  pm     factory/merge-gate/gate.toml\n    Only decisions the owner made.\n"),
        "{text}"
    );
    fs::remove_dir_all(&path).unwrap();
}
