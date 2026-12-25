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
//!
//! A developer's device the owner makes an admin is raised afterwards. No member gets a role in an
//! ad-hoc space or a factory space from this table: `nxs member add` creates a role session's ad-hoc space and adds
//! the session there as a reader itself (`super::ad_hoc`; RFC 0001, "Roles in a space"; NXS-342).

use crate::space_kind::SpaceKind;

/// A member's role in one space nexus-flow's configuration names (NoCentralDB RFC 0008, "Roles
/// and rights"). Only a role session's ad-hoc space has a reader (`super::ad_hoc`).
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
        (_, "owner") => Some(Admin),
        (SpaceKind::Repository, "pm") => Some(Admin),
        (_, "developer" | "pm" | "app") => Some(Writer),
        (SpaceKind::Repository, _) => Some(Writer),
        (SpaceKind::Coordination, _) => None,
    }
}

/// The role a member of nexus-flow role `role` gets in the factory space of a space of kind
/// `belongs_to`; `None` when it is not added there.
pub fn factory_role(_role: &str, _belongs_to: SpaceKind) -> Option<SpaceRole> {
    None
}
