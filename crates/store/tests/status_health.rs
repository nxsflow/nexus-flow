//! A note's computed health (RFC 0007, "Health"): the counts per goal, the four-step verdict,
//! the worst verdict among the goals that count, and `health_basis` when there is none.

use nexus_flow_store::status::health::{
    health, Counts, Health, HealthBasis, HealthTicket, Period, Verdict,
};

const SINCE: &str = "2026-12-07T05:00:00Z";
const UNTIL: &str = "2026-12-08T05:00:00Z";

fn period() -> Period {
    Period {
        since: SINCE.to_owned(),
        until: UNTIL.to_owned(),
    }
}

/// An open ticket of `goal` that is neither ready nor blocked, flagged, due or waiting.
fn open(goal: &str) -> HealthTicket {
    HealthTicket {
        status: "open".to_owned(),
        resolution: None,
        ready: false,
        blocked: false,
        flags: Vec::new(),
        due: None,
        closed_at: None,
        archived: false,
        waits_for_owner: false,
        focus_goal: Some(goal.to_owned()),
    }
}

fn in_progress(goal: &str) -> HealthTicket {
    HealthTicket {
        status: "in_progress".to_owned(),
        ..open(goal)
    }
}

fn ready(goal: &str) -> HealthTicket {
    HealthTicket {
        ready: true,
        ..open(goal)
    }
}

fn closed(goal: &str, resolution: &str, closed_at: &str) -> HealthTicket {
    HealthTicket {
        status: "closed".to_owned(),
        resolution: Some(resolution.to_owned()),
        closed_at: Some(closed_at.to_owned()),
        ..open(goal)
    }
}

