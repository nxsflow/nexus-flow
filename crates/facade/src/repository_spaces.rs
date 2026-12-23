//! The repository space of a session's project, found or created by the browser on the seam
//! (NXS-607; RFC 0012, "The browser package's calls for the one page"): the counterparts of
//! `findRepositorySpaces` and `createRepositorySpace`, on an engine of a device of the person's
//! account that has no checkout.

use nexus_flow_store::memory_repository::{self, Activity, CreateError, Found};
use nexus_flow_store::origin::Origin;

use crate::engine::{Engine, Error};
use crate::SpaceId;

impl Engine {
    /// The repository spaces of `origin` this engine's database holds, compared by the origin's
    /// key: the account's own, where this device's role record reads `owner` or `developer`, and
    /// those another account created. It reads the local copy, so a page syncs first.
    pub async fn repository_spaces(&self, origin: &Origin) -> Result<Found, Error> {
        Ok(memory_repository::find(&self.opened, origin).await?)
    }

    /// How many tickets the space `space` holds and when the newest of them changed, as the page
    /// shows them beside each space [`Engine::repository_spaces`] gives (MAN-145). It reads the
    /// local copy, as that does.
    pub async fn repository_space_activity(&self, space: SpaceId) -> Result<Activity, Error> {
        Ok(memory_repository::activity(&self.opened, space).await?)
    }

    /// Creates the repository space of `origin` under this engine's account, with its kind marker,
    /// the origin, this device's `owner` record and the records of the account's other devices,
    /// and returns its id; the reads answer from it afterwards. Where the database holds a space
    /// of `origin` only from another account, it creates nothing:
    /// [`CreateError::SpaceOfOtherAccount`].
    pub async fn create_repository_space(
        &mut self,
        origin: &Origin,
    ) -> Result<SpaceId, CreateError> {
        memory_repository::create(&mut self.opened, origin).await
    }
}
