//! Proposals of a change to a rule (RFC 0013, "Changing a rule"): `propose` writes an open
//! `factoryProposal` into the repository space against the target's version as it stands, with a
//! key in the ticket-key form that shares the tag's counter with the tickets; `proposals` lists
//! them, `proposal` shows one with its diff against the current text; `decline` sets `declined`
//! with the reason, and `withdraw` sets `withdrawn`, by the proposer only. Only an open proposal
//! changes, and a proposal is never deleted.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::factory::change::{self, Edit};
use nexus_flow_store::factory::proposal::{
    self, needs_a_person, NewProposal, ProposalError, ProposalStatus,
};
use nexus_flow_store::factory::{read, record, version};
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::members::MemberKind;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::factory::{write_proposal, write_role, write_text};
use nexus_flow_store::tickets::{self, NewTicket};

struct Repo {
    base: PathBuf,
    repo: PathBuf,
    data: DataDir,
    factory: SpaceId,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let repo = base.join("repo");
        let data = data_dir(&base.join("data"));
        block_on(init(&repo, &data, keys(&data))).unwrap();
        let opened = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
        let factory = block_on(record::read(&opened)).unwrap().unwrap();
        drop(opened);
        let repo = Repo {
            base,
            repo,
            data,
            factory,
        };
        repo.in_factory(|o, f| {
            block_on(write_text(o, f, "config", CONFIG, "2026-12-28T10:00:00Z"));
            block_on(write_role(
                o,
                f,
                "coder",
                "prime:\n  genesis: full\n",
                "# Role: coder\n",
                "2026-12-28T10:00:00Z",
            ));
        });
        repo
    }

    fn opened(&self) -> Opened {
        block_on(opened::repository(&self.repo, &self.data, keys(&self.data))).unwrap()
    }

    fn in_factory(&self, write: impl FnOnce(&Opened, &SpaceId)) {
        let opened = block_on(opened::space(
            self.factory,
            None,
            &self.data,
            keys(&self.data),
        ))
        .unwrap();
        write(&opened, &self.factory);
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

const CONFIG: &str = "# Config\n\nOne.\n";

fn new(target: &str, markdown: &str) -> NewProposal {
    NewProposal {
        target: target.to_owned(),
        markdown: markdown.to_owned(),
        why: "The rule says too little.".to_owned(),
        ticket: None,
    }
}

fn ticket(opened: &Opened) -> String {
    block_on(tickets::create(
        opened,
        NewTicket {
            kind: "chore".to_owned(),
            title: "A ticket".to_owned(),
            description: "For the test.".to_owned(),
            ..Default::default()
        },
    ))
    .unwrap()
    .key
}

/// The number of a key in the ticket-key form, `<tag>.<number>`.
fn number(key: &str) -> u64 {
    key.rsplit('.').next().unwrap().parse().unwrap()
}

#[test]
fn a_proposal_is_written_open_against_the_version_as_it_stands() {
    let repo = Repo::new("factory-propose");
    let opened = repo.opened();

    let written = block_on(proposal::propose(
        &opened,
        new("config", "# Config\n\nTwo.\n"),
    ))
    .unwrap();

    assert_eq!(written.target, "config");
    assert_eq!(written.status, ProposalStatus::Open);
    assert_eq!(
        written.base_version.as_deref(),
        Some(version::of_text(CONFIG).as_str())
    );
    assert_eq!(written.body, "# Config\n\nTwo.\n");
    assert_eq!(written.why, "The rule says too little.");
    assert!(!written.created_by.is_empty());
    assert_eq!(number(&written.key), 1);
    let listed = block_on(proposal::proposals(&opened, None)).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].key, written.key);
}

#[test]
fn a_proposal_shares_the_tags_counter_with_the_tickets() {
    let repo = Repo::new("factory-propose-key");
    let opened = repo.opened();

    let first = ticket(&opened);
    let proposed = block_on(proposal::propose(
        &opened,
        new("config", "# Config\n\nTwo.\n"),
    ))
    .unwrap()
    .key;
    let after = ticket(&opened);

    assert_eq!(number(&first), 1);
    assert_eq!(
        number(&proposed),
        2,
        "after the ticket, in its tag's counter"
    );
    assert_eq!(
        number(&after),
        3,
        "a ticket after the proposal counts it too"
    );
    assert_eq!(
        first.split('.').next(),
        proposed.split('.').next(),
        "the same tag"
    );
}

