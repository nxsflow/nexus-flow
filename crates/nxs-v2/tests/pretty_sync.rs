//! NXS-333, card B8: `nxs sync --status` in a terminal prints a traffic light, then the member's
//! fields aligned. Without a terminal it prints the JSON as before.

mod common;

use std::ffi::OsString;
use std::fs;

use common::{json, nxs, nxs_on, scratch, stdout};
use nxs_v2::Terminal;

/// A terminal 100 columns wide, with `NO_COLOR` set.
fn terminal() -> Terminal {
    Terminal::new(true, Some(100), |name| {
        (name == "NO_COLOR").then(|| OsString::from("1"))
    })
}

#[test]
fn sync_status_in_an_island_prints_the_dim_light_and_the_fields() {
    let base = scratch("pretty-sync-island");
    let repo = base.join("repo");
    let out = nxs(&base, &repo, &["init"]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    let status = json(&nxs(&base, &repo, &["sync", "--status"]));
    let member = status["member"].as_str().unwrap().to_owned();
    let unconfirmed = &status["unconfirmed"];

    let out = nxs_on(terminal(), &base, &repo, &["sync", "--status"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let short = format!("{}…{}", &member[..4], &member[member.len() - 2..]);
    assert_eq!(
        stdout(&out),
        format!(
            "island — no relay set\n\n  member       {short}\n  relay        none\n  last sync    never\n  unconfirmed  {unconfirmed}\n"
        )
    );
    fs::remove_dir_all(&base).unwrap();
}
