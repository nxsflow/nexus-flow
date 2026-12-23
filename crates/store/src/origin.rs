//! The repository's origin in the space (RFC 0012, "The repository's origin in the space"): the
//! git remote `origin`, cut into host, org and repo. Only the parts are kept, never the URL, which
//! can carry a token.
//!
//! One `spaceOrigin` object per repository space, written once: by `nxs init` when it creates the
//! space ([`write_at_init`]), and by a device's sync into a space that holds none yet ([`record`]).
//! Only the store writes it, with the SDK's own write: [`check`] refuses every write of it through
//! `Opened::write`, as for the kind marker. A space's origin is the object created first, ties
//! broken by the smaller object id, and an object with a part that is empty or missing reads as no
//! origin.

use std::fmt;
use std::path::Path;
use std::process::Command;

use nocentraldb::{Db, Object, Space, Value};

use crate::clock;
use crate::genesis_text::utc;
use crate::id::SpaceId;
use crate::members::{list_in, MemberKind};
use crate::opened::Opened;

/// The collection that holds the repository's origin.
pub const COLLECTION: &str = "spaceOrigin";

/// The index that finds a space's origin.
const BY_CREATED_AT: &str = "byCreatedAt";

/// The roles whose device writes the origin: the person's own devices, never pm, a role session,
/// the migration member or an app (RFC 0012, "Who writes it").
const WRITERS: [&str; 2] = ["owner", "developer"];

/// A repository's origin, as the space keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    /// The host, in lower case, without a scheme, user or port, such as `github.com`.
    pub host: String,
    /// Every path segment but the last, joined by `/`: `nxsflow`, or `group/subgroup`.
    pub org: String,
    /// The last path segment, without a trailing `.git`.
    pub repo: String,
}

impl Origin {
    /// The origin a remote's URL gives (RFC 0012, "The parts"): the ssh, scp and https forms,
    /// with the scheme, user, password and a port after a scheme dropped, trailing `/` and one
    /// `.git` taken off the path, and the host in lower case. `None` for a URL without a host,
    /// such as a local path or `file://`, and for a path of fewer than two segments or with a
    /// segment that is empty, `.` or `..`.
    pub fn parse(url: &str) -> Option<Origin> {
        let url = url.trim();
        let (rest, had_scheme) = match url.find("://") {
            Some(i) => {
                let scheme = &url[..i];
                if scheme.eq_ignore_ascii_case("file") {
                    return None;
                }
                (&url[i + 3..], true)
            }
            None => (url, false),
        };
        // A user and password end at an `@` before the first `/`.
        let rest = {
            let path_start = rest.find('/').unwrap_or(rest.len());
            match rest[..path_start].rfind('@') {
                Some(i) => &rest[i + 1..],
                None => rest,
            }
        };
        let (host, path) = if had_scheme {
            let (authority, path) = rest.split_once('/')?;
            // With a scheme, a `:` in the authority starts a port.
            let host = authority.split(':').next().unwrap_or_default();
            (host, path)
        } else {
            // git's scp form, `[user@]host:path`, has no port: the first `:` ends the host, and
            // it must come before any `/`, or the URL is a local path.
            let colon = rest.find(':')?;
            if rest[..colon].contains('/') {
                return None;
            }
            (&rest[..colon], &rest[colon + 1..])
        };
        if host.is_empty() {
            return None;
        }
        let path = path.trim_end_matches('/');
        let path = path.strip_suffix(".git").unwrap_or(path);
        let segments: Vec<&str> = path.split('/').collect();
        if segments.len() < 2
            || segments
                .iter()
                .any(|s| s.is_empty() || *s == "." || *s == "..")
        {
            return None;
        }
        let (repo, org) = segments.split_last()?;
        Some(Origin {
            host: host.to_ascii_lowercase(),
            org: org.join("/"),
            repo: (*repo).to_owned(),
        })
    }

    /// The key two origins are compared by (RFC 0012, "When two origins are the same"):
    /// `<host>/<org>/<repo>`, all in lower case.
    pub fn key(&self) -> String {
        format!("{}/{}/{}", self.host, self.org, self.repo).to_lowercase()
    }
}

/// The origin the git remote `origin` of the checkout at `root` gives, as git resolves it,
/// `url.<base>.insteadOf` included; `None` without git, without that remote, or for a URL
/// [`Origin::parse`] gives none for.
pub fn of_checkout(root: &Path) -> Option<Origin> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["remote", "get-url", "--end-of-options", "origin"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Origin::parse(String::from_utf8_lossy(&output.stdout).trim())
}

/// The origin of the repository space, the first open space, from the local copy; `None` when the
/// space holds none, or the database holds none of the space yet.
pub async fn read(opened: &Opened) -> Result<Option<Origin>, nocentraldb::Error> {
    let Some((id, Some(_))) = opened.spaces().first() else {
        return Ok(None);
    };
    Ok(first(
        &opened
            .find(id, COLLECTION, BY_CREATED_AT, Vec::new())
            .await?,
    ))
}

/// The origin of the held space `space`, whether or not it is open.
pub(crate) async fn read_held(
    opened: &Opened,
    space: &Space,
) -> Result<Option<Origin>, nocentraldb::Error> {
    Ok(first(
        &opened
            .find_in(space, COLLECTION, BY_CREATED_AT, Vec::new())
            .await?,
    ))
}

