//! NXS-148: `nxs ticket list --focus` and `--goal <goal>` (RFC 0005, "Ranking", "Public surfaces
//! this RFC brings"). `--focus` lists the tickets whose `focus` is `direct` or `inherited`, in the
//! order of their goals, and `--goal` the tickets that serve one goal; each becomes the field of
//! `Engine::tickets`' `TicketQuery` of its name. A ticket prints its `focus` and its `focus_goal`
//! with the goal's id, key, title and position. Without a coordination space `--focus` is refused
//! with `no_coordination_space`, and a goal the space does not hold with `goal_not_found`.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_seam::{Engine, TicketQuery};
use serde_json::{json, Value};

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
        assert_eq!(out.code, 0, "{args:?}: {}", stdout(&out));
        json(&out)
    }

    fn engine(&self) -> Engine {
        let setup = options(&self.base.join("data"));
        block_on(Engine::open_with(&self.base.join("repo"), setup)).unwrap()
    }

    /// The keys `query` lists through the engine.
    fn keys(&self, query: TicketQuery) -> Vec<String> {
        block_on(self.engine().tickets(query))
            .unwrap()
            .items
            .into_iter()
            .map(|t| t.key)
            .collect()
    }

    /// Creates a feature titled `title` with `args` besides, and returns its key.
    fn ticket(&self, title: &str, args: &[&str]) -> String {
        let mut all = vec![
            "ticket",
            "create",
            "--type",
            "feature",
            "--title",
            title,
            "--description",
            "Why it exists",
        ];
        all.extend_from_slice(args);
        self.ok(&all)["key"].as_str().unwrap().to_owned()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn keys(listed: &Value) -> Vec<String> {
    listed
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["key"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn focus_and_goal_are_fields_of_the_query_and_list_prints_each_ticket_with_its_goal() {
    let repo = Repo::new("ticket-list-focus");
    repo.ok(&["space", "create-coordination", "--name", "app"]);
    let first = repo.ok(&["goal", "add", "--title", "First", "--focus"]);
    let second = repo.ok(&["goal", "add", "--title", "Second", "--focus"]);
    let (first_key, second_key) = (
        first["key"].as_str().unwrap(),
        second["key"].as_str().unwrap(),
    );
    let for_second = repo.ticket("For the second goal", &[]);
    repo.ok(&["ticket", "ref", &for_second, "--serves", second_key]);
    repo.ticket("For no goal", &[]);
    let dependency = repo.ticket("Dependency", &[]);
    let for_first = repo.ticket("For the first goal", &["--depends-on", &dependency]);
    repo.ok(&["ticket", "ref", &for_first, "--serves", first_key]);

    let focused = repo.ok(&["ticket", "list", "--focus"]);
    let served = repo.ok(&["ticket", "list", "--goal", second_key]);

    assert_eq!(
        keys(&focused),
        [dependency.clone(), for_first.clone(), for_second.clone()]
    );
    assert_eq!(
        keys(&focused),
        repo.keys(TicketQuery {
            focus: true,
            ..TicketQuery::default()
        })
    );
    assert_eq!(keys(&served), std::slice::from_ref(&for_second));
    assert_eq!(
        keys(&served),
        repo.keys(TicketQuery {
            goal: Some(second_key.to_owned()),
            ..TicketQuery::default()
        })
    );
    assert_eq!(focused[0]["focus"], "inherited");
    assert_eq!(
        focused[0]["focus_goal"],
        json!({ "id": first["id"], "key": first_key, "title": "First", "position": 1 })
    );
    assert_eq!(served[0]["focus"], "direct");
    assert_eq!(served[0]["focus_goal"]["position"], 2);
}

#[test]
fn focus_without_a_coordination_space_and_an_unknown_goal_are_refused_with_their_codes() {
    let repo = Repo::new("ticket-list-focus-refused");
    let alone = repo.nxs(&["ticket", "list", "--focus"]);
    assert_ne!(alone.code, 0);
    assert_eq!(json(&alone)["error"]["kind"], "no_coordination_space");

    repo.ok(&["space", "create-coordination", "--name", "app"]);
    let unknown = repo.nxs(&["ticket", "list", "--goal", "qq.9"]);
    assert_ne!(unknown.code, 0);
    assert_eq!(json(&unknown)["error"]["kind"], "goal_not_found");
}
