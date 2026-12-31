//! Accepting a proposal and editing a rule directly (RFC 0013, "Changing a rule"): `accept` runs
//! a three-way merge of the proposal's body onto the target as it stands, block by block, with the
//! proposal's base as the common base; a block changed both by the proposal and since its base is
//! a conflict, which refuses and changes nothing. Without one, it writes the edit and the
//! `factoryChange` into the factory space together, then sets the proposal `accepted`; should that
//! last step fail, the next listing of the proposals on a person's device sets it. `edit` writes a
//! person's text with a `factoryChange` and no proposal.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::factory::change::{self, Edit};
use nexus_flow_store::factory::proposal::{self, NewProposal, ProposalStatus};
use nexus_flow_store::factory::{read, record, version};
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::factory::{write_accepted_change, write_role, write_text};

struct Repo {
    base: PathBuf,
    repo: PathBuf,
    data: DataDir,
    factory: SpaceId,
}

impl Repo {
    fn new(test: &str, config: &str) -> Repo {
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
        let opened = block_on(opened::space(
            repo.factory,
            None,
            &repo.data,
            keys(&repo.data),
        ))
        .unwrap();
        block_on(write_text(
            &opened,
            &repo.factory,
            "config",
            config,
            "2026-12-28T10:00:00Z",
        ));
        block_on(write_role(
            &opened,
            &repo.factory,
            "coder",
            "prime:\n  genesis: full\n",
            "# Role: coder\n\nCode.\n",
            "2026-12-28T10:00:00Z",
        ));
        drop(opened);
        repo
    }

