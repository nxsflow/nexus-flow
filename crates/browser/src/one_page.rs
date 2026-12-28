//! What the calls for the one page of a session that starts a project answer (NXS-607; RFC 0012,
//! "The browser package's calls for the one page"), tested natively: the check of the repository
//! the session's link names ([`checked_origin`]), the spaces of that origin the account holds
//! ([`Found`]), and the refusals of these calls by kind.

use std::net::IpAddr;

use nexus_flow_facade::{
    Engine, Error, ListedSpace, RepositoryOrigin, RepositorySpaceError, SpaceId,
};
use serde::Serialize;

use crate::{failure, spaces, Failure, Held};

/// The origin `{ host, org, repo }` a session's link names, when it holds (RFC 0012, "How the
/// browser checks the repository it shows"): the parts, cut again by "The parts", give the same
/// parts, so the host is in lower case without a user or port, no segment is empty, `.` or `..`,
/// and the repository carries no `.git`; and the host is no loopback, which names a proxy of the
/// session's environment and not a forge. A private address stays allowed. Anything else is
/// `origin-invalid`.
pub fn checked_origin(host: &str, org: &str, repo: &str) -> Result<RepositoryOrigin, Failure> {
    let given = RepositoryOrigin {
        host: host.to_owned(),
        org: org.to_owned(),
        repo: repo.to_owned(),
    };
    let cut = (!repo.contains('/'))
        .then(|| RepositoryOrigin::parse(&format!("https://{host}/{org}/{repo}")))
        .flatten();
    if cut.as_ref() != Some(&given) || loopback(host) {
        return Err(origin_invalid());
    }
    Ok(given)
}

/// Whether `host` names this machine: `localhost`, a name below it, or a loopback or unspecified
/// address.
fn loopback(host: &str) -> bool {
    if host == "localhost" || host.ends_with(".localhost") {
        return true;
    }
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    bare.parse::<IpAddr>()
        .is_ok_and(|ip| ip.is_loopback() || ip.is_unspecified())
}

/// The link's repository does not cut into an origin, or names a loopback host.
fn origin_invalid() -> Failure {
    Failure {
        kind: "origin-invalid",
        message: "the link's repository is not a host, org and repo of a forge".to_owned(),
        code: None,
    }
}

/// What `findRepositorySpaces` answers: the repository spaces of the link's origin the database
/// holds, each list in the order of the ids.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct FoundSpaces {
    /// Those the account created, where this browser's role record reads `owner` or `developer`.
    pub own: Vec<FoundSpace>,
    /// Those of that origin another account created, a teammate's.
    pub others: Vec<FoundSpace>,
}

/// A space `findRepositorySpaces` found: as `spaces()` lists it, with how many tickets it holds
/// and when the newest of them changed (MAN-145).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundSpace {
    /// The fields `spaces()` gives.
    #[serde(flatten)]
    pub held: Held,
    /// The tickets the space holds, archived ones included.
    pub tickets: u64,
    /// The `updatedAt` of the ticket that changed last, an ISO time, after the page's sync;
    /// `null` for a space without tickets. A change of a decision or a note alone does not move
    /// it.
    pub last_change: Option<String>,
}

/// The repository spaces of the origin `{ host, org, repo }` that `engine`'s database holds, each
/// with the relay `relay`, compared by the origin's key; `origin-invalid` for parts that do not
/// hold. It reads what the database holds, so the page syncs first.
pub async fn find_repository_spaces(
    engine: &Engine,
    host: &str,
    org: &str,
    repo: &str,
    relay: Option<&str>,
) -> Result<FoundSpaces, Failure> {
    let origin = checked_origin(host, org, repo)?;
    let found = engine
        .repository_spaces(&origin)
        .await
        .map_err(|e| failure(&e))?;
    let listed = listed(engine).await?;
    Ok(FoundSpaces {
        own: with_activity(engine, held(&listed, &found.own, relay)).await?,
        others: with_activity(engine, held(&listed, &found.others, relay)).await?,
    })
}

/// Each space of `spaces` with its tickets and when the newest of them changed.
async fn with_activity(engine: &Engine, spaces: Vec<Held>) -> Result<Vec<FoundSpace>, Failure> {
    let mut found = Vec::with_capacity(spaces.len());
    for held in spaces {
        let space: SpaceId = held
            .space_id
            .parse()
            .map_err(|_| crate::other("a listed space has no space id"))?;
        let activity = engine
            .repository_space_activity(space)
            .await
            .map_err(|e| failure(&e))?;
        found.push(FoundSpace {
            held,
            tickets: activity.tickets,
            last_change: activity.last_change,
        });
    }
    Ok(found)
}

/// Creates the repository space of the origin `{ host, org, repo }` under `engine`'s account, with
/// its kind marker, the origin, the browser's `owner` record and the records of the account's other
/// devices, and answers it as `spaces()` lists it, with the relay `relay`. Parts that do not hold
/// are `origin-invalid`, and a database that holds a space of that origin only from another account
/// is `space-of-other-account`; either creates nothing.
pub async fn create_repository_space(
    engine: &mut Engine,
    host: &str,
    org: &str,
    repo: &str,
    relay: Option<&str>,
) -> Result<Held, Failure> {
    let origin = checked_origin(host, org, repo)?;
    let created = engine
        .create_repository_space(&origin)
        .await
        .map_err(|e| repository_space_failure(&e))?;
    let listed = listed(engine).await?;
    held(&listed, &[created], relay)
        .pop()
        .ok_or_else(|| crate::other("the space just created is not listed"))
}

/// The failure of a create that created nothing.
pub fn repository_space_failure(error: &RepositorySpaceError) -> Failure {
    match error {
        RepositorySpaceError::SpaceOfOtherAccount => Failure {
            kind: "space-of-other-account",
            message: error.to_string(),
            code: None,
        },
        RepositorySpaceError::Database(e) => Failure {
            kind: "other",
            message: e.to_string(),
            code: None,
        },
    }
}

async fn listed(engine: &Engine) -> Result<Vec<ListedSpace>, Failure> {
    engine.listed_spaces().await.map_err(|e: Error| failure(&e))
}

/// The spaces of `ids` among `listed`, as `spaces()` answers them, in the order of `ids`.
fn held(listed: &[ListedSpace], ids: &[SpaceId], relay: Option<&str>) -> Vec<Held> {
    let picked: Vec<ListedSpace> = ids
        .iter()
        .filter_map(|id| listed.iter().find(|l| l.space == *id).cloned())
        .collect();
    spaces(&picked, relay, None)
}
