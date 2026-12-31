//! NXS-160: creating, listing, showing and commenting on requests (RFC 0009, "The request",
//! "Addressed to a repository", "The thread", "Learning of a request", "Goals and ranking"). Two
//! repositories of one group share the device's database: `central-infra`, which created the
//! coordination space, and `app`, which joined it. Each acts for the repository of its checkout.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::goals::{self, GoalPlace, NewGoal};
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::requests::{
    self, Direction, NewRequest, RequestError, RequestFilter, RequestStatus,
};
use nexus_flow_store::space::init;
use nexus_flow_store::space_kind::SpaceKind;
use nexus_flow_store::tickets::{self, NewTicket};
use nocentraldb::{ObjectId, Reference, Value};

/// A test's folder: the data directory, and the two repositories of the group beside it.
struct Group {
    base: PathBuf,
    data: DataDir,
    coordination: SpaceId,
}

impl Group {
    fn new(test: &str) -> Group {
        let base = scratch(test);
        let data = data_dir(&base.join("data"));
        for folder in ["infra", "app"] {
            let repo = base.join(folder);
            fs::create_dir_all(&repo).unwrap();
            block_on(init(&repo, &data, keys(&data))).unwrap();
        }
        let mut infra =
            block_on(opened::repository(&base.join("infra"), &data, keys(&data))).unwrap();
        let created = block_on(requests::create(&mut infra, Some("central-infra"))).unwrap();
        drop(infra);
        let mut app = block_on(opened::repository(&base.join("app"), &data, keys(&data))).unwrap();
        block_on(requests::join(&mut app, created.coordination, Some("app"))).unwrap();
        Group {
            base,
            data,
            coordination: created.coordination,
        }
    }

    fn open(&self, folder: &str) -> Opened {
        block_on(opened::repository(
            &self.base.join(folder),
            &self.data,
            keys(&self.data),
        ))
        .unwrap()
    }

    fn repo(&self, folder: &str) -> PathBuf {
        self.base.join(folder)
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
        body: Some("The billing provider posts events.\n".to_owned()),
        goal: None,
    }
}

fn space_of(repo: &Path) -> String {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with("repository")).unwrap();
    line.split('"').nth(1).unwrap().to_owned()
}

#[test]
fn a_request_is_created_open_with_a_key_and_shown_with_its_body() {
    let group = Group::new("request-create");
    let app = group.open("app");
    let own = block_on(requests::own_repository(&app)).unwrap();

    let shown = block_on(requests::create_request(
        &app,
        &own,
        new(
            "central-infra",
            "A webhook endpoint for the billing provider",
        ),
    ))
    .unwrap();

    let request = &shown.request;
    assert_eq!(own.name, "app");
    assert_eq!(own.space, space_of(&group.repo("app")));
    assert_eq!(request.title, "A webhook endpoint for the billing provider");
    assert_eq!(request.from.name, "app");
    assert_eq!(request.to.name, "central-infra");
    assert_eq!(request.to.space, space_of(&group.repo("infra")));
    assert_eq!(request.direction, Direction::Outgoing);
    assert_eq!(request.status, RequestStatus::Open);
    assert_eq!(request.conflict, None);
    assert_eq!(request.goal, None);
    assert_eq!(request.comments, 0);
    assert!(request.key.ends_with(".1"), "{}", request.key);
    assert_eq!(request.id.len(), 32);
    assert_eq!(request.opened_at, request.status_at);
    assert!(request.opened_at.ends_with('Z'));
    assert!(!request.opened_by.is_empty());
    assert_eq!(shown.body, "The billing provider posts events.\n");
    assert!(shown.thread.is_empty());
    assert_eq!(shown.tickets, Some(Vec::new()));

    let again = block_on(requests::show_request(&app, &own, &request.key)).unwrap();
    assert_eq!(again, shown);
    let by_id = block_on(requests::show_request(&app, &own, &request.id)).unwrap();
    assert_eq!(by_id, shown);
}

#[test]
fn the_receiving_side_sees_the_request_incoming() {
    let group = Group::new("request-incoming");
    let app = group.open("app");
    let own = block_on(requests::own_repository(&app)).unwrap();
    let created = block_on(requests::create_request(
        &app,
        &own,
        new("central-infra", "Webhook"),
    ))
    .unwrap();
    drop(app);

    let infra = group.open("infra");
    let theirs = block_on(requests::own_repository(&infra)).unwrap();
    let shown = block_on(requests::show_request(
        &infra,
        &theirs,
        &created.request.key,
    ))
    .unwrap();

    assert_eq!(shown.request.direction, Direction::Incoming);
    assert_eq!(shown.request.id, created.request.id);
}

