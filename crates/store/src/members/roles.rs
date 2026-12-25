//! The NoCentralDB role each nexus-flow role gets in each kind of space (RFC 0001, "Roles in a
//! space"):
//!
//! | Role | Repository space | Coordination space |
//! | --- | --- | --- |
//! | `owner` (the owner's devices) | admin | admin |
//! | `developer` (other developers' devices) | writer | writer |
//! | `pm` | admin | writer |
//! | `app` (manufakt.io) | writer | writer |
//! | `migration` | writer | not a member |
//! | a role session (`coder`, `legal`, …) | writer | not a member |
//! | `ci` (the merge gate's workflow) | not a member | not a member |
//!
//! In the factory spaces (RFC 0013, "Members and roles in the factory space"), [`factory_role`]:
//!
//! | Role | Repository's factory space | Coordination's factory space |
//! | --- | --- | --- |
//! | `owner` | admin | admin |
//! | `developer`, `app` | reader | reader |
//! | `pm` | reader | reader |
//! | `ci` | reader | not a member |
//! | `migration`, a role session | not a member | not a member |
//!
//! A developer's device the owner makes an admin is raised afterwards. No member gets a role in an
//! ad-hoc space or a factory space from this table: `nxs member add` creates a role session's ad-hoc space and adds
//! the session there as a reader itself (`super::ad_hoc`; RFC 0001, "Roles in a space"; NXS-342).

use crate::space_kind::SpaceKind;

/// A member's role in one space nexus-flow's configuration names (NoCentralDB RFC 0008, "Roles
/// and rights"). A reader is added only to a role session's ad-hoc space (`super::ad_hoc`) and to
/// a factory space ([`factory_role`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceRole {
    /// Reads content only.
    Reader,
    /// Writes content.
    Writer,
    /// Also adds and removes members.
    Admin,
}

impl SpaceRole {
    pub(crate) fn sdk(self) -> nocentraldb::Role {
        match self {
            SpaceRole::Reader => nocentraldb::Role::Reader,
            SpaceRole::Writer => nocentraldb::Role::Writer,
            SpaceRole::Admin => nocentraldb::Role::Admin,
        }
    }
}

/// The role a member of nexus-flow role `role` gets in a space of kind `kind`; `None` when it is
/// not added there.
pub fn space_role(role: &str, kind: SpaceKind) -> Option<SpaceRole> {
    use SpaceRole::{Admin, Writer};
    match (kind, role) {
        (SpaceKind::AdHoc | SpaceKind::Factory, _) => None,
        (_, "ci") => None,
        (_, "owner") => Some(Admin),
        (SpaceKind::Repository, "pm") => Some(Admin),
        (_, "developer" | "pm" | "app") => Some(Writer),
        (SpaceKind::Repository, _) => Some(Writer),
        (SpaceKind::Coordination, _) => None,
    }
}

/// The role a member of nexus-flow role `role` gets in the factory space of a space of kind
/// `belongs_to`, the repository's or the coordination's (RFC 0013, "Members and roles in the
/// factory space"); `None` when it is not added there. No agent writes a rule: pm reads both,
/// `ci` reads the repository's alone, and a role session and the migration member read neither.
/// Another developer's device reads until an admin makes it a writer.
pub fn factory_role(role: &str, belongs_to: SpaceKind) -> Option<SpaceRole> {
    use SpaceRole::{Admin, Reader};
    match (belongs_to, role) {
        (SpaceKind::Repository | SpaceKind::Coordination, "owner") => Some(Admin),
        (SpaceKind::Repository | SpaceKind::Coordination, "developer" | "app" | "pm") => {
            Some(Reader)
        }
        (SpaceKind::Repository, "ci") => Some(Reader),
        _ => None,
    }
}
