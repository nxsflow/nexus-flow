//! The refusals of `nxs migrate` whose public code the owner has not decided yet. Each code is set
//! here alone, so that the owner's answer is a change of one line; until then the refusal prints
//! as an error without a code of its own.

/// A run of the workspace that stopped on another replica (`replaying` or `verifying`), which
/// RFC 0008's table of runs does not name: NXS-391.
pub const RUN_ELSEWHERE: Option<&str> = None;

/// A decision file RFC 0003 would not take, which stops the move with the run in `replaying`:
/// NXS-392.
pub const DECISION_FILE_INVALID: Option<&str> = None;

/// A repository that holds decision files and no v1 workspace: RFC 0008 refuses
/// `nothing_to_migrate` only when both are missing, and has no run for the files alone: NXS-393.
/// The refusal is `CommandError::DecisionFilesOnly`, raised in one place, `command::target`, where
/// a run of the files alone would start once the owner decides one.
pub const DECISION_FILES_ONLY: Option<&str> = None;
