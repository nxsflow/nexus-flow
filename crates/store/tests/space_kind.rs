//! The store refuses to write a collection into a space of the wrong kind (RFC 0001, "The model",
//! **One model, both kinds of space.**): a ticket or a status note into a coordination space, a
//! goal or a request into a repository space. The refusal carries one code per kind the write
//! needs (RFC 0001, decided by the owner, NXS-225): `not_a_ticket_space` (RFC 0002),
//! `not_a_repository_space` (RFC 0007) and `not_a_coordination_space`, and `space_kind_unknown`
//! for a space whose kind the store cannot read.

use nexus_flow_store::space_kind::{self, SpaceKind, WrongSpace};

use SpaceKind::{AdHoc, Coordination, Repository};

/// The collections the module RFCs declare, with their kinds: the rule must already hold for the
/// collections of modules the lock does not hold yet.
const MODULES: &[(&str, &[SpaceKind])] = &[
    ("spaceMember", &[Repository, Coordination, AdHoc]),
    ("ticketsTicket", &[Repository]),
    ("decisionsDecision", &[Repository]),
    ("statusNote", &[Repository]),
    ("goalsGoal", &[Coordination]),
    ("requestsRequest", &[Coordination, AdHoc]),
    ("everywhere", &[Repository, Coordination, AdHoc]),
];

fn refused(collection: &str, space: Option<SpaceKind>) -> WrongSpace {
    space_kind::check_in(MODULES, collection, space)
        .expect_err(&format!("{collection} in {space:?} must be refused"))
}

#[test]
fn a_repository_collection_in_a_coordination_space_is_refused_with_the_rfcs_code() {
    let ticket = refused("ticketsTicket", Some(Coordination));
    assert_eq!(ticket.code(), Some("not_a_ticket_space"));
    assert_eq!(ticket.collection, "ticketsTicket");
    assert_eq!(ticket.space, Some(Coordination));

    let note = refused("statusNote", Some(Coordination));
    assert_eq!(note.code(), Some("not_a_repository_space"));

    let decision = refused("decisionsDecision", Some(Coordination));
    assert_eq!(decision.code(), Some("not_a_repository_space"));
}

#[test]
fn a_coordination_collection_in_a_repository_space_is_refused_with_not_a_coordination_space() {
    let goal = refused("goalsGoal", Some(Repository));
    assert_eq!(goal.space, Some(Repository));
    assert_eq!(goal.code(), Some("not_a_coordination_space"));
    let request = refused("requestsRequest", Some(Repository));
    assert_eq!(request.code(), Some("not_a_coordination_space"));
}

#[test]
fn a_collection_in_a_kind_the_table_names_is_written() {
    for &(collection, kinds) in MODULES {
        for &kind in kinds {
            assert_eq!(
                space_kind::check_in(MODULES, collection, Some(kind)),
                Ok(()),
                "{collection} in {kind:?}"
            );
        }
    }
}

#[test]
fn an_ad_hoc_space_refuses_every_other_collection_with_the_code_of_the_kind_it_needs() {
    for (collection, code) in [
        ("ticketsTicket", "not_a_ticket_space"),
        ("statusNote", "not_a_repository_space"),
        ("goalsGoal", "not_a_coordination_space"),
    ] {
        let err = refused(collection, Some(AdHoc));
        assert_eq!(err.code(), Some(code), "{collection}");
    }
}

#[test]
fn a_space_of_unknown_kind_takes_no_kind_restricted_write_and_says_so_by_code() {
    for collection in [
        "spaceMember",
        "ticketsTicket",
        "goalsGoal",
        "requestsRequest",
    ] {
        let err = refused(collection, None);
        assert_eq!(err.space, None);
        assert_eq!(err.code(), Some("space_kind_unknown"), "{collection}");
    }
}

/// RFC 0001: a write into a space whose kind the store cannot read is refused, even of a
/// collection every kind of space takes.
#[test]
fn a_space_of_unknown_kind_takes_no_write_even_of_a_collection_every_kind_takes() {
    let err = refused("everywhere", None);
    assert_eq!(err.code(), Some("space_kind_unknown"));
    let err = space_kind::check("spaceMember", None).unwrap_err();
    assert_eq!(err.code(), Some("space_kind_unknown"));
}

#[test]
fn a_collection_the_table_does_not_name_is_refused_everywhere() {
    for kind in [Some(Repository), Some(Coordination), Some(AdHoc), None] {
        refused("ticketsComment", kind);
    }
}

/// RFC 0001, "Members", and RFC 0009, "Members and roles": the `spaceMember` record goes into
/// each space nexus-flow uses, the ad-hoc space too (decided by the owner, NXS-225).
#[test]
fn the_space_member_record_goes_into_every_kind_of_space() {
    for kind in SpaceKind::ALL {
        assert_eq!(
            space_kind::check("spaceMember", Some(kind)),
            Ok(()),
            "{kind:?}"
        );
    }
    let err = space_kind::check("spaceMember", None).unwrap_err();
    assert_eq!(err.code(), Some("space_kind_unknown"));
}

#[test]
fn a_refusal_names_the_collection_and_both_kinds() {
    let text = refused("goalsGoal", Some(Repository)).to_string();
    assert!(text.contains("goalsGoal"), "{text}");
    assert!(text.contains("coordination space"), "{text}");
    assert!(text.contains("repository space"), "{text}");
    let unknown = refused("ticketsTicket", None).to_string();
    assert!(unknown.contains("kind"), "{unknown}");
}