fn goals(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

fn counts(
    open: u32,
    in_progress: u32,
    ready: u32,
    done_in_period: u32,
    overdue: u32,
    flagged: u32,
    waiting_for_owner: u32,
) -> Counts {
    Counts {
        open,
        in_progress,
        ready,
        blocked: 0,
        done_in_period,
        overdue,
        flagged,
        waiting_for_owner,
    }
}

#[test]
fn every_verdict_branch() {
    // (what the row shows, open, in_progress, ready, done_in_period, overdue, flagged, waiting, verdict)
    let table: &[(&str, Counts, Verdict)] = &[
        (
            "no work at all",
            counts(0, 0, 0, 0, 0, 0, 0),
            Verdict::NoWork,
        ),
        (
            "open work, none moving",
            counts(2, 0, 0, 0, 0, 0, 0),
            Verdict::OffTrack,
        ),
        (
            "open work, none moving, also overdue",
            counts(2, 0, 0, 0, 1, 0, 0),
            Verdict::OffTrack,
        ),
        ("overdue", counts(2, 1, 0, 0, 1, 0, 0), Verdict::AtRisk),
        ("flagged", counts(2, 1, 0, 0, 0, 1, 0), Verdict::AtRisk),
        (
            "waiting for the owner",
            counts(2, 1, 0, 0, 0, 0, 1),
            Verdict::AtRisk,
        ),
        (
            "ready work lying idle",
            counts(2, 0, 1, 0, 0, 0, 0),
            Verdict::AtRisk,
        ),
        ("in progress", counts(2, 1, 0, 0, 0, 0, 0), Verdict::OnTrack),
        (
            "ready while in progress",
            counts(2, 1, 1, 0, 0, 0, 0),
            Verdict::OnTrack,
        ),
        (
            "ready and done in the period",
            counts(2, 0, 1, 1, 0, 0, 0),
            Verdict::OnTrack,
        ),
        (
            "open work and done in the period",
            counts(1, 0, 0, 1, 0, 0, 0),
            Verdict::OnTrack,
        ),
        (
            "only done in the period",
            counts(0, 0, 0, 3, 0, 0, 0),
            Verdict::OnTrack,
        ),
    ];
    for (row, counts, verdict) in table {
        assert_eq!(counts.verdict(), *verdict, "{row}");
    }
}

#[test]
fn verdicts_and_healths_print_as_the_rfc_names_them() {
    let verdicts = [
        Verdict::OnTrack,
        Verdict::AtRisk,
        Verdict::OffTrack,
        Verdict::NoWork,
    ];
    let names: Vec<_> = verdicts.iter().map(|v| v.as_str()).collect();
    assert_eq!(names, ["on_track", "at_risk", "off_track", "no_work"]);
    let healths = [Health::OnTrack, Health::AtRisk, Health::OffTrack];
    let names: Vec<_> = healths.iter().map(|h| h.as_str()).collect();
    assert_eq!(names, ["on_track", "at_risk", "off_track"]);
    let bases = [
        HealthBasis::NoCoordinationSpace,
        HealthBasis::NoGoalInFocus,
        HealthBasis::NoWorkForGoals,
    ];
    let names: Vec<_> = bases.iter().map(|b| b.as_str()).collect();
    assert_eq!(
        names,
        [
            "no_coordination_space",
            "no_goal_in_focus",
            "no_work_for_goals"
        ]
    );
}

#[test]
fn the_counts_of_a_goal() {
    let tickets = vec![
        open("g"),
        in_progress("g"),
        ready("g"),
        HealthTicket {
            blocked: true,
            ..open("g")
        },
        HealthTicket {
            due: Some("2026-12-08T04:59:59Z".to_owned()),
            ..open("g")
        },
        // Due at `until` is not before it.
        HealthTicket {
            due: Some(UNTIL.to_owned()),
            ..open("g")
        },
        HealthTicket {
            flags: vec!["holder_gone".to_owned()],
            ..in_progress("g")
        },
        // A flag the rule does not name does not count.
        HealthTicket {
            flags: vec!["other".to_owned()],
            ..open("g")
        },
        HealthTicket {
            waits_for_owner: true,
            ..open("g")
        },
        closed("g", "done", "2026-12-07T12:00:00Z"),
        closed("g", "done", UNTIL),
        // Closed at `since`, which the note before counted, before the period, after it, or not
        // as done.
        closed("g", "done", SINCE),
        closed("g", "done", "2026-12-07T04:59:59Z"),
        closed("g", "done", "2026-12-08T05:00:01Z"),
        closed("g", "canceled", "2026-12-07T12:00:00Z"),
        // A closed ticket is never overdue, flagged or waiting.
        HealthTicket {
            due: Some(SINCE.to_owned()),
            flags: vec!["cycle".to_owned()],
            waits_for_owner: true,
            ..closed("g", "done", "2026-12-01T00:00:00Z")
        },
        // Archived, or ranking by another goal or by none.
        HealthTicket {
            archived: true,
            ..in_progress("g")
        },
        in_progress("other"),
        HealthTicket {
            focus_goal: None,
            ..in_progress("g")
        },
    ];
    let note = health(Some(&goals(&["g"])), &tickets, &period());
    assert_eq!(note.goals.len(), 1);
    assert_eq!(note.goals[0].goal, "g");
    assert_eq!(note.goals[0].position, 1);
    assert_eq!(
        note.goals[0].counts,
        Counts {
            open: 9,
            in_progress: 2,
            ready: 1,
            blocked: 1,
            done_in_period: 2,
            overdue: 1,
            flagged: 1,
            waiting_for_owner: 1,
        }
    );
}

#[test]
fn no_coordination_space() {
    let note = health(None, &[in_progress("g")], &period());
    assert_eq!(note.computed, None);
    assert_eq!(note.basis, Some(HealthBasis::NoCoordinationSpace));
    assert!(note.goals.is_empty());
}

#[test]
fn no_goal_in_focus() {
    let note = health(Some(&[]), &[in_progress("g")], &period());
    assert_eq!(note.computed, None);
    assert_eq!(note.basis, Some(HealthBasis::NoGoalInFocus));
    assert!(note.goals.is_empty());
}

#[test]
fn no_work_for_goals() {
    let tickets = [in_progress("elsewhere")];
    let note = health(Some(&goals(&["a", "b"])), &tickets, &period());
    assert_eq!(note.computed, None);
    assert_eq!(note.basis, Some(HealthBasis::NoWorkForGoals));
    let verdicts: Vec<_> = note.goals.iter().map(|g| g.verdict).collect();
    assert_eq!(verdicts, [Verdict::NoWork, Verdict::NoWork]);
}

#[test]
fn goal_two_off_track_makes_the_note_off_track() {
    let tickets = [in_progress("a"), open("b"), in_progress("c")];
    let note = health(Some(&goals(&["a", "b", "c"])), &tickets, &period());
    assert_eq!(note.computed, Some(Health::OffTrack));
    assert_eq!(note.basis, None);
    let verdicts: Vec<_> = note.goals.iter().map(|g| (g.position, g.verdict)).collect();
    assert_eq!(
        verdicts,
        [
            (1, Verdict::OnTrack),
            (2, Verdict::OffTrack),
            (3, Verdict::OnTrack)
        ]
    );
}

#[test]
fn the_worst_verdict_among_the_goals_that_count() {
    let period = period();
    let at_risk = [in_progress("a"), ready("b")];
    let note = health(Some(&goals(&["a", "b", "c"])), &at_risk, &period);
    assert_eq!(note.computed, Some(Health::AtRisk));
    // A goal with no work here does not count, so it pulls nothing down.
    let on_track = [in_progress("b")];
    let note = health(Some(&goals(&["a", "b"])), &on_track, &period);
    assert_eq!(note.goals[0].verdict, Verdict::NoWork);
    assert_eq!(note.computed, Some(Health::OnTrack));
    assert_eq!(note.basis, None);
}

/// The done in a period of `closed_at`, for one goal.
fn done_in_period(closed_at: &str) -> u32 {
    let tickets = [closed("g", "done", closed_at)];
    health(Some(&goals(&["g"])), &tickets, &period()).goals[0]
        .counts
        .done_in_period
}

#[test]
fn a_close_at_exactly_since_is_the_note_befores() {
    assert_eq!(done_in_period(SINCE), 0);
}

#[test]
fn a_close_at_exactly_until_is_this_notes() {
    assert_eq!(done_in_period(UNTIL), 1);
}