    fn opened(&self) -> Opened {
        block_on(opened::repository(&self.repo, &self.data, keys(&self.data))).unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

const CONFIG: &str = "# Config\n\nOne.\n\nTwo.\n";

fn propose(opened: &Opened, target: &str, markdown: &str) -> String {
    block_on(proposal::propose(
        opened,
        NewProposal {
            target: target.to_owned(),
            markdown: markdown.to_owned(),
            why: "Better.".to_owned(),
            ticket: None,
        },
    ))
    .unwrap()
    .key
}

fn edit(opened: &Opened, target: &str, markdown: &str) {
    block_on(change::edit(
        opened,
        Edit {
            target: target.to_owned(),
            markdown: markdown.to_owned(),
            why: "A person's edit.".to_owned(),
            ticket: None,
            base_version: None,
        },
    ))
    .unwrap();
}

fn current(opened: &Opened, target: &str) -> String {
    block_on(read::part(opened, target, None)).unwrap().markdown
}

#[test]
fn an_accepted_proposal_is_written_into_the_part_with_its_change() {
    let repo = Repo::new("factory-accept", CONFIG);
    let opened = repo.opened();
    let key = propose(&opened, "config", "# Config\n\nUno.\n\nTwo.\n");

    let accepted = block_on(change::accept(&opened, &key)).unwrap();

    assert_eq!(accepted.status, ProposalStatus::Accepted);
    assert!(accepted.status_by.is_some());
    assert_eq!(current(&opened, "config"), "# Config\n\nUno.\n\nTwo.\n");
    let history = block_on(read::history(&opened, "config")).unwrap();
    assert!(
        !history.unrecorded,
        "the change records the text as written"
    );
    let newest = &history.changes[0];
    assert_eq!(newest.proposal.as_deref(), Some(key.as_str()));
    assert_eq!(
        newest.previous.as_deref(),
        Some(version::of_text(CONFIG).as_str())
    );
    assert_eq!(
        newest.version,
        version::of_text("# Config\n\nUno.\n\nTwo.\n")
    );
    assert_eq!(newest.why, "Better.");
    assert_eq!(newest.source, "person");
    assert!(!newest.gap);
    assert_eq!(
        block_on(change::accept(&opened, &key)).unwrap_err().code(),
        "factory_proposal_not_open"
    );
}

#[test]
fn a_change_made_since_the_base_is_kept() {
    let repo = Repo::new("factory-accept-merge", CONFIG);
    let opened = repo.opened();
    let key = propose(&opened, "config", "# Config\n\nUno.\n\nTwo.\n");
    edit(&opened, "config", "# Config\n\nOne.\n\nDos.\n");

    block_on(change::accept(&opened, &key)).unwrap();

    assert_eq!(current(&opened, "config"), "# Config\n\nUno.\n\nDos.\n");
    assert!(
        !block_on(read::history(&opened, "config"))
            .unwrap()
            .unrecorded
    );
}

#[test]
fn a_block_changed_both_ways_is_a_conflict_that_changes_nothing() {
    let repo = Repo::new("factory-accept-conflict", CONFIG);
    let opened = repo.opened();
    let key = propose(&opened, "config", "# Config\n\nUno.\n\nTwo.\n");
    edit(&opened, "config", "# Config\n\nEins.\n\nTwo.\n");

    let refused = block_on(change::accept(&opened, &key)).unwrap_err();

    assert_eq!(refused.code(), "conflict");
    assert!(
        refused.to_string().contains("Eins."),
        "it names the block: {refused}"
    );
    assert_eq!(current(&opened, "config"), "# Config\n\nEins.\n\nTwo.\n");
    let open = block_on(proposal::proposals(&opened, Some(ProposalStatus::Open))).unwrap();
    assert_eq!(open.len(), 1, "the proposal stays open");
}

#[test]
fn a_role_is_created_changed_and_retired_by_accepting_proposals() {
    let repo = Repo::new("factory-accept-role", CONFIG);
    let opened = repo.opened();

    let new = propose(&opened, "role:reviewer", "# Role: reviewer\n\nReview.\n");
    block_on(change::accept(&opened, &new)).unwrap();
    assert_eq!(
        current(&opened, "role:reviewer"),
        "# Role: reviewer\n\nReview.\n"
    );

    let changed = propose(
        &opened,
        "role:coder",
        "---\nprime:\n  genesis: none\n---\n\n# Role: coder\n\nCode well.\n",
    );
    block_on(change::accept(&opened, &changed)).unwrap();
    assert_eq!(
        current(&opened, "role:coder"),
        "---\nprime:\n  genesis: none\n---\n\n# Role: coder\n\nCode well.\n"
    );
    assert!(
        !block_on(read::history(&opened, "role:coder"))
            .unwrap()
            .unrecorded
    );

    let retired = propose(&opened, "retire-role:reviewer", "");
    block_on(change::accept(&opened, &retired)).unwrap();
    let targets: Vec<String> = block_on(read::parts(&opened))
        .unwrap()
        .into_iter()
        .map(|p| p.target)
        .collect();
    assert_eq!(
        targets,
        ["config", "role:coder"],
        "a retired role is no part"
    );
}

#[test]
fn a_prime_block_changed_both_ways_is_a_conflict() {
    let repo = Repo::new("factory-accept-prime", CONFIG);
    let opened = repo.opened();
    let key = propose(
        &opened,
        "role:coder",
        "---\nprime:\n  genesis: none\n---\n\n# Role: coder\n\nCode.\n",
    );
    edit(
        &opened,
        "role:coder",
        "---\nprime:\n  genesis: pointer\n---\n\n# Role: coder\n\nCode.\n",
    );

    assert_eq!(
        block_on(change::accept(&opened, &key)).unwrap_err().code(),
        "conflict"
    );
}

#[test]
fn a_person_edits_a_rule_directly() {
    let repo = Repo::new("factory-edit", CONFIG);
    let opened = repo.opened();

    edit(&opened, "config", "# Config\n\nOne.\n\nTwo.\n\nThree.\n");
    edit(&opened, "factory", "# Factory\n");

    assert_eq!(
        current(&opened, "config"),
        "# Config\n\nOne.\n\nTwo.\n\nThree.\n"
    );
    assert_eq!(current(&opened, "factory"), "# Factory\n");
    let history = block_on(read::history(&opened, "config")).unwrap();
    assert_eq!(history.changes[0].proposal, None);
    assert_eq!(history.changes[0].why, "A person's edit.");
    assert!(!history.unrecorded);
    for (target, markdown, code) in [
        ("config", "", "factory_proposal_empty"),
        ("nonsense", "# A\n", "factory_target_invalid"),
        ("retire-role:coder", "", "factory_target_invalid"),
    ] {
        let refused = block_on(change::edit(
            &opened,
            Edit {
                target: target.to_owned(),
                markdown: markdown.to_owned(),
                why: "W.".to_owned(),
                ticket: None,
                base_version: None,
            },
        ));
        assert_eq!(refused.unwrap_err().code(), code, "{target}");
    }
}

#[test]
fn an_accepted_change_whose_proposal_stayed_open_sets_it_at_the_next_listing() {
    let repo = Repo::new("factory-accept-repair", CONFIG);
    let opened = repo.opened();
    let key = propose(&opened, "config", "# Config\n\nUno.\n\nTwo.\n");
    let factory = block_on(opened::space(
        repo.factory,
        None,
        &repo.data,
        keys(&repo.data),
    ))
    .unwrap();
    block_on(write_accepted_change(
        &opened,
        &factory,
        &repo.factory,
        &key,
    ));
    drop(factory);

    let listed = block_on(proposal::proposals(&opened, None)).unwrap();

    assert_eq!(listed[0].status, ProposalStatus::Accepted);
    assert_eq!(
        block_on(proposal::proposals(&opened, Some(ProposalStatus::Open)))
            .unwrap()
            .len(),
        0
    );
}

const TABLE: &str = "# Config\n\nThe values.\n\n| Setting | Value |\n| --- | --- |\n| Lanes | 2 |\n| Expedite lanes | 1 |\n";

#[test]
fn a_rule_that_holds_a_table_is_edited_and_a_proposal_to_it_accepted() {
    // NoCentralDB's core edits no body that holds a table from Markdown yet; the text is then
    // written whole, with its change, and reads back as written.
    let repo = Repo::new("factory-accept-table", TABLE);
    let opened = repo.opened();
    let lanes = TABLE.replace("| Lanes | 2 |", "| Lanes | 3 |");
    edit(&opened, "config", &lanes);
    assert_eq!(current(&opened, "config"), lanes);

    let shorter = "# Config\n\nThe values.\n\n| Setting | Value |\n| --- | --- |\n| Lanes | 3 |\n";
    let key = propose(&opened, "config", shorter);
    block_on(change::accept(&opened, &key)).unwrap();
    assert_eq!(current(&opened, "config"), shorter);
    let history = block_on(read::history(&opened, "config")).unwrap();
    assert!(!history.unrecorded, "every write has its change");
    assert_eq!(history.changes[0].proposal.as_deref(), Some(key.as_str()));
}
