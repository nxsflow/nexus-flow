//! What the tests of a session's ad-hoc space (RFC 0001, "Roles in a space"; NXS-342) look at
//! below nexus-flow: the ad-hoc spaces a session's database holds, with its role and the members
//! of each, and a session writing its own role record straight through NoCentralDB, as a session
//! that went around `nxs` would. The session's database is opened off the network, so nothing
//! here syncs.

use nocentraldb::{Db, MemberId, Role, Space, SpaceModel, Value};

use crate::data_dir::DataDir;
use crate::id::{SessionId, SpaceId};
use crate::member_select::RunAs;
use crate::open::{open_member, Network};

/// One ad-hoc space a session's database holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdHocSpace {
    /// The space's id.
    pub space: SpaceId,
    /// The session's own role there: `reader`, `writer` or `admin`; `None` once it is no member.
    pub role: Option<String>,
    /// Every current member, by id, with its role.
    pub members: Vec<(String, String)>,
}

/// The session `session`'s database in `data`, off the network.
async fn session_db(data: &DataDir, session: &SessionId) -> Db {
    open_member(data, RunAs::Session(session.clone()), Network::Offline)
        .await
        .expect("the session's database")
        .0
}

fn role_name(role: Role) -> String {
    match role {
        Role::Reader => "reader",
        Role::Writer => "writer",
        _ => "admin",
    }
    .to_owned()
}

/// Every space the database of `session` holds whose `spaceKind` marker names `ad-hoc`, in id
/// order.
pub async fn ad_hoc_spaces(data: &DataDir, session: &SessionId) -> Vec<AdHocSpace> {
    let db = session_db(data, session).await;
    let mut found = Vec::new();
    for info in db.spaces().list().await.expect("the space list") {
        if info.joining || info.model != Some(SpaceModel::Ours) {
            continue;
        }
        let space = db.spaces().get(info.id).await.expect("a held space");
        if !is_ad_hoc(&db, &space).await {
            continue;
        }
        let members = space.members().list().await.expect("the members");
        let own = members.iter().find(|m| m.is_self).and_then(|m| m.role);
        found.push(AdHocSpace {
            space: SpaceId(info.id),
            role: own.map(role_name),
            members: members
                .iter()
                .filter_map(|m| Some((m.id.to_string(), role_name(m.role?))))
                .collect(),
        });
    }
    found
}

async fn is_ad_hoc(db: &Db, space: &Space) -> bool {
    let query = db.index("spaceKind", "byKind").expect("the marker index");
    let page = space.find(query).await.expect("the markers");
    page.items
        .iter()
        .any(|m| m.get::<&str>("kind").ok().flatten() == Some("ad-hoc"))
}

/// The session `session` rewrites the role of its own `spaceMember` record in the space `space`
/// to `role`, straight through NoCentralDB, past every check of nexus-flow. The error is
/// NoCentralDB's refusal, as text.
pub async fn write_own_role(
    data: &DataDir,
    session: &SessionId,
    space: SpaceId,
    role: &str,
) -> Result<(), String> {
    let db = session_db(data, session).await;
    let space = db.spaces().get(space.0).await.expect("a held space");
    let me: MemberId = space
        .members()
        .list()
        .await
        .expect("the members")
        .into_iter()
        .find(|m| m.is_self)
        .expect("the session is a member")
        .id;
    let query = db
        .index("spaceMember", "byMember")
        .expect("the record index")
        .equal([me.to_string()])
        .take(1);
    let record = space.find(query).await.expect("the record").items;
    let record = record.first().expect("the session's record").id();
    space
        .write(|tx| tx.update("spaceMember", record, [("role", Value::from(role))]))
        .await
        .map(drop)
        .map_err(|e| format!("{:?}: {e}", e.code()))
}

/// The member `member` (pm, an admin of its sessions' ad-hoc spaces) writes a `factoryCopy` of
/// `target` into the ad-hoc space `space`, with `version`, `body` and `copied_at`, as pm's
/// `nxs factory copies --refresh` will (RFC 0013, "How a role session reads its rules"). The
/// database is opened off the network: the member syncs afterwards.
pub async fn write_copy(
    data: &DataDir,
    member: &SessionId,
    space: SpaceId,
    target: &str,
    version: &str,
    body: &str,
    copied_at: &str,
) {
    let db = session_db(data, member).await;
    let space = db.spaces().get(space.0).await.expect("a held space");
    space
        .write(|tx| {
            tx.create(
                "factoryCopy",
                [
                    ("target", Value::from(target)),
                    ("source", Value::from("the factory space")),
                    ("version", Value::from(version)),
                    ("body", Value::from(body)),
                    ("copiedAt", Value::from(copied_at)),
                ],
            )?;
            Ok(())
        })
        .await
        .expect("pm writes the copy");
}
