//! NXS-160: the seam's counterparts of `nxs request create`, `list`, `show` and `comment` (RFC
//! 0009, "Public surfaces this RFC brings", library seam): `Engine::request_create`,
//! `Engine::requests`, `Engine::request` and `Engine::request_comment`, each acting for the
//! repository a caller passes; `Engine::repository` gives the checkout's, the one `nxs` passes. A
//! role session is refused every one of them (RFC 0009, "Members and roles").

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{block_on, options, scratch};
use nexus_flow_seam::{
    init_with, DeviceKeys, Direction, Engine, Error, NewRequest, RequestError, RequestFilter,
    RequestStatus,
};

/// Two repositories of one group, run by the member of the data directory `data`: `infra`, named
/// `central-infra`, which created the coordination space, and `app`, which joined it.
struct Group {
    base: PathBuf,
    data: &'static str,
}

impl Group {
    fn device(test: &str) -> Group {
        Group::set_up(scratch(test), "data")
    }

    fn set_up(base: PathBuf, data: &'static str) -> Group {
        let group = Group { base, data };
        for folder in ["infra", "app"] {
            fs::create_dir_all(group.repo(folder)).unwrap();
            block_on(init_with(&group.repo(folder), group.options())).unwrap();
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

    fn options(&self) -> nexus_flow_seam::Options {
        options(&self.base.join(self.data))
    }

    fn repo(&self, folder: &str) -> PathBuf {
        self.base.join(folder)
    }

    fn open(&self, folder: &str) -> Engine {
        block_on(Engine::open_with(&self.repo(folder), self.options())).unwrap()
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn new(to: &str, title: &str) -> NewRequest {
    NewRequest {
        to: to.to_owned(),
        title: title.to_owned(),
        body: Some("Events: paid, refunded.\n".to_owned()),
        goal: None,
    }
}

fn space_of(repo: &Path) -> String {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with("repository")).unwrap();
    line.split('"').nth(1).unwrap().to_owned()
}

#[test]
fn an_engine_creates_lists_shows_and_comments_on_a_request_for_its_repository() {
    let group = Group::device("engine-requests");
    let app = group.open("app");

    let own = block_on(app.repository()).unwrap();
    let created = block_on(app.request_create(&own, new("central-infra", "Webhook"))).unwrap();
    let key = created.request.key.clone();
    let commented = block_on(app.request_comment(&own, &key, "Which events?")).unwrap();
    let listed = block_on(app.requests(&own, &RequestFilter::default())).unwrap();
    let shown = block_on(app.request(&own, &key)).unwrap();

    assert_eq!(own.name, "app");
    assert_eq!(own.space, space_of(&group.repo("app")));
    assert_eq!(created.request.status, RequestStatus::Open);
    assert_eq!(created.request.direction, Direction::Outgoing);
    assert_eq!(created.request.to.name, "central-infra");
    assert_eq!(commented, shown);
    assert_eq!(shown.thread.len(), 1);
    assert_eq!(shown.thread[0].body, "Which events?");
    assert_eq!(listed, [shown.request.clone()]);
    assert_eq!(shown.request.comments, 1);
}

#[test]
fn a_role_session_is_refused_every_request_call_and_pm_is_not() {
    let group = Group::device("engine-requests-role-session");
    let repo = group.repo("app");
    let device = group.open("app");
    let own = block_on(device.repository()).unwrap();
    let key = block_on(device.request_create(&own, new("central-infra", "Webhook")))
        .unwrap()
        .request
        .key;
    let started = block_on(Engine::session_start_with(&repo, group.options())).unwrap();
    let coder = block_on(group.open("app").as_session(started.session)).unwrap();
    let pairing = block_on(Engine::session_start_pairing_with(&repo, group.options())).unwrap();
    let pm = block_on(group.open("app").as_session(pairing.session)).unwrap();

    let refusals = [
        block_on(coder.repository()).map(drop),
        block_on(coder.request_create(&own, new("central-infra", "More"))).map(drop),
        block_on(coder.requests(&own, &RequestFilter::default())).map(drop),
        block_on(coder.request(&own, &key)).map(drop),
        block_on(coder.request_comment(&own, &key, "Hi")).map(drop),
    ];
    let from_pm = block_on(pm.requests(&own, &RequestFilter::default()));

    for refused in refusals {
        let refused = refused.unwrap_err();
        assert!(
            matches!(&refused, Error::Request(RequestError::RoleSession { .. })),
            "{refused:?}"
        );
        assert!(refused.to_string().contains("role session"), "{refused}");
    }
    assert!(
        !matches!(
            from_pm,
            Err(Error::Request(RequestError::RoleSession { .. }))
        ),
        "pm's session is no role session: {from_pm:?}"
    );
}
