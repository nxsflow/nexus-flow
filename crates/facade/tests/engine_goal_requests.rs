//! NXS-430: `Engine::goal` lists the requests that serve the goal (RFC 0005, "Public surfaces
//! this RFC brings": `requests`, each as RFC 0009's `nxs request list` prints one), read through
//! RFC 0009's `byGoal` index. It lists them in every status, each with its status, in the order
//! of `nxs request list`, and as the checkout's repository sees them.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    init_with, Direction, Engine, NewGoal, NewRequest, Request, RequestStatus, RequestTransition,
};

/// Two repositories of one group, run by one person's device: `infra`, named `central-infra`,
/// which created the coordination space, and `app`, which joined it.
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
            block_on(init_with(&group.base.join(folder), group.options())).unwrap();
        }
        let created = block_on(
            group
                .open("infra")
                .coordination_create(Some("central-infra")),
        )
        .unwrap()
        .coordination;
        block_on(group.open("app").coordination_join(created, Some("app"))).unwrap();
        group
    }

    fn options(&self) -> nexus_flow_facade::Options {
        options(&self.base.join("data"))
    }

    fn open(&self, folder: &str) -> Engine {
        block_on(Engine::open_with(&self.base.join(folder), self.options())).unwrap()
    }

    fn goal(&self, title: &str) -> String {
        block_on(self.open("app").goal_add(NewGoal {
            coordination: true,
            consumer: Some("central-infra".to_owned()),
            title: title.to_owned(),
            ..NewGoal::default()
        }))
        .unwrap()
        .key
    }

    /// Opens a request from `app` to `central-infra` that serves `goal`, and returns its key.
    fn request(&self, title: &str, goal: Option<&str>) -> String {
        let app = self.open("app");
        let own = block_on(app.repository()).unwrap();
        block_on(app.request_create(
            &own,
            NewRequest {
                to: "central-infra".to_owned(),
                title: title.to_owned(),
                body: None,
                goal: goal.map(str::to_owned),
            },
        ))
        .unwrap()
        .request
        .key
    }

    /// Moves the request `key` as `central-infra`, the side it is addressed to.
    fn move_request(&self, key: &str, transition: RequestTransition) {
        let infra = self.open("infra");
        let own = block_on(infra.repository()).unwrap();
        block_on(infra.request_transition(&own, key, transition, Some("Because"))).unwrap();
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn keys(requests: &[Request]) -> Vec<&str> {
    requests.iter().map(|r| r.key.as_str()).collect()
}

#[test]
fn show_lists_the_requests_that_serve_the_goal_in_every_status_oldest_first() {
    let group = Group::new("engine-goal-requests");
    let goal = group.goal("Checkout ships");
    let other = group.goal("Something else");
    let open = group.request("Webhook", Some(&goal));
    let accepted = group.request("Refunds", Some(&goal));
    let declined = group.request("Invoices", Some(&goal));
    let done = group.request("Receipts", Some(&goal));
    group.request("Elsewhere", Some(&other));
    group.request("No goal", None);
    group.move_request(&accepted, RequestTransition::Accept);
    group.move_request(&declined, RequestTransition::Decline);
    group.move_request(&done, RequestTransition::Accept);
    group.move_request(&done, RequestTransition::Done);

    let shown = block_on(group.open("app").goal(&goal)).unwrap();

    assert_eq!(
        keys(&shown.requests),
        [
            open.as_str(),
            accepted.as_str(),
            declined.as_str(),
            done.as_str()
        ]
    );
    let statuses: Vec<RequestStatus> = shown.requests.iter().map(|r| r.status).collect();
    assert_eq!(
        statuses,
        [
            RequestStatus::Open,
            RequestStatus::Accepted,
            RequestStatus::Declined,
            RequestStatus::Done
        ]
    );
    assert!(shown
        .requests
        .iter()
        .all(|r| r.goal.as_ref().map(|g| g.title.as_str()) == Some("Checkout ships")));
}

#[test]
fn show_gives_each_request_as_the_checkouts_repository_sees_it() {
    let group = Group::new("engine-goal-requests-side");
    let goal = group.goal("Checkout ships");
    let key = group.request("Webhook", Some(&goal));

    let from_app = block_on(group.open("app").goal(&goal)).unwrap();
    let from_infra = block_on(group.open("infra").goal(&goal)).unwrap();
    let listed = {
        let app = group.open("app");
        let own = block_on(app.repository()).unwrap();
        block_on(app.request(&own, &key)).unwrap().request
    };

    assert_eq!(from_app.requests, [listed]);
    assert_eq!(from_app.requests[0].direction, Direction::Outgoing);
    assert_eq!(from_infra.requests[0].direction, Direction::Incoming);
}

#[test]
fn show_of_a_goal_no_request_serves_lists_none() {
    let group = Group::new("engine-goal-requests-none");
    let goal = group.goal("Checkout ships");
    group.request("No goal", None);

    let shown = block_on(group.open("app").goal(&goal)).unwrap();

    assert_eq!(shown.requests, []);
}