#[test]
fn a_proposal_names_the_ticket_it_comes_from() {
    let repo = Repo::new("factory-propose-ticket");
    let opened = repo.opened();
    let key = ticket(&opened);

    let mut with = new("config", "# Config\n\nTwo.\n");
    with.ticket = Some(key.clone());
    let written = block_on(proposal::propose(&opened, with)).unwrap();

    assert_eq!(written.ticket.as_deref(), Some(key.as_str()));
    let mut unknown = new("config", "# Config\n\nThree.\n");
    unknown.ticket = Some("zz.99".to_owned());
    assert_eq!(
        block_on(proposal::propose(&opened, unknown))
            .unwrap_err()
            .code(),
        "key_not_found"
    );
}

#[test]
fn a_role_is_proposed_new_changed_or_retired() {
    let repo = Repo::new("factory-propose-role");
    let opened = repo.opened();

    let fresh = block_on(proposal::propose(
        &opened,
        new(
            "role:reviewer",
            "---\nprime:\n  genesis: full\n---\n\n# Role: reviewer\n",
        ),
    ))
    .unwrap();
    assert_eq!(fresh.base_version, None, "a new role has no base");

    let changed = block_on(proposal::propose(
        &opened,
        new(
            "role:coder",
            "---\nprime:\n  genesis: full\n---\n\n# Role: coder\n\nMore.\n",
        ),
    ))
    .unwrap();
    assert_eq!(
        changed.base_version.as_deref(),
        Some(version::of_role("prime:\n  genesis: full\n", "# Role: coder\n").as_str())
    );

    let retired = block_on(proposal::propose(&opened, new("retire-role:coder", ""))).unwrap();
    assert_eq!(retired.target, "retire-role:coder");
    assert_eq!(retired.base_version, changed.base_version);
}

#[test]
fn a_proposal_that_no_rule_could_take_is_refused() {
    let repo = Repo::new("factory-propose-refused");
    let opened = repo.opened();

    for (target, markdown, code) in [
        ("nonsense", "# A\n", "factory_target_invalid"),
        ("role:owner", "# Role: owner\n", "factory_target_invalid"),
        ("role:ci", "# Role: ci\n", "factory_target_invalid"),
        ("retire-role:nobody", "", "factory_part_missing"),
        (
            "role:reviewer",
            "---\nprime:\n  genesis: everything\n---\n\n# Role: reviewer\n",
            "invalid_prime_block",
        ),
        ("config", "", "factory_proposal_empty"),
    ] {
        let refused = block_on(proposal::propose(&opened, new(target, markdown)));
        assert_eq!(refused.unwrap_err().code(), code, "{target}");
    }
    let mut why = new("config", "# Config\n\nTwo.\n");
    why.why = "  ".to_owned();
    assert_eq!(
        block_on(proposal::propose(&opened, why))
            .unwrap_err()
            .code(),
        "validation"
    );
    assert!(
        block_on(proposal::proposals(&opened, None))
            .unwrap()
            .is_empty(),
        "nothing was written"
    );
}

#[test]
fn a_proposal_is_shown_with_its_diff_against_the_current_text() {
    let repo = Repo::new("factory-proposal-show");
    let opened = repo.opened();
    let key = block_on(proposal::propose(
        &opened,
        new("config", "# Config\n\nTwo.\n"),
    ))
    .unwrap()
    .key;

    let shown = block_on(proposal::proposal(&opened, &key)).unwrap();

    assert_eq!(shown.proposal.key, key);
    assert_eq!(
        shown.current_version.as_deref(),
        Some(version::of_text(CONFIG).as_str())
    );
    let diff = shown.diff.expect("the factory space is held");
    assert!(diff.contains("-One.") && diff.contains("+Two."), "{diff}");
    assert!(matches!(
        block_on(proposal::proposal(&opened, "zz.99")),
        Err(ProposalError::NotFound { .. })
    ));
}

#[test]
fn proposals_are_listed_by_status_oldest_first() {
    let repo = Repo::new("factory-proposals");
    let opened = repo.opened();
    let one = block_on(proposal::propose(
        &opened,
        new("config", "# Config\n\nTwo.\n"),
    ))
    .unwrap()
    .key;
    let two = block_on(proposal::propose(
        &opened,
        new("config", "# Config\n\nThree.\n"),
    ))
    .unwrap()
    .key;
    block_on(proposal::decline(&opened, &one, "Not now.")).unwrap();

    let all: Vec<String> = block_on(proposal::proposals(&opened, None))
        .unwrap()
        .into_iter()
        .map(|p| p.key)
        .collect();
    let open: Vec<String> = block_on(proposal::proposals(&opened, Some(ProposalStatus::Open)))
        .unwrap()
        .into_iter()
        .map(|p| p.key)
        .collect();

    assert_eq!(all, [one.clone(), two.clone()]);
    assert_eq!(open, [two]);
}

