//! What a factory space takes (RFC 0013, "The factory space"): the storage crate accepts the
//! factory's texts, roles and changes only in a factory space, and refuses them elsewhere with
//! `not_a_factory_space`; it refuses every other module's collection in a factory space with the
//! code the kind it needs gives; and only `spaceMember`, the kind marker and GENESIS go into a
//! factory space beside the factory's own.

use nexus_flow_store::space_kind::{self, SpaceKind};

use SpaceKind::{AdHoc, Coordination, Factory, Repository};

/// The code of the refusal of `collection` in a space of kind `space`.
fn code(collection: &str, space: SpaceKind) -> &'static str {
    space_kind::check(collection, Some(space))
        .expect_err(&format!(
            "{collection} in a {space:?} space must be refused"
        ))
        .code()
        .expect("a collection of the model is refused with a code")
}

#[test]
fn the_factory_texts_roles_and_changes_go_into_a_factory_space() {
    for collection in ["factoryText", "factoryRole", "factoryChange", "genesisText"] {
        assert_eq!(
            space_kind::check(collection, Some(Factory)),
            Ok(()),
            "{collection}"
        );
    }
}

#[test]
fn the_factory_texts_roles_and_changes_are_refused_elsewhere_with_not_a_factory_space() {
    for collection in ["factoryText", "factoryRole", "factoryChange"] {
        for space in [Repository, Coordination, AdHoc] {
            assert_eq!(
                code(collection, space),
                "not_a_factory_space",
                "{collection} in {space:?}"
            );
        }
    }
}

#[test]
fn a_factory_space_refuses_every_other_modules_collection_with_the_code_of_its_kind() {
    for (collection, want) in [
        ("ticketsTicket", "not_a_ticket_space"),
        ("ticketsNote", "not_a_ticket_space"),
        ("decisionsDecision", "not_a_repository_space"),
        ("statusNote", "not_a_repository_space"),
        ("migrationRun", "not_a_repository_space"),
        ("spaceOrigin", "not_a_repository_space"),
        ("spaceCoordination", "not_a_repository_space"),
        ("spaceFactory", "not_a_repository_space"),
        ("factoryProposal", "not_a_repository_space"),
        ("goalsGoal", "not_a_coordination_space"),
        ("requestsRepository", "not_a_coordination_space"),
        ("requestsRequest", "not_a_coordination_space"),
    ] {
        assert_eq!(code(collection, Factory), want, "{collection}");
    }
}

#[test]
fn only_the_member_records_the_marker_and_the_factorys_own_go_into_a_factory_space() {
    let allowed: Vec<&str> = space_kind::KINDS
        .iter()
        .filter(|(_, kinds)| kinds.contains(&Factory))
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(
        allowed,
        [
            "spaceMember",
            "spaceKind",
            "genesisText",
            "factoryText",
            "factoryRole",
            "factoryChange",
        ]
    );
}

#[test]
fn proposals_and_the_factory_spaces_record_go_where_a_proposer_and_its_owner_write() {
    for collection in ["factoryProposal", "spaceFactory"] {
        for space in [Repository, Coordination] {
            assert_eq!(
                space_kind::check(collection, Some(space)),
                Ok(()),
                "{collection} in {space:?}"
            );
        }
    }
    assert_eq!(
        space_kind::check("spaceCoordination", Some(Repository)),
        Ok(())
    );
    assert_eq!(
        code("spaceCoordination", Coordination),
        "not_a_repository_space"
    );
    assert_eq!(space_kind::check("factoryCopy", Some(AdHoc)), Ok(()));
}

#[test]
fn a_copy_written_outside_an_ad_hoc_space_is_refused_with_not_a_factory_space() {
    for space in [Repository, Coordination, Factory] {
        assert_eq!(
            code("factoryCopy", space),
            "not_a_factory_space",
            "factoryCopy in {space:?}"
        );
    }
}
