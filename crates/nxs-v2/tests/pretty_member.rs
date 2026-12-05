//! NXS-333, card B9: `nxs member list` and `add` in a terminal. The list is a table of role,
//! member, kind, ticket and tag with a footer; a write is one `✓` line and the member's fields.

mod common;

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use common::{block_on, json, nxs, nxs_on, options, scratch, stdout};
use nexus_flow_seam::testing;
use nxs_v2::Terminal;

/// A terminal 100 columns wide, with `NO_COLOR` set.
fn terminal() -> Terminal {
    wide(100)
}

/// A terminal `width` columns wide, with `NO_COLOR` set.
fn wide(width: usize) -> Terminal {
    Terminal::new(true, Some(width), |name| {
        (name == "NO_COLOR").then(|| OsString::from("1"))
    })
}

/// `id` as the pretty view shortens it: its first four characters, `…`, its last two.
fn short(id: &str) -> String {
    format!("{}…{}", &id[..4], &id[id.len() - 2..])
}

/// A repository given its space by `nxs init` and the factory's roles by `nxs factory install`.
struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let repo = Repo { base };
        for args in [&["init"][..], &["factory", "install"]] {
            let out = repo.nxs(args);
            assert_eq!(out.code, 0, "{}", stdout(&out));
        }
        repo
    }

    fn repo(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn nxs(&self, args: &[&str]) -> nxs_v2::Outcome {
        nxs(&self.base, &self.repo(), args)
    }

    fn pretty(&self, args: &[&str]) -> String {
        let out = nxs_on(terminal(), &self.base, &self.repo(), args);
        assert_eq!(out.code, 0, "{}", common::stderr(&out));
        stdout(&out)
    }

    /// The invitation of a new agent paired into the device's account, in `name/`.
    fn agent(&self, name: &str) -> String {
        let setup = options(&self.base.join("data"));
        block_on(testing::paired_agent(
            &setup.data,
            setup.keys,
            &self.base.join(name),
        ))
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn member_add_prints_a_tick_and_the_fields_and_list_the_table() {
    let repo = Repo::new("pretty-member");
    let invitation = repo.agent("pm");

    let added = repo.pretty(&["member", "add", &invitation, "--role", "pm", "--tag", "pm"]);
    let list = json(&repo.nxs(&["member", "list"]));
    let shown = repo.pretty(&["member", "list"]);

    let pm = list
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["kind"] == "agent")
        .unwrap();
    let device = list
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["kind"] == "device")
        .unwrap();
    let pm_id = short(pm["member"].as_str().unwrap());
    let device_id = short(device["member"].as_str().unwrap());
    let tag = device["tag"].as_str().unwrap();
    assert_eq!(
        added,
        format!("✓ added member {pm_id}\n\n  role  pm\n  kind  agent\n  tag   pm\n")
    );
    let (first, second) = if pm["member"].as_str() < device["member"].as_str() {
        (
            format!("pm     {pm_id}  agent   –       pm"),
            format!("owner  {device_id}  device  –       {tag}"),
        )
    } else {
        (
            format!("owner  {device_id}  device  –       {tag}"),
            format!("pm     {pm_id}  agent   –       pm"),
        )
    };
    assert_eq!(
        shown,
        format!("ROLE   MEMBER   KIND    TICKET  TAG\n{first}\n{second}\n\n2 members\n")
    );
}

#[test]
fn verbose_member_list_shows_the_account_identity() {
    let repo = Repo::new("pretty-member-verbose");
    let list = json(&repo.nxs(&["member", "list"]));
    let identity = list[0]["account_identity"].as_str().unwrap();

    let out = nxs_on(
        wide(300),
        &repo.base,
        &repo.repo(),
        &["-v", "member", "list"],
    );
    let shown = stdout(&out);

    assert!(shown.contains("IDENTITY"), "{shown}");
    assert!(shown.contains(identity), "{shown}");
}

#[test]
fn the_ticket_column_shows_the_key_of_a_ticket_this_space_holds() {
    let repo = Repo::new("pretty-member-ticket");
    let created = repo.nxs(&[
        "ticket",
        "create",
        "--type",
        "chore",
        "--title",
        "Rotate the keys",
        "--description",
        "Why it exists",
    ]);
    assert_eq!(created.code, 0, "{}", stdout(&created));
    let ticket = json(&created);
    let toml = fs::read_to_string(repo.repo().join("nexus-flow.toml")).unwrap();
    let space_id = toml
        .lines()
        .find(|l| l.starts_with("repository"))
        .and_then(|l| l.split('"').nth(1))
        .unwrap();
    let reference = format!("{space_id}/{}", ticket["id"].as_str().unwrap());
    let invitation = repo.agent("coder");
    let out = repo.nxs(&[
        "member",
        "add",
        &invitation,
        "--role",
        "coder",
        "--ticket",
        &reference,
    ]);
    assert_eq!(out.code, 0, "{}", stdout(&out));

    let shown = repo.pretty(&["member", "list"]);

    let key = ticket["key"].as_str().unwrap();
    let coder = shown.lines().find(|l| l.starts_with("coder")).unwrap();
    assert!(coder.contains(&format!("  {key}  ")), "{shown}");
    assert!(shown.ends_with("\n2 members\n"), "{shown}");
}