#[test]
fn a_person_declines_an_open_proposal_with_the_reason() {
    let repo = Repo::new("factory-decline");
    let opened = repo.opened();
    let key = block_on(proposal::propose(
        &opened,
        new("config", "# Config\n\nTwo.\n"),
    ))
    .unwrap()
    .key;

    let declined = block_on(proposal::decline(&opened, &key, "Not now.")).unwrap();

    assert_eq!(declined.status, ProposalStatus::Declined);
    assert_eq!(declined.status_comment.as_deref(), Some("Not now."));
    assert!(declined.status_at.is_some() && declined.status_by.is_some());
    assert_eq!(
        block_on(proposal::decline(&opened, &key, "Again."))
            .unwrap_err()
            .code(),
        "factory_proposal_not_open"
    );
    assert_eq!(
        block_on(proposal::withdraw(&opened, &key))
            .unwrap_err()
            .code(),
        "factory_proposal_not_open"
    );
    let key = block_on(proposal::propose(
        &opened,
        new("config", "# Config\n\nThree.\n"),
    ))
    .unwrap()
    .key;
    assert_eq!(
        block_on(proposal::decline(&opened, &key, " "))
            .unwrap_err()
            .code(),
        "validation",
        "a decline gives its reason"
    );
}

#[test]
fn only_the_proposer_withdraws() {
    let repo = Repo::new("factory-withdraw");
    let opened = repo.opened();
    let mine = block_on(proposal::propose(
        &opened,
        new("config", "# Config\n\nTwo.\n"),
    ))
    .unwrap()
    .key;
    block_on(write_proposal(
        &opened,
        "zz.7",
        "config",
        "open",
        "2026-12-28T12:00:00Z",
    ));

    let withdrawn = block_on(proposal::withdraw(&opened, &mine)).unwrap();

    assert_eq!(withdrawn.status, ProposalStatus::Withdrawn);
    assert_eq!(
        block_on(proposal::withdraw(&opened, "zz.7"))
            .unwrap_err()
            .code(),
        "not_the_proposer"
    );
}

#[test]
fn only_a_persons_device_changes_a_rule() {
    assert!(needs_a_person(MemberKind::Device).is_ok());
    for kind in [MemberKind::Agent, MemberKind::SubAgent] {
        assert_eq!(
            needs_a_person(kind).unwrap_err().code(),
            "factory_change_needs_a_person"
        );
    }
}

#[test]
fn a_text_that_holds_html_is_refused_with_its_line_and_nothing_is_written() {
    // NoCentralDB keeps HTML out of rich text (NOC-588, NOC-1053): a factory text holds none, so
    // propose and edit refuse it with the first line that holds it, before writing.
    let repo = Repo::new("factory-propose-html");
    let opened = repo.opened();

    for (markdown, line) in [
        ("# Config\n\n<!-- to fill in -->\n", 3),
        ("# Config\n\nOne <b>bold</b> word.\n", 3),
        ("# Config\n\nOne.\n\n<div>\nTwo.\n</div>\n", 5),
    ] {
        let refused = block_on(proposal::propose(&opened, new("config", markdown))).unwrap_err();
        assert_eq!(refused.code(), "factory_text_has_html", "{markdown}");
        assert!(
            matches!(refused, ProposalError::HasHtml { line: l, .. } if l == line),
            "{markdown}: {refused:?}"
        );
        assert!(
            refused.to_string().contains(&format!("line {line}")),
            "{refused}"
        );
        let edited = block_on(change::edit(
            &opened,
            Edit {
                target: "config".to_owned(),
                markdown: markdown.to_owned(),
                why: "Ours.".to_owned(),
                ticket: None,
                base_version: None,
            },
        ))
        .unwrap_err();
        assert_eq!(edited.code(), "factory_text_has_html", "{markdown}");
    }
    let role = "---\nprime:\n  genesis: full\n---\n\n# Role: coder\n\n<!-- later -->\n";
    let refused = block_on(proposal::propose(&opened, new("role:coder", role))).unwrap_err();
    assert!(
        matches!(refused, ProposalError::HasHtml { line: 8, .. }),
        "{refused:?}"
    );
    assert!(
        block_on(proposal::proposals(&opened, None))
            .unwrap()
            .is_empty(),
        "nothing was written"
    );
    let history = block_on(read::history(&opened, "config")).unwrap();
    assert_eq!(history.changes.len(), 1, "the edit wrote nothing");

    // Angle brackets in code and an autolink are no HTML.
    let plain = "# Config\n\nRun `nxs factory show <part>`.\n\n```\n<b>\n```\n\nSee <https://example.invalid>.\n";
    block_on(proposal::propose(&opened, new("config", plain))).unwrap();
}
