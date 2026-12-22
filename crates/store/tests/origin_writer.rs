//! Who writes the repository's origin at sync (RFC 0012, "Who writes it"): a device of the
//! person's own, with role `owner` or `developer`. pm, a role session, the migration member and an
//! app device never do, since the first origin written stays.

use nexus_flow_store::members::MemberKind;
use nexus_flow_store::origin::may_write;

#[test]
fn a_device_with_role_owner_or_developer_writes_the_origin() {
    assert!(may_write(MemberKind::Device, Some("owner")));
    assert!(may_write(MemberKind::Device, Some("developer")));
}

#[test]
fn pm_a_role_session_the_migration_member_and_an_app_do_not() {
    for (kind, role) in [
        (MemberKind::Agent, Some("pm")),
        (MemberKind::SubAgent, Some("coder")),
        (MemberKind::SubAgent, Some("legal")),
        (MemberKind::Agent, Some("migration")),
        (MemberKind::Device, Some("app")),
        (MemberKind::Device, Some("pm")),
        (MemberKind::Device, None),
        (MemberKind::Agent, Some("owner")),
        (MemberKind::SubAgent, Some("developer")),
    ] {
        assert!(!may_write(kind, role), "{kind:?} with role {role:?}");
    }
}
