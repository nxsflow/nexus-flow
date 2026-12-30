//! Installing the shipped defaults into a repository's factory space (RFC 0013, "Installing the
//! shipped defaults"): `installed` reads the text each part holds, a retired role marked, and
//! `write_default` writes a shipped default into a part with a `factoryChange` of source
//! `shipped-default`, on a person's device only. Which part gets which state is the seam's: it
//! holds the shipped list.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::factory::install::{installed, write_default, Installed};
use nexus_flow_store::factory::{read, record};
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::factory::{retire_role, write_role};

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
        Repo {
            base,
            repo,
            data,
            factory,
        }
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

#[test]
fn a_shipped_default_is_written_with_its_change_and_read_back() {
    let repo = Repo::new("factory-install-write");
    let opened = repo.opened();
    let targets = ["config", "role:coder", "merge-gate-rules"];
    let before = block_on(installed(&opened, &targets)).unwrap();
    assert_eq!(
        before,
        vec![None, None, None],
        "a new factory space holds no text"
    );

    let role = "---\nprime:\n  genesis: outline\n---\n\n# Coder\n\nDo the ticket.\n";
    block_on(write_default(
        &opened,
        "role:coder",
        role,
        "The shipped default.",
    ))
    .unwrap();
    let rules = "```toml\n[gate]\nrequired = []\n```\n";
    block_on(write_default(
        &opened,
        "merge-gate-rules",
        rules,
        "The shipped default.",
    ))
    .unwrap();

    let after = block_on(installed(&opened, &targets)).unwrap();
    assert_eq!(
        after,
        vec![
            None,
            Some(Installed {
                markdown: role.to_owned(),
                retired: false
            }),
            Some(Installed {
                markdown: rules.to_owned(),
                retired: false
            }),
        ]
    );
    let history = block_on(read::history(&opened, "role:coder")).unwrap();
    assert_eq!(history.changes.len(), 1);
    assert_eq!(history.changes[0].source, "shipped-default");
    assert_eq!(history.changes[0].why, "The shipped default.");

    block_on(write_default(
        &opened,
        "role:coder",
        "# Coder\n\nNewer.\n",
        "Updated.",
    ))
    .unwrap();
    let history = block_on(read::history(&opened, "role:coder")).unwrap();
    assert_eq!(history.changes.len(), 2, "an update is a second change");
    assert_eq!(history.changes[0].source, "shipped-default");
    assert!(!history.unrecorded);
}

#[test]
fn a_retired_role_is_read_as_retired_and_never_written() {
    let repo = Repo::new("factory-install-retired");
    repo.in_factory(|o, f| {
        block_on(write_role(
            o,
            f,
            "pm",
            "",
            "# Ours\n",
            "2026-12-28T10:00:00Z",
        ));
        block_on(retire_role(o, f, "pm", "2026-12-28T11:00:00Z"));
    });
    let opened = repo.opened();
    let found = block_on(installed(&opened, &["role:pm"])).unwrap();
    assert_eq!(
        found,
        vec![Some(Installed {
            markdown: "# Ours\n".to_owned(),
            retired: true
        })]
    );
    let refused = block_on(write_default(&opened, "role:pm", "# PM\n", "Shipped.")).unwrap_err();
    assert_eq!(refused.code(), "role_retired");
    assert_eq!(
        block_on(installed(&opened, &["role:pm"])).unwrap()[0]
            .as_ref()
            .unwrap()
            .markdown,
        "# Ours\n"
    );
}

#[test]
fn a_target_that_names_no_part_is_refused() {
    let repo = Repo::new("factory-install-target");
    let opened = repo.opened();
    let refused = block_on(installed(&opened, &["nonsense"])).unwrap_err();
    assert_eq!(refused.code(), "factory_target_invalid");
    let refused = block_on(write_default(&opened, "nonsense", "# A\n", "Shipped.")).unwrap_err();
    assert_eq!(refused.code(), "factory_target_invalid");
}