#[test]
fn a_request_to_a_repository_that_left_is_refused_and_nothing_is_written() {
    let group = Group::new("request-left");
    let mut infra = group.open("infra");
    block_on(requests::leave(&mut infra)).unwrap();
    drop(infra);
    let app = group.open("app");
    let own = block_on(requests::own_repository(&app)).unwrap();

    let refused = block_on(requests::create_request(
        &app,
        &own,
        new("central-infra", "Webhook"),
    ))
    .unwrap_err();

    assert!(
        matches!(&refused, RequestError::RepositoryLeft { name } if name == "central-infra"),
        "{refused:?}"
    );
    assert!(refused.to_string().contains("left"), "{refused}");
    let all = RequestFilter {
        all: true,
        ..RequestFilter::default()
    };
    assert!(block_on(requests::list_requests(&app, &own, &all))
        .unwrap()
        .is_empty());
}

#[test]
fn a_request_to_an_unknown_repository_or_with_no_title_is_refused() {
    let group = Group::new("request-refused");
    let app = group.open("app");
    let own = block_on(requests::own_repository(&app)).unwrap();

    let unknown = block_on(requests::create_request(
        &app,
        &own,
        new("nowhere", "Webhook"),
    ))
    .unwrap_err();
    let untitled = block_on(requests::create_request(
        &app,
        &own,
        new("central-infra", " "),
    ))
    .unwrap_err();
    let two_lines = block_on(requests::create_request(
        &app,
        &own,
        new("central-infra", "a\nb"),
    ))
    .unwrap_err();

    assert!(
        matches!(unknown, RequestError::Repository(_)),
        "{unknown:?}"
    );
    assert!(
        matches!(untitled, RequestError::Missing { field: "title" }),
        "{untitled:?}"
    );
    assert!(
        matches!(two_lines, RequestError::TitleNotOneLine),
        "{two_lines:?}"
    );
}

#[test]
fn a_request_names_the_goal_it_serves() {
    let group = Group::new("request-goal");
    let app = group.open("app");
    let own = block_on(requests::own_repository(&app)).unwrap();
    let goal = block_on(goals::add(
        &app,
        NewGoal {
            coordination: true,
            consumer: Some("central-infra".to_owned()),
            title: "Win 20 paying customers".to_owned(),
            focus: Some(GoalPlace::Last),
            ..NewGoal::default()
        },
    ))
    .unwrap();

    let mut asked = new("central-infra", "Webhook");
    asked.goal = Some(goal.key.clone());
    let shown = block_on(requests::create_request(&app, &own, asked)).unwrap();
    let mut wrong = new("central-infra", "Webhook");
    wrong.goal = Some("zz.99".to_owned());
    let refused = block_on(requests::create_request(&app, &own, wrong)).unwrap_err();

    let named = shown.request.goal.expect("the request names its goal");
    assert_eq!(named.id, goal.id);
    assert_eq!(named.title, "Win 20 paying customers");
    assert!(named.in_focus);
    assert!(
        matches!(&refused, RequestError::GoalNotFound { goal } if goal == "zz.99"),
        "{refused:?}"
    );
}

#[test]
fn list_gives_open_and_accepted_requests_of_the_repository_focus_goals_first_then_oldest() {
    let group = Group::new("request-list");
    let app = group.open("app");
    let own = block_on(requests::own_repository(&app)).unwrap();
    let goal = block_on(goals::add(
        &app,
        NewGoal {
            coordination: true,
            consumer: Some("central-infra".to_owned()),
            title: "In focus".to_owned(),
            focus: Some(GoalPlace::Last),
            ..NewGoal::default()
        },
    ))
    .unwrap();
    let later = block_on(goals::add(
        &app,
        NewGoal {
            coordination: true,
            consumer: Some("central-infra".to_owned()),
            title: "Later".to_owned(),
            ..NewGoal::default()
        },
    ))
    .unwrap();
    let first = block_on(requests::create_request(
        &app,
        &own,
        new("central-infra", "First"),
    ))
    .unwrap()
    .request;
    let mut serves_later = new("central-infra", "Serves a later goal");
    serves_later.goal = Some(later.key.clone());
    let second = block_on(requests::create_request(&app, &own, serves_later))
        .unwrap()
        .request;
    let mut serves_focus = new("central-infra", "Serves the goal in focus");
    serves_focus.goal = Some(goal.key.clone());
    let third = block_on(requests::create_request(&app, &own, serves_focus))
        .unwrap()
        .request;
    drop(app);
    let infra = group.open("infra");
    let theirs = block_on(requests::own_repository(&infra)).unwrap();
    let back = block_on(requests::create_request(
        &infra,
        &theirs,
        new("app", "Back"),
    ))
    .unwrap()
    .request;
    drop(infra);
    let app = group.open("app");

    let keys = |filter: &RequestFilter| -> Vec<String> {
        block_on(requests::list_requests(&app, &own, filter))
            .unwrap()
            .into_iter()
            .map(|r| r.key)
            .collect()
    };
    let everything = keys(&RequestFilter::default());
    let incoming = keys(&RequestFilter {
        direction: Some(Direction::Incoming),
        ..RequestFilter::default()
    });
    let outgoing = keys(&RequestFilter {
        direction: Some(Direction::Outgoing),
        ..RequestFilter::default()
    });
    let declined = keys(&RequestFilter {
        statuses: vec![RequestStatus::Declined],
        ..RequestFilter::default()
    });

    assert_eq!(
        everything,
        [
            third.key.clone(),
            first.key.clone(),
            second.key.clone(),
            back.key.clone()
        ]
    );
    assert_eq!(incoming, [back.key]);
    assert_eq!(outgoing, [third.key, first.key, second.key]);
    assert!(declined.is_empty());
}

