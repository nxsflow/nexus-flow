//! `engine.factory_install(repository, update)` (RFC 0013, "Installing the shipped defaults"):
//! the seam's counterpart of `nxs factory install`, which installs the defaults `nxs` embeds from
//! `templates/factory/` into the repository's factory space, each with RFC 0006's states, and the
//! merge gate's workflow into `.github/workflows/` of the checkout, the one file it still writes.
//! `init` runs it as its last step, after it created the factory space.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{block_on, options, scratch};
use nexus_flow_facade::install::factory::Defaults;
use nexus_flow_facade::install::shipped::{Shipped, State};
use nexus_flow_facade::install::space::{PartReport, Report};
use nexus_flow_facade::{init_with, Engine, FactoryEdit, NewFactoryProposal, Options};

/// The shipped defaults in nexus-flow's source tree.
fn templates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/factory")
}

/// Every file under `dir`, relative to it with `/`, in bytewise order.
fn tree(dir: &Path) -> Vec<String> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(base, &path, out);
            } else {
                let rel = path.strip_prefix(base).unwrap();
                out.push(rel.to_str().unwrap().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

// --- the embedded defaults -----------------------------------------------------------------------

#[test]
fn the_embedded_defaults_are_the_files_in_templates_factory() {
    let defaults = Defaults::embedded();
    let on_disk = fs::read_to_string(templates().join("shipped.toml")).unwrap();
    assert_eq!(defaults.shipped(), &Shipped::parse(&on_disk).unwrap());

    let files: Vec<String> = tree(&templates())
        .into_iter()
        .filter(|p| p != "shipped.toml")
        .collect();
    let shipped: Vec<&str> = defaults
        .shipped()
        .paths()
        .filter(|p| !defaults.shipped().is_retired(p))
        .collect();
    assert_eq!(files, shipped, "every file in templates/factory is shipped");
    for path in &files {
        let text = fs::read(templates().join(path)).unwrap();
        assert_eq!(defaults.text(path), Some(text.as_slice()), "{path}");
    }
}

#[test]
fn the_shipped_defaults_are_the_least_a_factory_needs() {
    let defaults = Defaults::embedded();
    let paths: Vec<&str> = defaults.shipped().paths().collect();
    for path in [
        "CONFIG.md",
        "FACTORY.md",
        "roles/coder.md",
        "roles/pm.md",
        "status-note.md",
        "merge-gate/gate.toml",
        "merge-gate/verdict.schema.json",
        "merge-gate/prompt.md",
        "merge-gate/github-workflow.yml",
    ] {
        assert!(paths.contains(&path), "{path} is shipped: {paths:?}");
    }
}

#[test]
fn neither_genesis_nor_the_genesis_guide_is_a_factory_default() {
    let defaults = Defaults::embedded();
    for path in defaults.shipped().paths() {
        assert!(
            !path.to_ascii_lowercase().contains("genesis"),
            "{path} belongs to RFC 0004's genesis, not to the factory"
        );
    }
}

// --- the seam ------------------------------------------------------------------------------------

/// Every part the defaults ship, by target, in bytewise order, and the workflow's path.
const PARTS: [&str; 8] = [
    "config",
    "factory",
    "merge-gate-prompt",
    "merge-gate-rules",
    "merge-gate-schema",
    "role:coder",
    "role:pm",
    "status-note",
];
const WORKFLOW: &str = ".github/workflows/merge-gate.yml";

/// The default of `target` as the factory space holds it: the file's text, the merge gate's rules
/// and schema in a fenced block of their language.
fn default_of(target: &str) -> String {
    let file = |path: &str| fs::read_to_string(templates().join(path)).unwrap();
    match target {
        "config" => file("CONFIG.md"),
        "factory" => file("FACTORY.md"),
        "status-note" => file("status-note.md"),
        "merge-gate-prompt" => file("merge-gate/prompt.md"),
        "merge-gate-rules" => format!("```toml\n{}```\n", file("merge-gate/gate.toml")),
        "merge-gate-schema" => {
            format!("```json\n{}```\n", file("merge-gate/verdict.schema.json"))
        }
        role => file(&format!("roles/{}.md", role.trim_start_matches("role:"))),
    }
}

/// The coder role as nexus-flow shipped it before NXS-636, an earlier default shipped.toml lists.
/// (NEX-137's placeholders are earlier defaults too, but no factory space can hold one: their HTML
/// comment does not fit a rich-text body.)
fn earlier_coder() -> String {
    fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/earlier-defaults/coder.md"),
    )
    .unwrap()
}

struct Repo {
    base: PathBuf,
    repo: PathBuf,
    setup: Options,
}

impl Repo {
    /// A repository `init` gave its space, its factory space and the defaults.
    fn new(test: &str) -> (Repo, Report) {
        let base = scratch(test);
        let repo = base.join("repo");
        let setup = options(&base.join("data"));
        let init = block_on(init_with(&repo, setup.clone())).unwrap();
        (Repo { base, repo, setup }, init.factory_space)
    }

    fn engine(&self) -> Engine {
        block_on(Engine::open_with(&self.repo, self.setup.clone())).unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn states(report: &Report) -> Vec<(String, State)> {
    report
        .parts
        .iter()
        .map(|PartReport { part, state }| (part.clone(), *state))
        .collect()
}

fn all(state: State) -> Vec<(String, State)> {
    PARTS.iter().map(|p| (p.to_string(), state)).collect()
}

fn edit(engine: &Engine, target: &str, markdown: &str) {
    block_on(engine.factory_edit(FactoryEdit {
        target: target.to_owned(),
        markdown: markdown.to_owned(),
        why: "Ours.".to_owned(),
        ticket: None,
        base_version: None,
    }))
    .unwrap();
}

#[test]
fn init_installs_every_default_part_into_the_factory_space() {
    let (repo, report) = Repo::new("engine-install-init");
    assert_eq!(states(&report), all(State::Written));
    assert_eq!(report.files.len(), 1);
    assert_eq!(report.files[0].path, WORKFLOW);
    assert_eq!(report.files[0].state, State::Written);
    assert_eq!(
        fs::read_to_string(repo.repo.join(WORKFLOW)).unwrap(),
        fs::read_to_string(templates().join("merge-gate/github-workflow.yml")).unwrap()
    );

    let engine = repo.engine();
    for part in PARTS {
        let shown = block_on(engine.factory_part(part, None)).unwrap();
        assert_eq!(shown.markdown, default_of(part), "{part}");
        let history = block_on(engine.factory_history(part)).unwrap();
        assert_eq!(history.changes.len(), 1, "{part}");
        assert_eq!(history.changes[0].source, "shipped-default", "{part}");
    }
}

#[test]
fn install_again_finds_every_part_and_the_workflow_current() {
    let (repo, _) = Repo::new("engine-install-again");
    let engine = repo.engine();
    for update in [false, true] {
        let report = block_on(engine.factory_install(Some(&repo.repo), update)).unwrap();
        assert_eq!(states(&report), all(State::Current));
        assert_eq!(report.files[0].state, State::Current);
    }
    let history = block_on(engine.factory_history("config")).unwrap();
    assert_eq!(history.changes.len(), 1, "nothing was written again");
}

#[test]
fn a_part_the_team_changed_is_kept_with_or_without_update() {
    let (repo, _) = Repo::new("engine-install-team");
    let engine = repo.engine();
    edit(&engine, "role:coder", "# Our coder\n");
    fs::write(repo.repo.join(WORKFLOW), "name: ours\n").unwrap();
    for update in [false, true] {
        let report = block_on(engine.factory_install(Some(&repo.repo), update)).unwrap();
        let coder = report
            .parts
            .iter()
            .find(|p| p.part == "role:coder")
            .unwrap();
        assert_eq!(coder.state, State::Team);
        assert_eq!(report.files[0].state, State::Team);
    }
    let shown = block_on(engine.factory_part("role:coder", None)).unwrap();
    assert_eq!(shown.markdown, "# Our coder\n");
    assert_eq!(
        fs::read_to_string(repo.repo.join(WORKFLOW)).unwrap(),
        "name: ours\n"
    );
}

#[test]
fn an_earlier_default_is_replaced_only_with_update() {
    let (repo, _) = Repo::new("engine-install-older");
    let engine = repo.engine();
    let earlier = earlier_coder();
    edit(&engine, "role:coder", &earlier);

    let report = block_on(engine.factory_install(Some(&repo.repo), false)).unwrap();
    let coder = report
        .parts
        .iter()
        .find(|p| p.part == "role:coder")
        .unwrap();
    assert_eq!(coder.state, State::OlderDefault);
    let shown = block_on(engine.factory_part("role:coder", None)).unwrap();
    assert_eq!(shown.markdown, earlier);

    let report = block_on(engine.factory_install(Some(&repo.repo), true)).unwrap();
    let coder = report
        .parts
        .iter()
        .find(|p| p.part == "role:coder")
        .unwrap();
    assert_eq!(coder.state, State::Updated);
    let shown = block_on(engine.factory_part("role:coder", None)).unwrap();
    assert_eq!(shown.markdown, default_of("role:coder"));
    let history = block_on(engine.factory_history("role:coder")).unwrap();
    assert_eq!(history.changes[0].source, "shipped-default");
    assert_eq!(history.changes.len(), 3);
}

#[test]
fn a_retired_role_is_reported_retired_and_never_written() {
    let (repo, _) = Repo::new("engine-install-retired");
    let engine = repo.engine();
    let retire = block_on(engine.factory_propose(NewFactoryProposal {
        target: "retire-role:pm".to_owned(),
        markdown: String::new(),
        why: "We need none.".to_owned(),
        ticket: None,
    }))
    .unwrap();
    block_on(engine.factory_accept(&retire.key)).unwrap();

    let report = block_on(engine.factory_install(Some(&repo.repo), true)).unwrap();
    let pm = report.parts.iter().find(|p| p.part == "role:pm").unwrap();
    assert_eq!(pm.state, State::Retired);
    let parts = block_on(engine.factory_parts()).unwrap();
    assert!(
        parts.iter().all(|p| p.target != "role:pm"),
        "pm stays retired"
    );
}

#[test]
fn without_a_checkout_only_the_parts_are_installed() {
    let (repo, _) = Repo::new("engine-install-no-checkout");
    let engine = repo.engine();
    let report = block_on(engine.factory_install(None, false)).unwrap();
    assert_eq!(states(&report), all(State::Current));
    assert!(report.files.is_empty(), "no workflow without a checkout");
}

#[test]
fn the_install_states_are_read_without_writing() {
    // NXS-636: the browser shows each part's state; reading it writes nothing.
    let (repo, _) = Repo::new("engine-install-states");
    let engine = repo.engine();
    edit(&engine, "role:coder", &earlier_coder());
    edit(&engine, "config", "# Our config\n");

    let read = block_on(engine.factory_install_states()).unwrap();

    let state = |part: &str| read.iter().find(|p| p.part == part).unwrap().state;
    assert_eq!(state("role:coder"), State::OlderDefault);
    assert_eq!(state("config"), State::Team);
    assert_eq!(state("factory"), State::Current);
    assert_eq!(read.len(), PARTS.len());
    let shown = block_on(engine.factory_part("role:coder", None)).unwrap();
    assert_eq!(shown.markdown, earlier_coder(), "nothing was written");
}