/// The origin of `space` in the database `db`, which need not be opened on it: how the merge reads
/// a space of a database it opened for itself (RFC 0012, "When a second copy of the project
/// merges").
pub(crate) async fn read_in(db: &Db, space: &Space) -> Result<Option<Origin>, nocentraldb::Error> {
    let query = db.index(COLLECTION, BY_CREATED_AT)?.take(1000);
    let page = space.find(query).await?;
    Ok(first(&page.items))
}

/// The origin among `objects`: the one created first, ties broken by the smaller object id.
fn first(objects: &[Object]) -> Option<Origin> {
    objects
        .iter()
        .filter(|o| !o.deleted())
        .min_by_key(|o| {
            (
                field(o, "createdAt").unwrap_or_default(),
                o.id().to_string(),
            )
        })
        .and_then(|o| {
            Some(Origin {
                host: field(o, "host")?,
                org: field(o, "org")?,
                repo: field(o, "repo")?,
            })
        })
}

/// The field `name` of `object`, when it holds a string that is not empty.
fn field(object: &Object, name: &str) -> Option<String> {
    object
        .get::<&str>(name)
        .ok()
        .flatten()
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// Writes the origin of the checkout at `root` into `space`, which `nxs init` just created;
/// `false` when the checkout has no origin.
pub(crate) async fn write_at_init(
    opened: &Opened,
    space: &SpaceId,
    root: &Path,
) -> Result<bool, nocentraldb::Error> {
    let Some(origin) = of_checkout(root) else {
        return Ok(false);
    };
    let Some(held) = opened
        .spaces()
        .iter()
        .find(|(id, _)| id == space)
        .and_then(|(_, held)| held.as_ref())
    else {
        return Ok(false);
    };
    write(held, &origin).await?;
    Ok(true)
}

/// Writes the checkout's origin into the repository space when it holds none yet and this
/// database's member is a device of the person's own (RFC 0012, "Who writes it"); `true` when it
/// wrote. A space that holds an origin keeps it, whatever the checkout's remote says.
pub async fn record(opened: &Opened) -> Result<bool, OriginError> {
    let Some(checkout) = opened.checkout() else {
        return Ok(false);
    };
    let Some((id, Some(space))) = opened.spaces().first() else {
        return Ok(false);
    };
    let held = opened
        .find(id, COLLECTION, BY_CREATED_AT, Vec::new())
        .await?;
    if first(&held).is_some() {
        return Ok(false);
    }
    let members = list_in(opened.db(), space)
        .await
        .map_err(|e| OriginError(e.to_string()))?;
    let me = space
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.is_self);
    let Some(me) = me.map(|m| m.id.to_string()) else {
        return Ok(false);
    };
    let writer = members
        .iter()
        .any(|m| m.member == me && may_write(m.kind, m.role.as_deref()));
    if !writer {
        return Ok(false);
    }
    let Some(origin) = of_checkout(&checkout.path) else {
        return Ok(false);
    };
    write(space, &origin).await?;
    Ok(true)
}

/// Whether a member of kind `kind` whose role record in the repository space reads `role` writes
/// the origin at sync (RFC 0012, "Who writes it"): a device of the person's own, with role `owner`
/// or `developer`. pm, a role session, the migration member and an app never do: a session's or
/// pm's checkout can name a proxy of its environment, and the first origin written stays.
pub fn may_write(kind: MemberKind, role: Option<&str>) -> bool {
    kind == MemberKind::Device && role.is_some_and(|r| WRITERS.contains(&r))
}

/// Creates the origin object in `space`, with this database's member as its author.
pub(crate) async fn write(space: &Space, origin: &Origin) -> Result<(), nocentraldb::Error> {
    let me = space
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.is_self)
        .map(|m| m.id.to_string())
        .unwrap_or_default();
    let seconds = i64::try_from(clock::since_epoch().as_secs()).unwrap_or(i64::MAX);
    let now = utc(seconds).unwrap_or_default();
    space
        .write(|tx| {
            tx.create(
                COLLECTION,
                [
                    ("host", Value::from(origin.host.as_str())),
                    ("org", Value::from(origin.org.as_str())),
                    ("repo", Value::from(origin.repo.as_str())),
                    ("author", Value::from(me.as_str())),
                    ("createdAt", Value::from(now.as_str())),
                ],
            )
            .map(drop)
        })
        .await?;
    Ok(())
}

/// Why recording the origin failed: the database could not be read or written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginError(pub String);

impl From<nocentraldb::Error> for OriginError {
    fn from(e: nocentraldb::Error) -> Self {
        OriginError(e.to_string())
    }
}

impl fmt::Display for OriginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the repository's origin could not be recorded: {}",
            self.0
        )
    }
}

impl std::error::Error for OriginError {}

/// Whether a write of `collection` may go through the store's write path: every collection but
/// the origin, which only the store writes.
pub fn check(collection: &str) -> Result<(), OriginWrite> {
    if collection == COLLECTION {
        Err(OriginWrite)
    } else {
        Ok(())
    }
}

/// Why a write was refused: its collection is the repository's origin, which only the store writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginWrite;

impl fmt::Display for OriginWrite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{COLLECTION} is written only by nxs init and a device's sync, so this write is refused"
        )
    }
}

impl std::error::Error for OriginWrite {}
