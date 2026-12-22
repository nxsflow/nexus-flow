//! Reading the objects of an open space (RFC 0001, "Reading and writing"): one by its id, or
//! those an index finds. A reference out of the space resolves against every copy the database
//! holds (RFC 0002, "References out of the space"), so the spaces held but not open are read too,
//! through [`Opened::copy`] and [`Opened::copies`].

use nocentraldb::{ErrorCode, Object, ObjectId, Space, SpaceModel, Value};

use crate::id::SpaceId;
use crate::opened::Opened;

/// The page size of a read through an index, NoCentralDB's largest.
const PAGE: usize = 1000;

impl Opened {
    /// The object `id` of `collection` in the open space `space`, deleted or not; `None` when the
    /// database holds no such object, or none of the space.
    pub async fn get(
        &self,
        space: &SpaceId,
        collection: &str,
        id: ObjectId,
    ) -> Result<Option<Object>, nocentraldb::Error> {
        let object = match self.spaces().iter().find(|(open, _)| open == space) {
            Some((_, Some(held))) => {
                #[cfg(any(test, feature = "test-support"))]
                crate::testing::work::read();
                held.get(collection, id).await?
            }
            _ => None,
        };
        #[cfg(test)]
        seen(collection, object.iter().map(Object::id));
        Ok(object)
    }

    /// Every object of `collection` in the open space `space` that the index `index` finds with
    /// its equality prefix fixed to `equal`, in index order; none when the database holds none
    /// of the space.
    pub async fn find(
        &self,
        space: &SpaceId,
        collection: &str,
        index: &str,
        equal: Vec<Value>,
    ) -> Result<Vec<Object>, nocentraldb::Error> {
        let Some((_, Some(held))) = self.spaces().iter().find(|(open, _)| open == space) else {
            return Ok(Vec::new());
        };
        self.find_in(held, collection, index, equal).await
    }

    /// Every object of `collection` in the held space `held` that the index `index` finds with
    /// its equality prefix fixed to `equal`, in index order.
    pub(crate) async fn find_in(
        &self,
        held: &Space,
        collection: &str,
        index: &str,
        equal: Vec<Value>,
    ) -> Result<Vec<Object>, nocentraldb::Error> {
        let query = self.db().index(collection, index)?.equal(equal).take(PAGE);
        #[cfg(any(test, feature = "test-support"))]
        crate::testing::work::read();
        let mut page = held.find(query.clone()).await?;
        let mut objects = std::mem::take(&mut page.items);
        while let (true, Some(cursor)) = (page.has_more, page.cursor.take()) {
            #[cfg(any(test, feature = "test-support"))]
            crate::testing::work::read();
            page = held.find(query.clone().after(cursor)).await?;
            objects.append(&mut page.items);
        }
        #[cfg(test)]
        seen(collection, objects.iter().map(Object::id));
        Ok(objects)
    }
}

#[cfg(test)]
thread_local! {
    /// The objects the reads of this thread returned, by id per collection, since [`read`] last
    /// took them. The SDK counts no reads, so the store's tests observe them here.
    static READ: std::cell::RefCell<std::collections::HashMap<String, std::collections::BTreeSet<String>>> =
        std::cell::RefCell::default();
}

#[cfg(test)]
fn seen(collection: &str, ids: impl Iterator<Item = ObjectId>) {
    READ.with(|read| {
        read.borrow_mut()
            .entry(collection.to_owned())
            .or_default()
            .extend(ids.map(|id| id.to_string()))
    });
}

/// The ids of the objects of `collection` that the reads of this thread, by id or through an
/// index, returned since the last call, which starts the next count.
#[cfg(test)]
pub(crate) fn read(collection: &str) -> std::collections::BTreeSet<String> {
    READ.with(|read| read.borrow_mut().remove(collection).unwrap_or_default())
}

impl Opened {
    /// Every object of `collection` that the index `index`, declared without `scope: "space"`,
    /// finds across every space the database holds, in index order; each carries its space.
    pub(crate) async fn find_across(
        &self,
        collection: &str,
        index: &str,
    ) -> Result<Vec<Object>, nocentraldb::Error> {
        let query = self.db().index(collection, index)?.take(PAGE);
        let mut page = self.db().find(query.clone()).await?;
        let mut objects = std::mem::take(&mut page.items);
        while let (true, Some(cursor)) = (page.has_more, page.cursor.take()) {
            page = self.db().find(query.clone().after(cursor)).await?;
            objects.append(&mut page.items);
        }
        Ok(objects)
    }

    /// The database's copy of the space `id`, open or not; `None` when it holds no copy of it.
    pub(crate) async fn copy(&self, id: &SpaceId) -> Result<Option<Space>, nocentraldb::Error> {
        match self.db().spaces().get(id.0).await {
            Ok(space) => Ok(Some(space)),
            Err(e)
                if matches!(
                    e.code(),
                    ErrorCode::NotFound | ErrorCode::SpaceOfAnotherModel
                ) =>
            {
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }

    /// Every space of this app's model that the database holds a copy of, open or not, in id
    /// order. A space still being joined is left out: the SDK lists it before it can name its
    /// model, and it cannot be opened yet.
    pub(crate) async fn copies(&self) -> Result<Vec<(SpaceId, Space)>, nocentraldb::Error> {
        let mut ids: Vec<SpaceId> = self
            .db()
            .spaces()
            .list()
            .await?
            .into_iter()
            .filter(|info| info.model == Some(SpaceModel::Ours))
            .map(|info| SpaceId(info.id))
            .collect();
        ids.sort_by_key(|id| id.to_string());
        let mut copies = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(space) = self.copy(&id).await? {
                copies.push((id, space));
            }
        }
        Ok(copies)
    }
}
