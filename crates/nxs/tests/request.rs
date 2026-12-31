//! NXS-160: `nxs request create`, `list`, `show` and `comment` (RFC 0009, "Public surfaces this
//! RFC brings"). Each acts for the repository `nexus-flow.toml` names and prints what its `Engine`
//! counterpart returns for that repository: `create` and `comment` print the request as `show`
//! does. JSON by default, Markdown with `--md`, and the same local copy prints the same bytes as
//! the golden files. A request to a repository that left is refused with `conflict`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{block_on, json, options, scratch, stdout};
use nexus_flow_facade::{Engine, Request, RequestDetail, RequestFilter, RequestStatus};
use serde_json::{json, Value};

/// Two repositories of one group, run by the device of `data/`: `infra`, named `central-infra`,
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
            fs::create_dir_all(group.repo(folder)).unwrap();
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

    fn repo(&self, folder: &str) -> PathBuf {
        self.base.join(folder)
    }

    fn nxs(&self, folder: &str, args: &[&str]) -> nxs::Outcome {
        self.nxs_with_stdin(folder, args, "")
    }

    fn nxs_with_stdin(&self, folder: &str, args: &[&str], stdin: &str) -> nxs::Outcome {
        let data = self.base.join("data");
        let argv = std::iter::once("nxs").chain(args.iter().copied());
        nxs::run_with_stdin(
            argv,
            &self.repo(folder),
            || Ok(options(&data)),
            &mut stdin.as_bytes(),
        )
    }

    fn engine(&self, folder: &str) -> Engine {
        block_on(Engine::open_with(
            &self.repo(folder),
            options(&self.base.join("data")),
        ))
        .unwrap()
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn space_of(repo: &Path) -> String {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with("repository")).unwrap();
    line.split('"').nth(1).unwrap().to_owned()
}

fn error(out: &nxs::Outcome) -> (String, String) {
    assert_eq!(out.code, 1, "{}", stdout(out));
    let error = &json(out)["error"];
    (
        error["kind"].as_str().unwrap().to_owned(),
        error["msg"].as_str().unwrap().to_owned(),
    )
}

/// A request as `nxs request list` prints it, from what the seam returns.
fn listed(request: &Request) -> Value {
    let repository = |r: &nexus_flow_facade::Repository| json!({ "name": r.name, "space": r.space, "left": r.left, "ticket_link": r.ticket_link });
    json!({
        "id": request.id,
        "key": request.key,
        "title": request.title,
        "from": repository(&request.from),
        "to": repository(&request.to),
        "direction": request.direction.as_str(),
        "status": request.status.as_str(),
        "conflict": request.conflict,
        "goal": request.goal.as_ref().map(|g| json!({
            "id": g.id, "title": g.title, "in_focus": g.in_focus
        })),
        "opened_by": request.opened_by,
        "opened_at": request.opened_at,
        "status_at": request.status_at,
        "comments": request.comments,
    })
}

/// A request as `nxs request show` prints it, from what the seam returns.
fn shown(detail: &RequestDetail) -> Value {
    let mut value = listed(&detail.request);
    let object = value.as_object_mut().unwrap();
    object.insert("body".to_owned(), json!(detail.body));
    object.insert(
        "thread".to_owned(),
        json!(detail
            .thread
            .iter()
            .map(|e| json!({
                "id": e.id,
                "kind": e.kind,
                "status": e.status.map(RequestStatus::as_str),
                "body": e.body,
                "author": e.author,
                "at": e.at,
            }))
            .collect::<Vec<_>>()),
    );
    object.insert(
        "tickets".to_owned(),
        json!(detail.tickets.as_ref().map(|tickets| tickets
            .iter()
            .map(|t| json!({
                "id": t.id,
                "title": t.title,
                "relation": t.relation,
                "done": t.done,
                "on_main": t.on_main,
            }))
            .collect::<Vec<_>>())),
    );
    value
}

#[test]
fn create_prints_the_request_as_show_and_its_engine_counterpart_give_it() {
    let group = Group::new("request-create");
    fs::write(group.repo("app").join("webhook.md"), "Events: paid.\n").unwrap();

    let out = group.nxs(
        "app",
        &[
            "request",
            "create",
            "--to",
            "central-infra",
            "--title",
            "A webhook endpoint",
            "--body-file",
            "webhook.md",
        ],
    );

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let printed = json(&out);
    let key = printed["key"].as_str().unwrap();
    let engine = group.engine("app");
    let own = block_on(engine.repository()).unwrap();
    let detail = block_on(engine.request(&own, key)).unwrap();
    assert_eq!(printed, shown(&detail));
    assert_eq!(printed["body"], "Events: paid.\n");
    assert_eq!(printed["direction"], "outgoing");
    assert_eq!(printed["status"], "open");
    assert_eq!(printed["tickets"], json!([]));
}

#[test]
fn the_body_comes_from_stdin_with_a_dash() {
    let group = Group::new("request-create-stdin");

    let out = group.nxs_with_stdin(
        "app",
        &[
            "request",
            "create",
            "--to",
            "central-infra",
            "--title",
            "Webhook",
            "--body",
            "-",
        ],
        "From stdin.\n",
    );

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(json(&out)["body"], "From stdin.\n");
}