/// RFC 0002, "Collections": the four ticket collections are in the repository space, and the
/// storage crate refuses them in a coordination or ad-hoc space.
#[test]
fn the_ticket_collections_go_into_repository_spaces_only() {
    for collection in [
        "ticketsTicket",
        "ticketsNote",
        "ticketsWork",
        "ticketsReference",
    ] {
        assert_eq!(
            space_kind::check(collection, Some(Repository)),
            Ok(()),
            "{collection}"
        );
        for kind in [Some(Coordination), Some(AdHoc), None] {
            let err = space_kind::check(collection, kind)
                .expect_err(&format!("{collection} in {kind:?} must be refused"));
            assert_eq!(err.belongs_in, [Repository], "{collection}");
        }
        for kind in [Coordination, AdHoc] {
            let err = space_kind::check(collection, Some(kind)).unwrap_err();
            assert_eq!(
                err.code(),
                Some("not_a_ticket_space"),
                "{collection} in {kind:?}"
            );
        }
        let err = space_kind::check(collection, None).unwrap_err();
        assert_eq!(err.code(), Some("space_kind_unknown"), "{collection}");
    }
}

/// RFC 0003, "Where decisions live": the four decision collections are in the repository space,
/// and the storage crate refuses them in a coordination or ad-hoc space with the code of the kind
/// they need, `not_a_repository_space` (RFC 0001).
#[test]
fn the_decision_collections_go_into_repository_spaces_only() {
    for collection in [
        "decisionsDecision",
        "decisionsTopic",
        "decisionsSubject",
        "decisionsSupersession",
    ] {
        assert_eq!(
            space_kind::check(collection, Some(Repository)),
            Ok(()),
            "{collection}"
        );
        for kind in [Some(Coordination), Some(AdHoc), None] {
            let err = space_kind::check(collection, kind)
                .expect_err(&format!("{collection} in {kind:?} must be refused"));
            assert_eq!(err.belongs_in, [Repository], "{collection}");
            let code = if kind.is_some() {
                "not_a_repository_space"
            } else {
                "space_kind_unknown"
            };
            assert_eq!(err.code(), Some(code), "{collection} in {kind:?}");
        }
    }
}

/// RFC 0013, "Goals": a goal is in the repository space or the coordination space, and the
/// storage crate refuses it in an ad-hoc space with `not_a_repository_space` (RFC 0001).
#[test]
fn a_goal_goes_into_repository_and_coordination_spaces_only() {
    for kind in [Repository, Coordination] {
        assert_eq!(
            space_kind::check("goalsGoal", Some(kind)),
            Ok(()),
            "{kind:?}"
        );
    }
    for kind in [Some(AdHoc), None] {
        let err = space_kind::check("goalsGoal", kind)
            .expect_err(&format!("goalsGoal in {kind:?} must be refused"));
        assert_eq!(err.belongs_in, [Repository, Coordination]);
        let code = if kind.is_some() {
            "not_a_repository_space"
        } else {
            "space_kind_unknown"
        };
        assert_eq!(err.code(), Some(code), "{kind:?}");
    }
}

/// RFC 0007, "Where a note lives": a note, its lines and its goals' verdicts are in the repository
/// space, and the storage crate refuses them in a coordination or ad-hoc space with
/// `not_a_repository_space`.
#[test]
fn a_status_collection_goes_into_repository_spaces_only() {
    for collection in ["statusNote", "statusItem", "statusGoal"] {
        assert_eq!(
            space_kind::check(collection, Some(Repository)),
            Ok(()),
            "{collection}"
        );
        let err = space_kind::check(collection, Some(Coordination))
            .expect_err(&format!("{collection} in a coordination space"));
        assert_eq!(err.belongs_in, [Repository], "{collection}");
        assert_eq!(err.code(), Some("not_a_repository_space"), "{collection}");
        let err = space_kind::check(collection, Some(AdHoc)).unwrap_err();
        assert_eq!(err.code(), Some("not_a_repository_space"), "{collection}");
        let err = space_kind::check(collection, None).unwrap_err();
        assert_eq!(err.code(), Some("space_kind_unknown"), "{collection}");
    }
}

/// RFC 0009, "The coordination space": requests, their threads and the repository records are in
/// the coordination space, and the storage crate refuses them in a repository space with
/// `not_a_coordination_space`; the ad-hoc space takes copies of requests only.
#[test]
fn the_request_collections_are_refused_outside_their_spaces_with_not_a_coordination_space() {
    for collection in ["requestsRequest", "requestsComment", "requestsRepository"] {
        let err = space_kind::check(collection, Some(Repository)).unwrap_err();
        assert_eq!(err.code(), Some("not_a_coordination_space"), "{collection}");
    }
    for collection in ["requestsComment", "requestsRepository"] {
        let err = space_kind::check(collection, Some(AdHoc)).unwrap_err();
        assert_eq!(err.code(), Some("not_a_coordination_space"), "{collection}");
    }
}

/// RFC 0008: the move's runs and records are in the repository space, and the storage crate
/// refuses them elsewhere with the code of that kind, `not_a_repository_space`.
#[test]
fn the_migration_collections_are_refused_outside_a_repository_space_with_its_code() {
    for collection in ["migrationRun", "migrationRecord"] {
        for kind in [Coordination, AdHoc] {
            let err = space_kind::check(collection, Some(kind)).unwrap_err();
            assert_eq!(
                err.code(),
                Some("not_a_repository_space"),
                "{collection} in {kind:?}"
            );
        }
    }
}

/// NXS-225: no wrong-kind refusal of the table is left without a code.
#[test]
fn every_wrong_kind_refusal_of_the_table_carries_a_code() {
    for &(collection, _) in space_kind::KINDS {
        for kind in [Some(Repository), Some(Coordination), Some(AdHoc), None] {
            if let Err(err) = space_kind::check(collection, kind) {
                assert!(err.code().is_some(), "{collection} in {kind:?}");
            }
        }
    }
}
