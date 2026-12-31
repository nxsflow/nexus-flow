//! Reading a repository's rules on the seam (RFC 0013, "Commands and the seam"):
//! `Engine::factory_parts`, `Engine::factory_part` and `Engine::factory_history`, each the
//! counterpart of its `nxs factory` command, read the factory space that the open engine's
//! repository space names, from the local copy.

mod common;

use std::fs;

use common::{block_on, options, scratch};
use nexus_flow_facade::{Engine, Error, FactoryReadError};
use nexus_flow_store::factory::{record, version};
use nexus_flow_store::opened;
use nexus_flow_store::testing::factory::{init_without_defaults, write_text};

#[test]
fn the_rules_are_read_through_the_engine() {
    let base = scratch("factory-read-seam");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    // The factory space empty: `init` would fill it with the shipped defaults.
    block_on(init_without_defaults(
        &repo,
        &setup.data,
        setup.keys.clone(),
    ));
    {
        let opened = block_on(opened::repository(&repo, &setup.data, setup.keys.clone())).unwrap();
        let factory = block_on(record::read(&opened)).unwrap().unwrap();
        drop(opened);
        let opened = block_on(opened::space(
            factory,
            None,
            &setup.data,
            setup.keys.clone(),
        ))
        .unwrap();
        block_on(write_text(
            &opened,
            &factory,
            "config",
            "# Config\n\nOne.\n",
            "2026-12-28T10:00:00Z",
        ));
        block_on(write_text(
            &opened,
            &factory,
            "config",
            "# Config\n\nTwo.\n",
            "2026-12-28T11:00:00Z",
        ));
    }
    let engine = block_on(Engine::open_with(&repo, setup)).unwrap();

    let parts = block_on(engine.factory_parts()).unwrap();
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].target, "config");

    let one = version::of_text("# Config\n\nOne.\n");
    let shown = block_on(engine.factory_part("config", Some(&one))).unwrap();
    assert_eq!(shown.markdown, "# Config\n\nOne.\n");

    let history = block_on(engine.factory_history("config")).unwrap();
    assert_eq!(history.changes.len(), 2);

    match block_on(engine.factory_part("role:nobody", None)) {
        Err(Error::Factory(e @ FactoryReadError::PartMissing { .. })) => {
            assert_eq!(e.code(), "factory_part_missing")
        }
        other => panic!("a role the space does not hold: {other:?}"),
    }
    drop(engine);
    fs::remove_dir_all(&base).unwrap();
}
