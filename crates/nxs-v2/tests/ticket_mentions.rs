//! Mentions from both ends (RFC 0002, "Mentions", "Commands, JSON and the seam"): a key a
//! ticket's text cites links that ticket on write, `nxs ticket show` lists what a ticket
//! mentions as `mentions` and the tickets that mention it as `mentioned_by`, with `--md` as
//! `- Mentions:` and `- Mentioned by:`, and `nxs ticket mentioned-by <key>` lists the latter
//! with `list`'s filters, each ticket as `list` prints it, as `Engine::tickets` returns them for
//! a `TicketQuery` whose `mentioning` names the ticket.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_seam::{Engine, TicketQuery};
use serde_json::Value;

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

    fn nxs(&self, args: &[&str]) -> nxs_v2::Outcome {
        nxs(&self.base, &self.base.join("repo"), args)
    }

    /// `nxs <args>`, which must succeed, as JSON.
    fn ok(&self, args: &[&str]) -> Value {
        let out = self.nxs(args);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)
    }

    /// Creates a ticket of `kind` titled `title` whose description is `description`; its key.
    fn create(&self, kind: &str, title: &str, description: &str) -> String {
        let created = self.ok(&[
            "ticket",
            "create",
            "--type",
            kind,
            "--title",
            title,
            "--description",
            description,
        ]);
        created["key"].as_str().unwrap().to_owned()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn keys(list: &Value) -> Vec<String> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|t| t["key"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn show_lists_what_a_ticket_mentions_and_what_mentions_it() {
    let repo = Repo::new("ticket-mentions-show");
    let cited = repo.create("chore", "Cited", "Nothing");
    let citing = repo.create("feature", "Citing", &format!("Builds on {cited}."));

    let shown = repo.ok(&["ticket", "show", &citing]);
    let other = repo.ok(&["ticket", "show", &cited]);
    let md = stdout(&repo.nxs(&["ticket", "show", &cited, "--md"]));

    assert_eq!(shown["mentions"], serde_json::json!([cited]));
    assert_eq!(other["mentioned_by"], serde_json::json!([citing]));
    assert!(md.contains(&format!("- Mentioned by: {citing}\n")), "{md}");
}

#[test]
fn mentioned_by_lists_the_tickets_that_mention_one_with_lists_filters() {
    let repo = Repo::new("ticket-mentions-by");
    let cited = repo.create("chore", "Cited", "Nothing");
    let bug = repo.create("bug", "A bug", &format!("Breaks {cited}"));
    let feature = repo.create("feature", "A feature", &format!("Needs {cited}"));
    repo.create("bug", "Unrelated", "Cites nothing");

    let all = repo.ok(&["ticket", "mentioned-by", &cited]);
    let bugs = repo.ok(&["ticket", "mentioned-by", &cited, "--type", "bug"]);
    let listed = repo.ok(&["ticket", "list"]);

    assert_eq!(keys(&all), [bug.clone(), feature]);
    assert_eq!(keys(&bugs), [bug]);
    let rows: Vec<&Value> = listed
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| keys(&all).contains(&t["key"].as_str().unwrap().to_owned()))
        .collect();
    assert_eq!(all.as_array().unwrap().iter().collect::<Vec<_>>(), rows);
    let engine = block_on(Engine::open_with(
        &repo.base.join("repo"),
        options(&repo.base.join("data")),
    ))
    .unwrap();
    let page = block_on(engine.tickets(TicketQuery {
        mentioning: Some(cited),
        ..TicketQuery::default()
    }))
    .unwrap();
    assert_eq!(
        page.items.into_iter().map(|t| t.key).collect::<Vec<_>>(),
        keys(&all)
    );
}

#[test]
fn mentioned_by_an_unknown_key_is_key_not_found() {
    let repo = Repo::new("ticket-mentions-unknown");
    repo.create("chore", "Alone", "Nothing");

    let out = repo.nxs(&["ticket", "mentioned-by", "zz.99"]);

    assert_ne!(out.code, 0);
    assert_eq!(json(&out)["error"]["kind"], "key_not_found");
}

#[test]
fn mentioned_by_takes_only_the_flags_of_v1s_mention_by() {
    let repo = Repo::new("ticket-mentions-flags");
    let cited = repo.create("chore", "Cited", "Nothing");

    for flag in [
        &["--status", "open"][..],
        &["--assignee", "member:x"],
        &["--owner"],
        &["--sort", "rank"],
    ] {
        let mut args = vec!["ticket", "mentioned-by", cited.as_str()];
        args.extend_from_slice(flag);
        let out = repo.nxs(&args);
        assert_ne!(out.code, 0, "{flag:?}");
        assert_eq!(json(&out)["error"]["kind"], "validation", "{flag:?}");
    }
}
