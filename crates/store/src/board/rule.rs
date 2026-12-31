//! Who may write what on the board (RFC 0014, "Who may read and write what"), as `nxs` and the
//! seam apply it. NoCentralDB grants rights per space and every pm writes the coordination space,
//! so the rule is `nxs`'s: a writer that uses another client is not stopped.
//!
//! **The table.** A person's device takes every action. A pm acting for the posting repository
//! posts, replies, marks its own `pr` and `ticket` entries done and closes its entries; another
//! pm only replies, and is refused the posting side's actions with `board_not_your_entry`. Only a
//! person marks an `other` entry done, reopens an entry or moves its priority once posted, so no
//! agent reorders the owner's board: a pm is refused with `board_change_needs_a_person`. A role
//! session reads the board and writes nothing (`board_read_only`).

use super::{BoardAction, BoardError, EntryKind};
use crate::members::MemberKind;

/// Whether a member of `member`'s kind may take `action` on an entry of `kind`; `own` is whether
/// it acts for the entry's posting repository. For a post, `own` is always true: a pm posts for
/// the repository it runs in.
pub fn rule(
    action: BoardAction,
    member: MemberKind,
    kind: EntryKind,
    own: bool,
) -> Result<(), BoardError> {
    match member {
        MemberKind::Device => Ok(()),
        MemberKind::SubAgent => Err(BoardError::ReadOnly),
        MemberKind::Agent => match action {
            BoardAction::Post | BoardAction::Reply => Ok(()),
            BoardAction::Reopen | BoardAction::Priority => {
                Err(BoardError::ChangeNeedsAPerson { action })
            }
            BoardAction::Done if kind == EntryKind::Other => {
                Err(BoardError::ChangeNeedsAPerson { action })
            }
            BoardAction::Done | BoardAction::Close if own => Ok(()),
            BoardAction::Done | BoardAction::Close => Err(BoardError::NotYourEntry { action }),
        },
    }
}