#[test]
fn list_show_and_comment_print_what_their_engine_counterparts_give() {
    let group = Group::new("request-parity");
    let created = group.nxs(
        "app",
        &[
            "request",
            "create",
            "--to",
            "central-infra",
            "--title",
            "Webhook",
        ],
    );
    let key = json(&created)["key"].as_str().unwrap().to_owned();

    let commented = group.nxs("infra", &["request", "comment", &key, "--body", "Which?"]);
    let shown_out = group.nxs("infra", &["request", "show", &key]);
    let listed_out = group.nxs("infra", &["request", "list"]);
    let incoming = group.nxs("infra", &["request", "list", "--incoming"]);
    let outgoing = group.nxs("infra", &["request", "list", "--outgoing"]);
    let done = group.nxs("infra", &["request", "list", "--status", "done"]);
    let all = group.nxs("app", &["request", "list", "--all", "--status", "open"]);

    let engine = group.engine("infra");
    let own = block_on(engine.repository()).unwrap();
    let detail = block_on(engine.request(&own, &key)).unwrap();
    let requests = block_on(engine.requests(&own, &RequestFilter::default())).unwrap();
    assert_eq!(commented.code, 0, "{}", stdout(&commented));
    assert_eq!(json(&commented), shown(&detail));
    assert_eq!(json(&shown_out), shown(&detail));
    assert_eq!(detail.thread.len(), 1);
    assert_eq!(json(&shown_out)["direction"], "incoming");
    let rows: Vec<Value> = requests.iter().map(listed).collect();
    assert_eq!(json(&listed_out), json!(rows));
    assert_eq!(json(&incoming), json!(rows));
    assert_eq!(json(&outgoing), json!([]));
    assert_eq!(json(&done), json!([]));
    assert_eq!(json(&all).as_array().unwrap().len(), 1);
    assert_eq!(json(&all)[0]["direction"], "outgoing");
}

#[test]
fn a_request_to_a_repository_that_left_is_conflict_and_an_unknown_one_not_found() {
    let group = Group::new("request-left");
    let left = group.nxs("infra", &["space", "leave-coordination"]);
    assert_eq!(left.code, 0, "{}", stdout(&left));

    let refused = group.nxs(
        "app",
        &[
            "request",
            "create",
            "--to",
            "central-infra",
            "--title",
            "Webhook",
        ],
    );
    let unknown = group.nxs(
        "app",
        &["request", "create", "--to", "nowhere", "--title", "Webhook"],
    );
    let missing = group.nxs("app", &["request", "show", "zz.9"]);

    let (kind, msg) = error(&refused);
    assert_eq!(kind, "conflict");
    assert!(
        msg.contains("central-infra") && msg.contains("left"),
        "{msg}"
    );
    assert_eq!(error(&unknown).0, "not_found");
    assert_eq!(error(&missing).0, "not_found");
    assert_eq!(
        json(&group.nxs("app", &["request", "list", "--all"])),
        json!([])
    );
}

/// The golden file `name`, with what each run draws anew filled in.
fn golden(name: &str, fills: &[(&str, &str)]) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    let mut text = fs::read_to_string(path).unwrap();
    for (placeholder, value) in fills {
        text = text.replace(placeholder, value);
    }
    text
}

#[test]
fn the_same_local_copy_prints_the_same_bytes_as_the_golden_files() {
    let group = Group::new("request-golden");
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
            "Events: paid, refunded.",
        ],
    );
    let key = json(&created)["key"].as_str().unwrap().to_owned();
    group.nxs(
        "app",
        &["request", "comment", &key, "--body", "Which events?"],
    );

    let show = group.nxs("app", &["request", "show", &key]);
    let show_again = group.nxs("app", &["request", "show", &key]);
    let show_md = group.nxs("app", &["request", "show", &key, "--md"]);
    let list = group.nxs("app", &["request", "list"]);
    let list_md = group.nxs("app", &["request", "list", "--md"]);

    let printed = json(&show);
    let text = |v: &Value| v.as_str().unwrap().to_owned();
    let (id, member, at) = (
        text(&printed["id"]),
        text(&printed["opened_by"]),
        text(&printed["opened_at"]),
    );
    let entry = &printed["thread"][0];
    let (entry_id, entry_at) = (text(&entry["id"]), text(&entry["at"]));
    let (infra, app) = (space_of(&group.repo("infra")), space_of(&group.repo("app")));
    let fills = [
        ("<entry-id>", entry_id.as_str()),
        ("<entry-at>", entry_at.as_str()),
        ("<id>", id.as_str()),
        ("<key>", key.as_str()),
        ("<member>", member.as_str()),
        ("<at>", at.as_str()),
        ("<infra>", infra.as_str()),
        ("<app>", app.as_str()),
    ];
    assert_eq!(stdout(&show), stdout(&show_again));
    assert_eq!(stdout(&show), golden("request-show.json", &fills));
    assert_eq!(stdout(&show_md), golden("request-show.md", &fills));
    assert_eq!(stdout(&list), golden("request-list.json", &fills));
    assert_eq!(stdout(&list_md), golden("request-list.md", &fills));
}
