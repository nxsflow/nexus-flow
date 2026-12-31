//! NXS-651: a goal's target date (RFC 0014, "A goal's target date"): `YYYY-MM-DD`, set when a goal
//! is added and changed or cleared by an edit, refused in another form with `target_date_invalid`.
//! It follows the rule for a goal's text: an agent sets it on a goal it adds or on a `proposed`
//! goal, and only a person changes it on any other.

mod common;

use common::block_on;
use common::checkout::Checkout;
use nexus_flow_store::goals::{self, GoalEdit, GoalError, GoalStatus, NewGoal};
use nexus_flow_store::members::MemberKind;
use nexus_flow_store::requests;

fn coordinated(test: &str) -> Checkout {
    let checkout = Checkout::new(test);
    block_on(requests::create(&mut checkout.opened(), Some("app"))).unwrap();
    checkout
}

fn add(checkout: &Checkout, target_date: Option<&str>) -> Result<goals::Goal, GoalError> {
    block_on(goals::add(
        &checkout.opened(),
        NewGoal {
            coordination: true,
            consumer: Some("app".to_owned()),
            title: "Agents coordinate".to_owned(),
            target_date: target_date.map(str::to_owned),
            ..NewGoal::default()
        },
    ))
}

fn edit(checkout: &Checkout, key: &str, target_date: &str) -> Result<goals::Goal, GoalError> {
    block_on(goals::edit(
        &checkout.opened(),
        key,
        GoalEdit {
            target_date: Some(target_date.to_owned()),
            ..GoalEdit::default()
        },
    ))
}

#[test]
fn a_goal_is_added_with_its_target_date_and_read_back() {
    let checkout = coordinated("goal-target-add");
    let goal = add(&checkout, Some("2027-01-03")).unwrap();
    assert_eq!(goal.target_date.as_deref(), Some("2027-01-03"));
    let shown = block_on(goals::show(
        &checkout.opened(),
        &goal.key,
        goals::GoalScope::Any,
    ))
    .unwrap();
    assert_eq!(shown.goal.target_date.as_deref(), Some("2027-01-03"));
    assert_eq!(add(&checkout, None).unwrap().target_date, None);
}

#[test]
fn an_edit_changes_or_clears_the_target_date() {
    let checkout = coordinated("goal-target-edit");
    let goal = add(&checkout, Some("2027-01-03")).unwrap();
    assert_eq!(
        edit(&checkout, &goal.key, "2027-02-01")
            .unwrap()
            .target_date
            .as_deref(),
        Some("2027-02-01")
    );
    assert_eq!(edit(&checkout, &goal.key, "").unwrap().target_date, None);
}

#[test]
fn a_target_date_in_another_form_is_refused() {
    let checkout = coordinated("goal-target-invalid");
    let goal = add(&checkout, None).unwrap();
    for text in [
        "2027-1-3",
        "03.01.2027",
        "2027-13-01",
        "2027-02-30",
        "2027-01-03T00:00:00Z",
    ] {
        let refused = add(&checkout, Some(text)).unwrap_err();
        assert!(
            matches!(refused, GoalError::TargetDateInvalid { .. }),
            "{text}: {refused:?}"
        );
        let refused = edit(&checkout, &goal.key, text).unwrap_err();
        assert!(
            matches!(refused, GoalError::TargetDateInvalid { .. }),
            "{text}: {refused:?}"
        );
    }
    assert!(goals::is_target_date("2028-02-29"));
    assert!(!goals::is_target_date("2027-02-29"));
}

#[test]
fn an_agent_sets_the_target_date_only_on_a_proposed_goal() {
    for kind in [MemberKind::Agent, MemberKind::SubAgent] {
        assert_eq!(goals::target_date_rule(kind, GoalStatus::Proposed), Ok(()));
        for status in [
            GoalStatus::Focus,
            GoalStatus::Later,
            GoalStatus::Reached,
            GoalStatus::Dropped,
        ] {
            assert_eq!(
                goals::target_date_rule(kind, status),
                Err(GoalError::GoalChangeNeedsAPerson { kind }),
                "{kind:?} on a {status} goal"
            );
        }
    }
    for status in GoalStatus::ALL {
        assert_eq!(goals::target_date_rule(MemberKind::Device, status), Ok(()));
    }
}
