//! The copies of the rules pm writes into a role session's ad-hoc space (RFC 0013, "How a role
//! session reads its rules"): `factoryCopy`, one object per copied version of a target
//! (`factory`, `config`, `genesis` or `role:<name>`), and readers take the newest by `copiedAt`.
//! pm writes them (NXS-639); a session reads them here.

use nocentraldb::{Db, Space};

use super::read::ReadError;
use super::text::field;

/// The collection of the copies.
pub const COLLECTION: &str = "factoryCopy";

/// The page size of a read through an index, NoCentralDB's largest.
const PAGE: usize = 1000;

/// One copy of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    /// The version of the text it copies, as the factory space computed it.
    pub version: String,
    /// The text as Markdown; a role's with its `prime` block as front matter.
    pub body: String,
    /// When pm wrote it.
    pub copied_at: String,
}

/// The newest copy of `target` in the ad-hoc space `space`, by `copiedAt`; `None` when it holds
/// none.
pub async fn newest(db: &Db, space: &Space, target: &str) -> Result<Option<Copy>, ReadError> {
    let query = db.index(COLLECTION, "byTarget")?.equal([target]).take(PAGE);
    let mut page = space.find(query.clone()).await?;
    let mut newest = None;
    loop {
        // The index orders a target's copies by `copiedAt`, oldest first.
        if let Some(object) = page.items.last() {
            newest = Some(Copy {
                version: field(object, "version"),
                body: field(object, "body"),
                copied_at: field(object, "copiedAt"),
            });
        }
        match (page.has_more, page.cursor.take()) {
            (true, Some(cursor)) => page = space.find(query.clone().after(cursor)).await?,
            _ => return Ok(newest),
        }
    }
}