#[test]
fn list_all_gives_the_requests_between_other_repositories_as_other() {
    let group = Group::new("request-list-all");
    let third = group.base.join("third");
    fs::create_dir_all(&third).unwrap();
    block_on(init(&third, &group.data, keys(&group.data))).unwrap();
    let mut opened = block_on(opened::repository(&third, &group.data, keys(&group.data))).unwrap();
    block_on(requests::join(
        &mut opened,
        group.coordination,
        Some("third"),
    ))
    .unwrap();
    drop(opened);
    let infra = group.open("infra");
    let theirs = block_on(requests::own_repository(&infra)).unwrap();
    let asked = block_on(requests::create_request(
        &infra,
        &theirs,
        new("third", "Elsewhere"),
    ))
    .unwrap()
    .request;
    drop(infra);
    let app = group.open("app");
    let own = block_on(requests::own_repository(&app)).unwrap();

    let mine = block_on(requests::list_requests(
        &app,
        &own,
        &RequestFilter::default(),
    ))
    .unwrap();
    let all = block_on(requests::list_requests(
        &app,
        &own,
        &RequestFilter {
            all: true,
            ..RequestFilter::default()
        },
    ))
    .unwrap();

    assert!(mine.is_empty());
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].key, asked.key);
    assert_eq!(all[0].direction, Direction::Other);
}

#[test]
fn a_comment_is_added_to_the_thread_in_order_and_counted() {
    let group = Group::new("request-comment");
    let app = group.open("app");
    let own = block_on(requests::own_repository(&app)).unwrap();
    let created = block_on(requests::create_request(
        &app,
        &own,
        new("central-infra", "Webhook"),
    ))
    .unwrap();
    let key = created.request.key.clone();

    block_on(requests::comment_request(&app, &own, &key, "Which events?")).unwrap();
    let shown = block_on(requests::comment_request(
        &app,
        &own,
        &key,
        "Paid and refunded.",
    ))
    .unwrap();
    let blank = block_on(requests::comment_request(&app, &own, &key, "  ")).unwrap_err();
    let unknown = block_on(requests::comment_request(&app, &own, "zz.9", "Hi")).unwrap_err();

    let bodies: Vec<&str> = shown.thread.iter().map(|e| e.body.as_str()).collect();
    assert_eq!(bodies, ["Which events?", "Paid and refunded."]);
    assert!(shown.thread.iter().all(|e| e.kind == "comment"
        && e.status.is_none()
        && e.author == created.request.opened_by
        && e.at.ends_with('Z')
        && e.id.len() == 32));
    assert!(shown.thread[0].at <= shown.thread[1].at);
    assert_eq!(shown.request.comments, 2);
    assert!(
        matches!(blank, RequestError::Missing { field: "body" }),
        "{blank:?}"
    );
    assert!(
        matches!(&unknown, RequestError::RequestNotFound { request } if request == "zz.9"),
        "{unknown:?}"
    );
}

#[test]
fn show_lists_the_repositorys_tickets_for_the_request_with_their_relation() {
    let group = Group::new("request-tickets");
    let app = group.open("app");
    let own = block_on(requests::own_repository(&app)).unwrap();
    let created = block_on(requests::create_request(
        &app,
        &own,
        new("central-infra", "Webhook"),
    ))
    .unwrap();
    let waiting = block_on(tickets::create(
        &app,
        NewTicket {
            kind: "feature".to_owned(),
            title: "Bill through the webhook".to_owned(),
            description: "Why".to_owned(),
            ..NewTicket::default()
        },
    ))
    .unwrap();
    let space: SpaceId = own.space.parse().unwrap();
    let ticket: ObjectId = waiting.id.parse().unwrap();
    let request: ObjectId = created.request.id.parse().unwrap();
    let coordination: nocentraldb::SpaceId = group.coordination.to_string().parse().unwrap();
    block_on(app.write(&space, |w| {
        w.update(
            "ticketsTicket",
            ticket,
            [(
                "request",
                Value::from(Reference::new(coordination, request)),
            )],
        )
    }))
    .unwrap();

    let shown = block_on(requests::show_request(&app, &own, &created.request.key)).unwrap();

    let listed = shown.tickets.expect("the repository space is held");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, waiting.id);
    assert_eq!(listed[0].title, "Bill through the webhook");
    assert_eq!(listed[0].relation, "waits");
    assert_eq!(listed[0].done, Some(false));
    assert_eq!(app.kind(&space), Some(SpaceKind::Repository));
}
