//! The mark of the rules on what comes back to the owner in the space (RFC 0004, "The mark in the
//! space"; NXS-439): `Engine::genesis_copy` writes the line `<!-- nexus-flow: owner-rules -->` as
//! a `nexusFlowOwnerRules` node, in the first document and in anchored edits, and the node reads
//! back as exactly that line, in `Engine::genesis` and in the working tree's file. The rules the
//! merge gate reads are the same before and after a round trip through the space, both ways.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{block_on, keys, options, scratch};
use nexus_flow_facade::{Engine, GenesisFile, GenesisSpace};
use nexus_flow_merge_gate::genesis_rules::{read_genesis_rules, GenesisRule};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::genesis::{body_in_space, edit_in_space};

const GENESIS: &str = "factory/GENESIS.md";
const MARK: &str = "<!-- nexus-flow: owner-rules -->";
const NODE: &str = "<nexusFlowOwnerRules></nexusFlowOwnerRules>";
/// A GENESIS with the mark directly above its list, with no blank line between them, as
/// `templates/genesis` writes it.
const FIRST: &str = "# GENESIS\n\nWe build nxs.\n\n## Back to me\n\nThese come back to me.\n\n<!-- nexus-flow: owner-rules -->\n- Anything a user sees first.\n- A new dependency.\n\n## Limits\n\nNone yet.\n";

struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str, genesis: &str) -> Repo {
        let base = scratch(test);
        let setup = options(&base.join("data"));
        block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
        let repo = Repo { base };
        repo.git(&["init", "-q", "-b", "main"]);
        repo.commit(genesis, "Start");
        repo
    }

    fn repo(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn commit(&self, text: &str, title: &str) {
        let path = self.repo().join(GENESIS);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", title]);
    }

    fn file(&self) -> String {
        fs::read_to_string(self.repo().join(GENESIS)).unwrap()
    }

    fn git(&self, args: &[&str]) -> String {
        git(&self.repo(), args)
    }

    fn engine(&self) -> Engine {
        block_on(Engine::open_with(
            &self.repo(),
            options(&self.base.join("data")),
        ))
        .unwrap()
    }

    fn opened(&self) -> Opened {
        let data = options(&self.base.join("data")).data;
        block_on(opened::repository(&self.repo(), &data, keys(&data))).unwrap()
    }

    /// GENESIS as `Engine::genesis` gives it.
    fn genesis(&self) -> String {
        block_on(self.engine().genesis())
            .unwrap()
            .expect("the space holds GENESIS")
            .markdown
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// The rules the merge gate reads from `text`.
fn rules(text: &str) -> Vec<GenesisRule> {
    read_genesis_rules(Some(text)).expect("the rules read")
}

#[test]
fn the_mark_becomes_the_node_in_the_body_and_reads_back_as_the_mark() {
    let repo = Repo::new("genesis-mark-first", FIRST);

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.space, GenesisSpace::Written);
    let body = block_on(body_in_space(&repo.opened()));
    assert_eq!(body.matches(NODE).count(), 1, "{body}");
    assert!(!body.contains("<!--"), "{body}");
    let genesis = repo.genesis();
    assert_eq!(genesis.matches(MARK).count(), 1, "{genesis}");
    assert!(!genesis.contains(NODE), "{genesis}");
    assert_eq!(rules(&genesis), rules(FIRST));
    assert_eq!(rules(&genesis).len(), 2);
    assert_eq!(copied.file, GenesisFile::Current);
    assert_eq!(repo.file(), FIRST);
}

#[test]
fn an_edit_in_the_space_next_to_the_mark_comes_back_with_the_mark_byte_for_byte() {
    let repo = Repo::new("genesis-mark-edit", FIRST);
    block_on(repo.engine().genesis_copy()).unwrap();
    block_on(edit_in_space(
        &repo.opened(),
        "These come back to me.",
        "These come back to me, always.",
    ));

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.file, GenesisFile::Written);
    let file = repo.file();
    assert_eq!(
        file,
        FIRST.replace("These come back to me.", "These come back to me, always.")
    );
    assert_eq!(rules(&file), rules(FIRST));
    assert_eq!(rules(&repo.genesis()), rules(FIRST));
}

#[test]
fn an_edit_in_the_space_of_a_rule_reaches_the_rules_the_gate_reads() {
    let repo = Repo::new("genesis-mark-rule", FIRST);
    block_on(repo.engine().genesis_copy()).unwrap();
    block_on(edit_in_space(
        &repo.opened(),
        "A new dependency.",
        "A new dependency or a pin move.",
    ));

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.file, GenesisFile::Written);
    let edited = FIRST.replace("A new dependency.", "A new dependency or a pin move.");
    assert_eq!(rules(&repo.file()), rules(&edited));
    assert!(repo.file().contains(&format!("\n{MARK}\n")));
    assert!(!repo.file().contains(NODE));
}

#[test]
fn a_change_on_the_base_branch_that_adds_the_mark_writes_the_node_as_an_edit() {
    let without = FIRST.replace(&format!("{MARK}\n"), "");
    let repo = Repo::new("genesis-mark-added", &without);
    block_on(repo.engine().genesis_copy()).unwrap();
    assert!(!block_on(body_in_space(&repo.opened())).contains(NODE));
    repo.commit(FIRST, "Mark the rules");

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.space, GenesisSpace::Written);
    assert_eq!(
        block_on(body_in_space(&repo.opened()))
            .matches(NODE)
            .count(),
        1
    );
    assert_eq!(rules(&repo.genesis()), rules(FIRST));
    assert_eq!(copied.file, GenesisFile::Current);
    assert_eq!(repo.file(), FIRST);
}

#[test]
fn a_change_on_the_base_branch_that_drops_the_mark_drops_the_node() {
    let repo = Repo::new("genesis-mark-dropped", FIRST);
    block_on(repo.engine().genesis_copy()).unwrap();
    let without = FIRST.replace(&format!("{MARK}\n"), "");
    repo.commit(&without, "Unmark the rules");

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.space, GenesisSpace::Written);
    assert!(!block_on(body_in_space(&repo.opened())).contains(NODE));
    assert!(!repo.genesis().contains(MARK));
}

#[test]
fn the_mark_in_a_fenced_code_block_stays_code() {
    let text = format!("# GENESIS\n\nThe mark reads:\n\n```markdown\n{MARK}\n```\n");
    let repo = Repo::new("genesis-mark-fenced", &text);

    let copied = block_on(repo.engine().genesis_copy()).unwrap();

    assert_eq!(copied.space, GenesisSpace::Written);
    assert!(!block_on(body_in_space(&repo.opened())).contains(NODE));
    assert_eq!(repo.genesis(), text.trim_end());
}
